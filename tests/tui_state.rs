//! State transition tests for the TUI
//!
//! These exercise pure state logic in `App` without touching any terminal.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use metadata_tui::tui::app::{App, FocusedPanel, Screen};
use metadata_tui::AppConfig;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

async fn app() -> App {
    App::new(AppConfig::default()).await.unwrap()
}

#[tokio::test]
async fn starts_on_dashboard() {
    let app = app().await;
    assert_eq!(app.current_screen, Screen::Dashboard);
    assert_eq!(app.focused_panel, FocusedPanel::Explorer);
    assert!(app.running);
}

#[tokio::test]
async fn help_shortcut_and_escape() {
    let mut app = app().await;

    app.handle_key(key(KeyCode::Char('?'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::Help);

    app.handle_key(key(KeyCode::Esc)).await.unwrap();
    assert_eq!(app.current_screen, Screen::Dashboard);
}

#[tokio::test]
async fn quit_shortcut() {
    let mut app = app().await;
    app.handle_key(key(KeyCode::Char('q'))).await.unwrap();
    assert!(!app.running);
}

#[tokio::test]
async fn ctrl_c_quits() {
    let mut app = app().await;
    app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL))
        .await
        .unwrap();
    assert!(!app.running);
}

#[tokio::test]
async fn ctrl_c_quits_while_filter_active() {
    let mut app = app().await;
    app.current_screen = Screen::FileExplorer;
    app.handle_key(key(KeyCode::Char('/'))).await.unwrap();
    assert!(app.file_explorer.filter_active);

    app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL))
        .await
        .unwrap();
    assert!(!app.running);
}

#[tokio::test]
async fn settings_save_writes_explicit_config_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("custom.toml");

    let mut app = app().await;
    app.config_path = Some(path.clone());
    app.current_screen = Screen::Settings;

    app.handle_key(key(KeyCode::Enter)).await.unwrap();
    assert!(path.exists());
}

fn sample_result(path: &str, name: &str) -> metadata_tui::AnalysisResult {
    metadata_tui::AnalysisResult {
        file_info: metadata_tui::FileInfo {
            path: std::path::PathBuf::from(path),
            name: name.to_string(),
            extension: None,
            mime_type: "image/jpeg".to_string(),
            size: 1,
            created: None,
            modified: None,
            accessed: None,
            dimensions: None,
            format: None,
        },
        metadata: None,
        gps: None,
        hashes: metadata_tui::hashing::FileHashes {
            sha256: "ab".repeat(32),
            size: 1,
        },
        analysis_notes: Vec::new(),
        document: Default::default(),
    }
}

#[tokio::test]
async fn explorer_analysis_result_opens_analysis_screen() {
    let mut app = app().await;
    app.current_screen = Screen::FileExplorer;
    app.update_result(sample_result("/tmp/a.jpg", "a.jpg"));
    assert_eq!(app.current_screen, Screen::FileAnalysis);
}

#[tokio::test]
async fn batch_enter_opens_completed_result() {
    use metadata_tui::tui::screens::batch::{BatchFile, BatchStatus};

    let mut app = app().await;
    app.current_screen = Screen::Batch;
    app.batch.files.push(BatchFile {
        path: std::path::PathBuf::from("/tmp/a.jpg"),
        name: "a.jpg".to_string(),
        size: 1,
        status: BatchStatus::Complete,
        result: Some(sample_result("/tmp/a.jpg", "a.jpg")),
        error: None,
    });

    app.handle_key(key(KeyCode::Enter)).await.unwrap();
    assert_eq!(app.current_screen, Screen::FileAnalysis);
    assert!(app.current_result.is_some());
}

