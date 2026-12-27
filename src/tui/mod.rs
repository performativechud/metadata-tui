//! TUI module

pub mod app;
pub mod events;
pub mod screens;
pub mod theme;
pub mod widgets;

use crate::AppConfig;
use anyhow::Result;
use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::prelude::*;
use ratatui::Terminal;
use std::io;
use std::time::Duration;
use tokio::sync::mpsc;

use app::{App, BackgroundTask, BatchFileOutcome};

/// Restores the terminal on drop, including early returns and panics.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}

/// Run the TUI application
pub async fn run(config: AppConfig, config_path: Option<std::path::PathBuf>) -> Result<()> {
    // Build state before touching the terminal so startup errors leave it untouched.
    let mut app = App::new(config).await?;
    app.config_path = config_path;

    let (tx, mut rx) = mpsc::unbounded_channel::<BackgroundTask>();
    app.set_task_sender(tx);

    let cwd = std::env::current_dir();
    app.file_explorer.init(Some(cwd?)).await.ok();

    let _guard = TerminalGuard;

    execute!(io::stdout(), EnterAlternateScreen)?;
    enable_raw_mode()?;
    execute!(io::stdout(), crossterm::cursor::Hide)?;

    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    run_event_loop(&mut terminal, &mut app, &mut rx).await
}

/// Run the main event loop
async fn run_event_loop(
    terminal: &mut Terminal<impl Backend>,
    app: &mut App,
    task_rx: &mut mpsc::UnboundedReceiver<BackgroundTask>,
) -> Result<()> {
    let mut dirty = true;
    loop {
        if dirty {
            terminal.draw(|f| app.render(f))?;
            dirty = false;
        }

        // Process background tasks
        while let Ok(task) = task_rx.try_recv() {
            handle_background_task(app, task).await;
            dirty = true;
        }
        if dirty {
            continue;
        }

        // Wait for input; redraw only when something actually changed.
        if let Some(event) = wait_for_event().await? {
            match event {
                CrosstermEvent::Key(key_event) => {
                    app.handle_key(key_event).await?;
                    dirty = true;
                }
                CrosstermEvent::Resize(_, _) => {
                    dirty = true;
                }
                CrosstermEvent::Mouse(_) => {}
            }
        }

        if !app.running {
            break;
        }
    }

    Ok(())
}

/// Event types for the TUI
#[allow(dead_code)]
enum CrosstermEvent {
    Key(crossterm::event::KeyEvent),
    Resize(u16, u16),
    Mouse(crossterm::event::MouseEvent),
}

/// Wait for an event; `None` on poll timeout.
async fn wait_for_event() -> Result<Option<CrosstermEvent>> {
    let timeout = Duration::from_millis(50);

    // Poll crossterm events (blocking with short timeout)
    let has_event = event::poll(timeout)?;

    if has_event {
        Ok(match event::read()? {
            Event::Key(k) => Some(CrosstermEvent::Key(k)),
            Event::Resize(w, h) => Some(CrosstermEvent::Resize(w, h)),
            Event::Mouse(m) => Some(CrosstermEvent::Mouse(m)),
            _ => None,
        })
    } else {
        Ok(None)
    }
}

/// Handle a background task
async fn handle_background_task(app: &mut App, task: BackgroundTask) {
    match task {
        BackgroundTask::AnalyzeFile(path) => match crate::analyze_file(&path, &app.config).await {
            Ok(result) => {
                app.update_result(result);
            }
            Err(e) => {
                app.set_error(format!("{}", e));
            }
        },
        BackgroundTask::BatchAnalyze(paths) => {
            // Analyze off the event loop so input stays responsive.
            let Some(sender) = app.task_sender.clone() else {
                app.batch.is_processing = false;
                app.set_error("No task channel for batch".to_string());
                return;
            };
            let config = app.config.clone();
            let total = paths.len();

            tokio::spawn(async move {
                for (i, path) in paths.into_iter().enumerate() {
                    let label = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    let _ = sender.send(BackgroundTask::BatchProgress {
                        done: i,
                        total,
                        file: label.clone(),
                    });
                    let outcome = match crate::analyze_file(&path, &config).await {
                        Ok(result) => Ok(result),
                        Err(e) => Err(format!("{}", e)),
                    };
                    if sender
                        .send(BackgroundTask::BatchFileDone(Box::new(
                            crate::tui::app::BatchFileOutcome {
                                path: path.clone(),
                                outcome,
                            },
                        )))
                        .is_err()
                    {
                        break;
                    }
                    let _ = sender.send(BackgroundTask::BatchProgress {
                        done: i + 1,
                        total,
                        file: label,
                    });
                }
                let _ = sender.send(BackgroundTask::BatchFinished);
            });
        }
        BackgroundTask::BatchProgress { done, total, file } => {
            if total > 0 {
                app.batch.progress = (done as f64 / total as f64) * 100.0;
            }
            app.batch.current_file = file;
            app.set_status(format!("Analyzing {}/{}...", done, total));
        }
        BackgroundTask::BatchFileDone(done) => {
            let BatchFileOutcome { path, outcome } = *done;
            let file = app.batch.files.iter_mut().find(|f| f.path == path);
            match outcome {
                Ok(result) => {
                    if let Some(file) = file {
                        file.status = crate::tui::screens::batch::BatchStatus::Complete;
                        file.result = Some(result.clone());
                    }
                    app.batch.results.push(result);
                }
                Err(message) => {
                    if let Some(file) = file {
                        file.status = crate::tui::screens::batch::BatchStatus::Error;
                        file.error = Some(message.clone());
                    }
                    app.batch.errors.push((path, message));
                }
            }
        }
        BackgroundTask::BatchFinished => {
            app.batch.is_processing = false;
            if !app.batch.results.is_empty() {
                app.current_result = app.batch.results.first().cloned();
            }
            app.set_status(format!(
                "Batch complete: {} files, {} errors",
                app.batch.results.len(),
                app.batch.errors.len()
            ));
        }
        BackgroundTask::ReverseGeocode(lat, lon) => {
            if app.config.geocoding.enabled {
                app.set_status(format!("Geocoding {}, {} ...", lat, lon));
                // Would use geocoding service
            }
        }
        BackgroundTask::LoadDirectory(path) => {
            app.file_explorer.init(Some(path)).await.ok();
        }
    }
}
