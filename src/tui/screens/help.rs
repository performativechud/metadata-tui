//! Help screen

use crate::tui::app::App;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Rect},
    widgets::{Block, Borders, Cell, Row, Table, TableState},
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
            ("↑↓", "Navigate / Scroll"),
            ("←→", "Previous / Next tab or directory"),
            ("Enter", "Select / Open / Analyze"),
            ("Space", "Toggle multi-select (explorer, batch)"),
            ("Tab / Shift+Tab", "Switch focused panel"),
            ("/", "Search / Filter files"),
            ("?", "This help"),
            ("q", "Quit application"),
            ("Esc", "Go back / Close"),
            ("r", "Refresh / Reanalyze"),
            ("o", "Open file / Open location in map"),
            ("g", "GPS detail / Google Maps"),
            ("h", "Hash detail / Show hidden files"),
            ("d", "Toggle DMS/Decimal (GPS screen)"),
            ("c", "Copy coordinates / hash"),
            ("a", "Analyze selected (explorer, batch)"),
            ("e / b / s", "Explorer / Batch / Settings (dashboard)"),
            ("1-5", "Switch analysis tab"),
            ("Home / End", "Jump to top / bottom"),
        ];

        let table_rows: Vec<Row> = rows
            .iter()
            .map(|(key, action)| {
                Row::new(vec![
                    Cell::new(format!("{:<14}", key)).style(theme.highlight_text()),
                    Cell::new(action.to_string()).style(theme.text()),
                ])
            })
            .collect();

        let table = Table::new(table_rows, [Constraint::Length(16), Constraint::Min(0)])
            .block(
                Block::default()
                    .title(" KEYBOARD SHORTCUTS ")
                    .borders(Borders::ALL)
                    .border_style(theme.border_focused())
                    .style(theme.panel()),
            )
            .header(Row::new(vec![
                Cell::new("Key").style(theme.table_header()),
                Cell::new("Action").style(theme.table_header()),
            ]))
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