#[tokio::test]
async fn explorer_jumps_with_home_end_and_page_keys() {
    use metadata_tui::tui::screens::file_explorer::DirEntry;

    let mut app = app().await;
    app.current_screen = Screen::FileExplorer;
    for name in ["a", "b", "c"] {
        app.file_explorer.entries.push(DirEntry {
            path: std::path::PathBuf::from(name),
            name: name.to_string(),
            is_dir: false,
            size: 0,
            modified: None,
            is_image: false,
        });
    }

    app.handle_key(key(KeyCode::End)).await.unwrap();
    assert_eq!(app.file_explorer.list_state.borrow().selected(), Some(2));
    app.handle_key(key(KeyCode::PageUp)).await.unwrap();
    assert_eq!(app.file_explorer.list_state.borrow().selected(), Some(0));
    app.handle_key(key(KeyCode::PageDown)).await.unwrap();
    assert_eq!(app.file_explorer.list_state.borrow().selected(), Some(2));
    app.handle_key(key(KeyCode::Home)).await.unwrap();
    assert_eq!(app.file_explorer.list_state.borrow().selected(), Some(0));
}

#[tokio::test]
async fn focus_cycles_forward_and_back() {
    let mut app = app().await;

    app.handle_key(key(KeyCode::Tab)).await.unwrap();
    assert_eq!(app.focused_panel, FocusedPanel::Overview);

    app.handle_key(key(KeyCode::BackTab)).await.unwrap();
    assert_eq!(app.focused_panel, FocusedPanel::Explorer);
}

