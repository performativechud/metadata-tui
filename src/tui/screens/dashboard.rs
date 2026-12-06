//! Dashboard screen

use crate::tui::app::{App, FocusedPanel, Screen};
use crate::tui::screens::CompareScreen;
use crate::tui::widgets::{kv_line, section_block, summary_lines};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph, Wrap},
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
                if app.batch.files.is_empty() {
                    let dir = app.file_explorer.current_dir.clone();
                    let recursive = app.config.scanning.recursive;
                    if app.batch.add_directory(dir, recursive).await.is_ok() {
                        app.set_status(format!("Queued {} files", app.batch.files.len()));
                    }
                }
                app.current_screen = Screen::Batch;
            }
            (KeyCode::Char('s'), KeyModifiers::NONE) => {
                app.current_screen = Screen::Settings;
            }
            (KeyCode::Char('c'), KeyModifiers::NONE) => {
                let (comparison, names) =
                    CompareScreen::build(app.current_result.as_ref(), &app.history);
                app.compare.comparison = comparison;
                app.compare.names = names;
                app.compare.scroll = 0;
                app.current_screen = Screen::Compare;
            }
            (KeyCode::Char('t'), KeyModifiers::NONE) => {
                app.current_screen = Screen::Timeline;
            }
            (KeyCode::Char('u'), KeyModifiers::NONE) => {
                app.current_screen = Screen::Duplicates;
            }
            (KeyCode::Char('f'), KeyModifiers::NONE) => {
                app.current_screen = Screen::FormatInspector;
            }
            (KeyCode::Char('/'), KeyModifiers::NONE) => {
                // Search - focus file explorer
                app.current_screen = Screen::FileExplorer;
            }
            (KeyCode::PageUp, _) => match app.focused_panel {
                FocusedPanel::Metadata => {
                    let current = *app.dashboard.metadata_scroll.borrow();
                    *app.dashboard.metadata_scroll.borrow_mut() = current.saturating_sub(5);
                }
                FocusedPanel::Gps => {
                    let current = *app.dashboard.gps_scroll.borrow();
                    *app.dashboard.gps_scroll.borrow_mut() = current.saturating_sub(5);
                }
                _ => {}
            },
            (KeyCode::PageDown, _) => match app.focused_panel {
                FocusedPanel::Metadata => {
                    let current = *app.dashboard.metadata_scroll.borrow();
                    *app.dashboard.metadata_scroll.borrow_mut() = current.saturating_add(5);
                }
                FocusedPanel::Gps => {
                    let current = *app.dashboard.gps_scroll.borrow();
                    *app.dashboard.gps_scroll.borrow_mut() = current.saturating_add(5);
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    fn handle_up(&self, app: &App) {
        match app.focused_panel {
            FocusedPanel::Explorer => {
                let mut state = self.recent_state.borrow_mut();
                if let Some(selected) = state.selected() {
                    if selected > 0 {
                        state.select(Some(selected - 1));
                    }
                }
            }
            FocusedPanel::Metadata => {
                let current = *self.metadata_scroll.borrow();
                *self.metadata_scroll.borrow_mut() = current.saturating_sub(1);
            }
            FocusedPanel::Gps => {
                let current = *self.gps_scroll.borrow();
                *self.gps_scroll.borrow_mut() = current.saturating_sub(1);
            }
            _ => {}
        }
    }

    fn handle_down(&self, app: &App) {
        let recent_count = app.history.len();

        match app.focused_panel {
            FocusedPanel::Explorer => {
                let mut state = self.recent_state.borrow_mut();
                if let Some(selected) = state.selected() {
                    if selected + 1 < recent_count {
                        state.select(Some(selected + 1));
                    }
                } else if recent_count > 0 {
                    state.select(Some(0));
                }
            }
            FocusedPanel::Metadata => {
                let current = *self.metadata_scroll.borrow();
                *self.metadata_scroll.borrow_mut() = current.saturating_add(1);
            }
            FocusedPanel::Gps => {
                let current = *self.gps_scroll.borrow();
                *self.gps_scroll.borrow_mut() = current.saturating_add(1);
            }
            _ => {}
        }
    }

    /// Render the dashboard
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        // Two columns with a two-cell gutter; each column is stacked sections.
        let columns = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(34), Constraint::Min(0)])
            .spacing(2)
            .split(area);

        let left_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(columns[0]);

        let right_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(55), // Metadata
                Constraint::Percentage(45), // Location
            ])
            .split(columns[1]);

        app.dashboard.render_recent(frame, left_chunks[0], app);
        app.dashboard
            .render_file_overview(frame, left_chunks[1], app);
        app.dashboard.render_metadata(frame, right_chunks[0], app);
        app.dashboard.render_gps(frame, right_chunks[1], app);
    }

    fn render_recent(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == FocusedPanel::Explorer;
        let block = section_block(format!("Recent ({})", app.history.len()), is_focused, theme);

        if app.history.is_empty() {
            let paragraph = Paragraph::new(vec![
                Line::default(),
                Line::from(Span::styled("  No recent files", theme.muted_text())),
                Line::from(Span::styled("  Press e to browse", theme.dim_text())),
            ])
            .block(block);
            frame.render_widget(paragraph, area);
            return;
        }

        let items: Vec<ListItem> = app
            .history
            .iter()
            .map(|result| {
                ListItem::new(Line::from(Span::styled(
                    result.file_info.name.clone(),
                    theme.text(),
                )))
            })
            .collect();

        let list = List::new(items)
            .block(block)
            .style(theme.text())
            .highlight_style(theme.selected())
            .highlight_symbol("▸ ");

        frame.render_stateful_widget(list, area, &mut self.recent_state.borrow_mut());
    }

    fn render_file_overview(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == FocusedPanel::Overview;

        let lines = if let Some(ref result) = app.current_result {
            let info = &result.file_info;
            let mut lines = vec![
                kv_line("name", info.name.clone(), theme),
                kv_line("format", info.mime_type.clone(), theme),
                kv_line("size", crate::utils::format_size(info.size), theme),
            ];

            if let Some((w, h)) = info.dimensions {
                lines.push(kv_line("dimensions", format!("{}×{}", w, h), theme));
            }
            if let Some(modified) = info.modified {
                lines.push(kv_line(
                    "modified",
                    modified.format("%Y-%m-%d %H:%M").to_string(),
                    theme,
                ));
            }
            lines.push(kv_line("sha256", short_hash(&result.hashes.sha256), theme));
            lines
        } else {
            vec![
                Line::default(),
                Line::from(Span::styled("  Select a file", theme.muted_text())),
            ]
        };

        let paragraph = Paragraph::new(lines)
            .block(section_block("Overview", is_focused, theme))
            .wrap(Wrap { trim: false });

        frame.render_widget(paragraph, area);
    }

    fn render_metadata(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == FocusedPanel::Metadata;

        let lines = if let Some(ref result) = app.current_result {
            if let Some(ref meta) = result.metadata {
                let summary = meta.format_summary();
                let lines = summary_lines(&summary, theme);
                if lines.is_empty() {
                    vec![Line::from(Span::styled(
                        "  No EXIF metadata",
                        theme.muted_text(),
                    ))]
                } else {
                    lines
                }
            } else {
                vec![Line::from(Span::styled(
                    "  No EXIF metadata",
                    theme.muted_text(),
                ))]
            }
        } else {
            vec![Line::from(Span::styled("  —", theme.dim_text()))]
        };

        let offset = *self.metadata_scroll.borrow() as usize;
        let lines: Vec<Line> = lines.into_iter().skip(offset).collect();
        let paragraph = Paragraph::new(lines)
            .block(section_block("Metadata", is_focused, theme))
            .wrap(Wrap { trim: false });

        frame.render_widget(paragraph, area);
    }

    fn render_gps(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == FocusedPanel::Gps;

        let lines = if let Some(ref result) = app.current_result {
            if let Some(ref gps) = result.gps {
                if gps.has_coordinates() {
                    summary_lines(&gps.format_summary(), theme)
                } else {
                    vec![Line::from(Span::styled(
                        "  No location data",
                        theme.muted_text(),
                    ))]
                }
            } else {
                vec![Line::from(Span::styled(
                    "  No location data",
                    theme.muted_text(),
                ))]
            }
        } else {
            vec![Line::from(Span::styled("  —", theme.dim_text()))]
        };

        let offset = *self.gps_scroll.borrow() as usize;
        let lines: Vec<Line> = lines.into_iter().skip(offset).collect();
        let paragraph = Paragraph::new(lines)
            .block(section_block("Location", is_focused, theme))
            .wrap(Wrap { trim: false });

        frame.render_widget(paragraph, area);
    }
}

fn short_hash(sha: &str) -> String {
    if sha.len() > 16 {
        format!("{}…{}", &sha[..8], &sha[sha.len() - 4..])
    } else {
        sha.to_string()
    }
}

impl Default for DashboardScreen {
    fn default() -> Self {
        Self::new()
    }
}
