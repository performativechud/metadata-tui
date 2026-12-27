//! Help screen

use crate::tui::app::App;
use crate::tui::widgets::section_block;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Rect},
    widgets::{Cell, Row, Table, TableState},
    Frame,
};

/// Help screen
pub struct HelpScreen {
    scroll: u16,
}

impl HelpScreen {
    pub fn new() -> Self {
        Self { scroll: 0 }
    }

    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                app.help.scroll = app.help.scroll.saturating_sub(1);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.help.scroll = app.help.scroll.saturating_add(1);
            }
            (KeyCode::PageUp, _) => {
                app.help.scroll = app.help.scroll.saturating_sub(10);
            }
            (KeyCode::PageDown, _) => {
                app.help.scroll = app.help.scroll.saturating_add(10);
            }
            (KeyCode::Home, _) => {
                app.help.scroll = 0;
            }
            (KeyCode::End, _) => {
                app.help.scroll = u16::MAX;
            }
            (KeyCode::Char('q'), KeyModifiers::NONE) => {
                app.current_screen = crate::tui::app::Screen::Dashboard;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;

        let rows = vec![
            ("↑↓", "Navigate / scroll"),
            ("←→", "Previous / next tab or directory"),
            ("Enter", "Select / open"),
            ("Space", "Toggle multi-select (explorer)"),
            ("Tab / Shift+Tab", "Switch focused panel"),
            ("/", "Filter files (Esc clears)"),
            ("?", "This help"),
            ("q / Ctrl+C", "Quit application"),
            ("Esc", "Go back / close"),
            ("r", "Refresh / reanalyze"),
            ("o", "Open file"),
            ("g", "Location detail / map"),
            ("h", "Hash tab / hidden files"),
            ("d", "Toggle DMS / decimal (location)"),
            ("c", "Copy coordinates / hash"),
            ("a", "Analyze selected file"),
            ("e / b / s", "Explorer / batch / settings"),
            ("1-5", "Switch analysis tab"),
            ("Home / End", "Jump to top / bottom"),
        ];

        let table_rows: Vec<Row> = rows
            .iter()
            .map(|(key, action)| {
                Row::new(vec![
                    Cell::new(*key).style(theme.muted_text()),
                    Cell::new(*action).style(theme.text()),
                ])
            })
            .collect();

        let table = Table::new(table_rows, [Constraint::Length(20), Constraint::Min(0)])
            .column_spacing(2)
            .block(section_block("Keyboard shortcuts", false, theme))
            .style(theme.text());

        let mut table_state = TableState::new().with_offset(app.help.scroll as usize);
        frame.render_stateful_widget(table, area, &mut table_state);
    }
}

impl Default for HelpScreen {
    fn default() -> Self {
        Self::new()
    }
}
