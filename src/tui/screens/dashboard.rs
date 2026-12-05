//! Dashboard screen

use crate::tui::app::{App, Screen};
use crate::tui::widgets::scrolled_paragraph;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use std::cell::RefCell;

/// Dashboard screen
pub struct DashboardScreen {
    /// List state for recent files
    pub recent_state: RefCell<ListState>,
    /// Scroll offset for metadata
    pub metadata_scroll: RefCell<u16>,
    /// Scroll offset for GPS
    pub gps_scroll: RefCell<u16>,
}

impl DashboardScreen {
    /// Create a new dashboard screen
    pub fn new() -> Self {
        let mut recent_state = ListState::default();
        recent_state.select(Some(0));

        Self {
            recent_state: RefCell::new(recent_state),
            metadata_scroll: RefCell::new(0),
            gps_scroll: RefCell::new(0),
        }
    }

    /// Handle key events
    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                app.dashboard.handle_up(app);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.dashboard.handle_down(app);
            }
            (KeyCode::Enter, KeyModifiers::NONE) => {
                let selected = app.dashboard.recent_state.borrow().selected();
                if let Some(selected) = selected {
                    if selected < app.history.len() {
                        let result = app.history[selected].clone();
                        app.current_result = Some(result.clone());
                        app.selected_file = Some(result.file_info.path.clone());
                        app.current_screen = Screen::FileAnalysis;
                    }
                }
            }
            (KeyCode::Char('e'), KeyModifiers::NONE) => {
                app.current_screen = Screen::FileExplorer;
            }
            (KeyCode::Char('b'), KeyModifiers::NONE) => {
                app.current_screen = Screen::Batch;
            }
            (KeyCode::Char('s'), KeyModifiers::NONE) => {
                app.current_screen = Screen::Settings;
            }
            (KeyCode::Char('/'), KeyModifiers::NONE) => {
                // Search - focus file explorer
                app.current_screen = Screen::FileExplorer;
            }
            (KeyCode::PageUp, _) => {
                let current = *app.dashboard.metadata_scroll.borrow();
                *app.dashboard.metadata_scroll.borrow_mut() = current.saturating_sub(5);
            }
            (KeyCode::PageDown, _) => {
                let current = *app.dashboard.metadata_scroll.borrow();
                *app.dashboard.metadata_scroll.borrow_mut() = current.saturating_add(5);
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_up(&self, app: &App) {
        match app.focused_panel {
            crate::tui::app::FocusedPanel::Explorer => {
                let mut state = self.recent_state.borrow_mut();
                if let Some(selected) = state.selected() {
                    if selected > 0 {
                        state.select(Some(selected - 1));
                    }
                }
            }
            crate::tui::app::FocusedPanel::Metadata => {
                let current = *self.metadata_scroll.borrow();
                *self.metadata_scroll.borrow_mut() = current.saturating_sub(1);
            }
            crate::tui::app::FocusedPanel::Gps => {
                let current = *self.gps_scroll.borrow();
                *self.gps_scroll.borrow_mut() = current.saturating_sub(1);
            }
            _ => {}
        }
    }

    fn handle_down(&self, app: &App) {
        let recent_count = app.history.len();

        match app.focused_panel {
            crate::tui::app::FocusedPanel::Explorer => {
                let mut state = self.recent_state.borrow_mut();
                if let Some(selected) = state.selected() {
                    if selected + 1 < recent_count {
                        state.select(Some(selected + 1));
                    }
                } else if recent_count > 0 {
                    state.select(Some(0));
                }
            }
            crate::tui::app::FocusedPanel::Metadata => {
                let current = *self.metadata_scroll.borrow();
                *self.metadata_scroll.borrow_mut() = current.saturating_add(1);
            }
            crate::tui::app::FocusedPanel::Gps => {
                let current = *self.gps_scroll.borrow();
                *self.gps_scroll.borrow_mut() = current.saturating_add(1);
            }
            _ => {}
        }
    }

    /// Render the dashboard
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        // Main dashboard layout
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(35), // Left: File explorer + overview
                Constraint::Percentage(65), // Right: Metadata + GPS
            ])
            .split(area);

        // Left panel - File explorer and overview
        let left_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(55), // File explorer
                Constraint::Percentage(45), // File overview
            ])
            .split(chunks[0]);

        // Right panel - Metadata and GPS
        let right_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(55), // Metadata
                Constraint::Percentage(45), // GPS
            ])
            .split(chunks[1]);

        // Render file explorer (recent files)
        app.dashboard
            .render_file_explorer(frame, left_chunks[0], app);

        // Render file overview
        app.dashboard
            .render_file_overview(frame, left_chunks[1], app);

        // Render metadata
        app.dashboard.render_metadata(frame, right_chunks[0], app);

        // Render GPS
        app.dashboard.render_gps(frame, right_chunks[1], app);
    }

    fn render_file_explorer(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Explorer;

        let items: Vec<ListItem> = app
            .history
            .iter()
            .enumerate()
            .map(|(i, result)| {
                let style = if self.recent_state.borrow().selected() == Some(i) && is_focused {
                    theme.selected()
                } else if self.recent_state.borrow().selected() == Some(i) {
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    theme.text()
                };

                let gps_indicator = if result.gps.as_ref().is_some_and(|g| g.has_coordinates()) {
                    " 📍"
                } else {
                    ""
                };

                let meta_indicator = if result.metadata.is_some() {
                    " 📋"
                } else {
                    ""
                };

                ListItem::new(format!(
                    "{} {}{}{}",
                    if is_focused && self.recent_state.borrow().selected() == Some(i) {
                        "►"
                    } else {
                        "  "
                    },
                    result.file_info.name,
                    gps_indicator,
                    meta_indicator
                ))
                .style(style)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .title(" RECENT FILES ")
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .highlight_style(theme.selected())
            .highlight_symbol("► ");

        frame.render_stateful_widget(list, area, &mut self.recent_state.borrow_mut());
    }

    fn render_file_overview(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Overview;

        let content = if let Some(ref result) = app.current_result {
            let info = &result.file_info;
            let mut lines = vec![];

            lines.push(format!("Name: {}", info.name));
            lines.push(format!("Format: {}", info.mime_type));
            lines.push(format!("Size: {}", crate::utils::format_size(info.size)));

            if let Some((w, h)) = info.dimensions {
                lines.push(format!("Dimensions: {}x{}", w, h));
            }

            if let Some(created) = info.created {
                lines.push(format!("Created: {}", created.format("%Y-%m-%d %H:%M:%S")));
            }
            if let Some(modified) = info.modified {
                lines.push(format!(
                    "Modified: {}",
                    modified.format("%Y-%m-%d %H:%M:%S")
                ));
            }

            lines.push("".to_string());
            lines.push("Hashes:".to_string());
            lines.push(format!("  SHA-256: {}", &result.hashes.sha256[..16]));
            lines.push(format!("         {}", &result.hashes.sha256[16..32]));
            lines.push(format!("         {}", &result.hashes.sha256[32..]));

            lines.join("\n")
        } else {
            "No file selected\n\nSelect a file from the list\nor open a file to begin analysis"
                .to_string()
        };

        let paragraph = Paragraph::new(content)
            .block(
                Block::default()
                    .title(" FILE OVERVIEW ")
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_metadata(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Metadata;
        let scroll = *self.metadata_scroll.borrow();

        let content = if let Some(ref result) = app.current_result {
            if let Some(ref meta) = result.metadata {
                meta.format_summary()
            } else {
                "No EXIF metadata available".to_string()
            }
        } else {
            "No file selected".to_string()
        };

        let paragraph = scrolled_paragraph(&content, scroll)
            .block(
                Block::default()
                    .title(" METADATA ")
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_gps(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Gps;
        let scroll = *self.gps_scroll.borrow();

        let content = if let Some(ref result) = app.current_result {
            if let Some(ref gps) = result.gps {
                if gps.has_coordinates() {
                    gps.format_summary()
                } else {
                    "No GPS coordinates in file".to_string()
                }
            } else {
                "No GPS data available".to_string()
            }
        } else {
            "No file selected".to_string()
        };

        let paragraph = scrolled_paragraph(&content, scroll)
            .block(
                Block::default()
                    .title(" LOCATION ")
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }
}

impl Default for DashboardScreen {
    fn default() -> Self {
        Self::new()
    }
}