#[tokio::test]
async fn dashboard_shortcuts_switch_screens() {
    let mut app = app().await;

    app.handle_key(key(KeyCode::Char('e'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::FileExplorer);

    app.handle_key(key(KeyCode::Esc)).await.unwrap();
    assert_eq!(app.current_screen, Screen::Dashboard);

    app.handle_key(key(KeyCode::Char('b'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::Batch);

    app.handle_key(key(KeyCode::Esc)).await.unwrap();
    app.handle_key(key(KeyCode::Char('s'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::Settings);
}

#[tokio::test]
async fn history_entry_opens_analysis_on_enter() {
    use metadata_tui::hashing::FileHashes;

    let mut app = app().await;
    app.history.push(metadata_tui::AnalysisResult {
        file_info: metadata_tui::FileInfo {
            path: std::path::PathBuf::from("/tmp/sample.jpg"),
            name: "sample.jpg".to_string(),
            extension: Some("jpg".to_string()),
            mime_type: "image/jpeg".to_string(),
            size: 1024,
            created: None,
            modified: None,
            accessed: None,
            dimensions: Some((640, 480)),
            format: Some("JPEG".to_string()),
        },
        metadata: None,
        gps: None,
        hashes: FileHashes {
            sha256: "ab".repeat(32),
            size: 1024,
        },
        analysis_notes: Vec::new(),
        document: Default::default(),
    });

    app.handle_key(key(KeyCode::Enter)).await.unwrap();
    assert_eq!(app.current_screen, Screen::FileAnalysis);
    assert!(app.current_result.is_some());
    assert!(app.selected_file.is_some());
}

#[tokio::test]
async fn gps_screen_toggles_dms() {
    let mut app = app().await;
    app.current_screen = Screen::Gps;

    let before = app.gps.show_dms;
    app.handle_key(key(KeyCode::Char('d'))).await.unwrap();
    assert_ne!(app.gps.show_dms, before);
}

#[tokio::test]
async fn gps_screen_scrolls() {
    let mut app = app().await;
    app.current_screen = Screen::Gps;

    app.handle_key(key(KeyCode::PageDown)).await.unwrap();
    assert_eq!(app.gps.scroll, 10);

    app.handle_key(key(KeyCode::Home)).await.unwrap();
    assert_eq!(app.gps.scroll, 0);

    app.handle_key(key(KeyCode::PageDown)).await.unwrap();
    app.handle_key(key(KeyCode::PageUp)).await.unwrap();
    assert_eq!(app.gps.scroll, 0);
}

#[tokio::test]
async fn analysis_tabs_switch_by_number_and_arrow() {
    use metadata_tui::tui::screens::file_analysis::AnalysisTab;

    let mut app = app().await;
    app.current_screen = Screen::FileAnalysis;

    app.handle_key(key(KeyCode::Char('3'))).await.unwrap();
    assert_eq!(app.file_analysis.active_tab, AnalysisTab::Gps);

    app.handle_key(key(KeyCode::Right)).await.unwrap();
    assert_eq!(app.file_analysis.active_tab, AnalysisTab::Hash);

    app.handle_key(key(KeyCode::Left)).await.unwrap();
    assert_eq!(app.file_analysis.active_tab, AnalysisTab::Gps);
}

#[tokio::test]
async fn batch_movement_updates_selection() {
    let mut app = app().await;
    app.current_screen = Screen::Batch;

    // Seed two files so there is something to select.
    app.batch
        .files
        .push(metadata_tui::tui::screens::batch::BatchFile {
            path: std::path::PathBuf::from("/tmp/a.jpg"),
            name: "a.jpg".to_string(),
            size: 1,
            status: metadata_tui::tui::screens::batch::BatchStatus::Pending,
            result: None,
            error: None,
        });
    app.batch
        .files
        .push(metadata_tui::tui::screens::batch::BatchFile {
            path: std::path::PathBuf::from("/tmp/b.jpg"),
            name: "b.jpg".to_string(),
            size: 1,
            status: metadata_tui::tui::screens::batch::BatchStatus::Pending,
            result: None,
            error: None,
        });

    app.handle_key(key(KeyCode::Down)).await.unwrap();
    assert_eq!(app.batch.list_state.borrow().selected(), Some(1));

    app.handle_key(key(KeyCode::Up)).await.unwrap();
    assert_eq!(app.batch.list_state.borrow().selected(), Some(0));

    app.handle_key(key(KeyCode::End)).await.unwrap();
    assert_eq!(app.batch.list_state.borrow().selected(), Some(1));

    app.handle_key(key(KeyCode::Home)).await.unwrap();
    assert_eq!(app.batch.list_state.borrow().selected(), Some(0));
}

#[tokio::test]
async fn batch_start_clears_results_and_marks_complete() {
    let mut app = app().await;
    app.current_screen = Screen::Batch;

    app.batch
        .files
        .push(metadata_tui::tui::screens::batch::BatchFile {
            path: std::path::PathBuf::from("/tmp/a.jpg"),
            name: "a.jpg".to_string(),
            size: 1,
            status: metadata_tui::tui::screens::batch::BatchStatus::Pending,
            result: None,
            error: None,
        });

    app.handle_key(key(KeyCode::Char('a'))).await.unwrap();
    assert_eq!(
        app.batch.files[0].status,
        metadata_tui::tui::screens::batch::BatchStatus::Complete
    );
    assert_eq!(app.batch.progress, 100.0);
    assert!(!app.batch.is_processing);
}

#[tokio::test]
async fn settings_movement_updates_selection() {
    let mut app = app().await;
    app.current_screen = Screen::Settings;

    app.handle_key(key(KeyCode::Down)).await.unwrap();
    assert_eq!(app.settings.list_state.borrow().selected(), Some(1));

    app.handle_key(key(KeyCode::Up)).await.unwrap();
    assert_eq!(app.settings.list_state.borrow().selected(), Some(0));
}

#[tokio::test]
async fn file_analysis_scroll_clamps_at_floor() {
    let mut app = app().await;
    app.current_screen = Screen::FileAnalysis;
    app.file_analysis.scroll = 0;

    app.handle_key(key(KeyCode::Up)).await.unwrap();
    assert_eq!(app.file_analysis.scroll, 0);
}

#[tokio::test]
async fn dashboard_metadata_scroll_clamps_at_floor() {
    let mut app = app().await;
    app.dashboard.metadata_scroll = std::cell::RefCell::new(0);
    app.focused_panel = FocusedPanel::Metadata;

    app.handle_key(key(KeyCode::Up)).await.unwrap();
    assert_eq!(*app.dashboard.metadata_scroll.borrow(), 0);

    app.handle_key(key(KeyCode::Down)).await.unwrap();
    assert_eq!(*app.dashboard.metadata_scroll.borrow(), 1);
}

#[tokio::test]
async fn update_result_sets_history_and_status() {
    use metadata_tui::hashing::FileHashes;

    let mut app = app().await;
    let result = metadata_tui::AnalysisResult {
        file_info: metadata_tui::FileInfo {
            path: std::path::PathBuf::from("/tmp/x.jpg"),
            name: "x.jpg".to_string(),
            extension: Some("jpg".to_string()),
            mime_type: "image/jpeg".to_string(),
            size: 2048,
            created: None,
            modified: None,
            accessed: None,
            dimensions: None,
            format: Some("JPEG".to_string()),
        },
        metadata: None,
        gps: None,
        hashes: FileHashes {
            sha256: "cd".repeat(32),
            size: 2048,
        },
        analysis_notes: Vec::new(),
        document: Default::default(),
    };

    app.update_result(result);
    assert_eq!(app.history.len(), 1);
    assert!(app.current_result.is_some());
    assert_eq!(app.status, "Analysis complete");
}

#[tokio::test]
async fn history_is_truncated_at_fifty() {
    use metadata_tui::hashing::FileHashes;

    let mut app = app().await;
    for i in 0..60 {
        let result = metadata_tui::AnalysisResult {
            file_info: metadata_tui::FileInfo {
                path: std::path::PathBuf::from(format!("/tmp/{i}.jpg")),
                name: format!("{i}.jpg"),
                extension: Some("jpg".to_string()),
                mime_type: "image/jpeg".to_string(),
                size: 1,
                created: None,
                modified: None,
                accessed: None,
                dimensions: None,
                format: Some("JPEG".to_string()),
            },
            metadata: None,
            gps: None,
            hashes: FileHashes {
                sha256: format!("{i:064x}"),
                size: 1,
            },
            analysis_notes: Vec::new(),
            document: Default::default(),
        };
        app.update_result(result);
    }
    assert_eq!(app.history.len(), 50);
}

#[tokio::test]
async fn error_and_status_setters() {
    let mut app = app().await;
    app.set_error("boom".to_string());
    assert_eq!(app.error.as_deref(), Some("boom"));
    assert_eq!(app.status, "Error: boom");

    app.set_status("all good".to_string());
    assert_eq!(app.status, "all good");
    assert!(app.error.is_some());
}

#[tokio::test]
async fn analysis_tab_change_resets_scroll() {
    let mut app = app().await;
    app.current_screen = Screen::FileAnalysis;

    app.file_analysis.scroll = 40;
    app.handle_key(key(KeyCode::Char('3'))).await.unwrap();
    assert_eq!(app.file_analysis.scroll, 0);

    app.file_analysis.scroll = 40;
    app.handle_key(key(KeyCode::Right)).await.unwrap();
    assert_eq!(app.file_analysis.scroll, 0);
}

#[tokio::test]
async fn explorer_filter_mode_owns_typing() {
    let mut app = app().await;
    app.current_screen = Screen::FileExplorer;

    app.handle_key(key(KeyCode::Char('/'))).await.unwrap();
    assert!(app.file_explorer.filter_active);

    for c in ['r', 'q', '?'] {
        app.handle_key(key(KeyCode::Char(c))).await.unwrap();
    }

    assert!(app.running, "typing in the filter must not quit");
    assert_eq!(app.current_screen, Screen::FileExplorer);
    assert_eq!(app.file_explorer.filter, "rq?");

    app.handle_key(key(KeyCode::Esc)).await.unwrap();
    assert!(!app.file_explorer.filter_active);
    assert!(app.file_explorer.filter.is_empty());
}

#[tokio::test]
async fn every_screen_renders_without_panic() {
    use ratatui::{backend::TestBackend, Terminal};

    let screens = [
        Screen::Dashboard,
        Screen::FileExplorer,
        Screen::FileAnalysis,
        Screen::Gps,
        Screen::Batch,
        Screen::Settings,
        Screen::Help,
        Screen::Compare,
        Screen::Timeline,
        Screen::Duplicates,
        Screen::FormatInspector,
    ];
    let mut app = app().await;
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    for screen in screens {
        app.current_screen = screen;
        terminal.draw(|f| app.render(f)).unwrap();
    }
}

#[tokio::test]
async fn settings_toggle_flips_config_value() {
    use metadata_tui::tui::screens::settings::SettingId;

    let mut app = app().await;
    let index = app
        .settings
        .items
        .iter()
        .position(|i| i.id == SettingId::JsonPretty)
        .expect("json pretty row");
    app.settings.list_state.borrow_mut().select(Some(index));

    let before = app.config.output.json_pretty;
    let message = app.settings.toggle_selected(&mut app.config);
    assert!(message.is_some());
    assert_eq!(app.config.output.json_pretty, !before);

    // The visible row must follow the config.
    let row = &app.settings.items[index];
    let expected = if app.config.output.json_pretty {
        "Enabled"
    } else {
        "Disabled"
    };
    assert_eq!(row.value, expected);
}

#[tokio::test]
async fn dashboard_opens_new_screens() {
    let mut app = app().await;

    app.handle_key(key(KeyCode::Char('t'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::Timeline);
    app.handle_key(key(KeyCode::Esc)).await.unwrap();

    app.handle_key(key(KeyCode::Char('u'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::Duplicates);
    app.handle_key(key(KeyCode::Esc)).await.unwrap();

    app.handle_key(key(KeyCode::Char('f'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::FormatInspector);
    app.handle_key(key(KeyCode::Esc)).await.unwrap();

    app.handle_key(key(KeyCode::Char('c'))).await.unwrap();
    assert_eq!(app.current_screen, Screen::Compare);
}

#[tokio::test]
async fn empty_hash_does_not_panic_on_analysis_screens() {
    use ratatui::{backend::TestBackend, Terminal};

    let mut app = app().await;

    // A file with hashes disabled leaves `sha256` empty.
    let path = std::env::temp_dir().join("metadata-tui-empty-hash.png");
    let result = metadata_tui::AnalysisResult {
        file_info: metadata_tui::FileInfo {
            path: path.clone(),
            name: "empty.png".to_string(),
            extension: Some("png".to_string()),
            mime_type: "image/png".to_string(),
            size: 0,
            created: None,
            modified: None,
            accessed: None,
            dimensions: None,
            format: None,
        },
        metadata: None,
        gps: None,
        hashes: metadata_tui::hashing::FileHashes {
            sha256: String::new(),
            size: 0,
        },
        analysis_notes: vec![],
        document: metadata_tui::model::MetadataDocument {
            format: None,
            fields: vec![],
            diagnostics: vec![],
        },
    };
    app.update_result(result);

    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    for tab in 1..=5 {
        app.current_screen = Screen::FileAnalysis;
        app.handle_key(key(KeyCode::Char(char::from(b'0' + tab))))
            .await
            .unwrap();
        terminal.draw(|f| app.render(f)).unwrap();
    }
}

/// The dashboard empty states must render real text (via `empty_state`), so
/// polish cannot regress into silent blank panels.
#[tokio::test]
async fn dashboard_empty_states_render_copy() {
    use ratatui::{backend::TestBackend, Terminal};

    let mut app = app().await;
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();

    let content: String = buffer
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect::<String>()
        .replace('\0', "");
    assert!(content.contains("No recent files"), "recent empty state");
    assert!(content.contains("Press e to browse"), "recent hint");
    assert!(content.contains("Select a file"), "overview empty state");
}
