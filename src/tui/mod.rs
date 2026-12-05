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

use app::{App, BackgroundTask};

/// Run the TUI application
pub async fn run(config: AppConfig) -> Result<()> {
    // Set up terminal
    execute!(io::stdout(), EnterAlternateScreen)?;
    enable_raw_mode()?;

    let mut stdout = io::stdout();
    execute!(stdout, crossterm::cursor::Hide)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create application
    let mut app = App::new(config).await?;

    // Set up background task channel
    let (tx, mut rx) = mpsc::unbounded_channel::<BackgroundTask>();
    app.set_task_sender(tx);

    // Initialize file explorer
    let cwd = std::env::current_dir();
    app.file_explorer.init(Some(cwd?)).await.ok();

    // Main loop
    let result = run_event_loop(&mut terminal, &mut app, &mut rx).await;

    // Restore terminal
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show)?;

    result
}

/// Run the main event loop
async fn run_event_loop(
    terminal: &mut Terminal<impl Backend>,
    app: &mut App,
    task_rx: &mut mpsc::UnboundedReceiver<BackgroundTask>,
) -> Result<()> {
    loop {
        terminal.draw(|f| app.render(f))?;

        // Process background tasks
        while let Ok(task) = task_rx.try_recv() {
            handle_background_task(app, task).await;
        }

        // Wait for events with a timeout to allow background work
        let event = wait_for_event().await?;

        match event {
            CrosstermEvent::Key(key_event) => {
                app.handle_key(key_event).await?;
            }
            CrosstermEvent::Resize(_, _) => {
                // Handle terminal resize
            }
            CrosstermEvent::Mouse(_) => {
                // Mouse support - could add later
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

/// Wait for an event
async fn wait_for_event() -> Result<CrosstermEvent> {
    let timeout = Duration::from_millis(50);

    // Poll crossterm events (blocking with short timeout)
    let has_event = event::poll(timeout)?;

    if has_event {
        match event::read()? {
            Event::Key(k) => Ok(CrosstermEvent::Key(k)),
            Event::Resize(w, h) => Ok(CrosstermEvent::Resize(w, h)),
            Event::Mouse(m) => Ok(CrosstermEvent::Mouse(m)),
            _ => Ok(CrosstermEvent::Resize(0, 0)),
        }
    } else {
        Ok(CrosstermEvent::Resize(0, 0))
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
            app.set_status(format!("Batch analyzing {} files...", paths.len()));
            let results = crate::analyze_batch(&paths, &app.config, None)
                .await
                .unwrap_or_default();
            app.batch.results = results.clone();
            app.batch.progress = 100.0;
            app.batch.is_processing = false;
            app.current_result = results.into_iter().next();
            app.set_status(format!("Batch complete: {} files", app.batch.results.len()));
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
