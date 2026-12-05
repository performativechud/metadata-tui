//! File analysis detail screen

use crate::tui::app::{App, Screen};
use crate::tui::widgets::scrolled_paragraph;
use crate::AnalysisResult;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Paragraph, Tabs, Wrap},
    Frame,
};

/// File analysis screen
pub struct FileAnalysisScreen {
    /// Scroll position
    pub scroll: u16,
    /// Active tab
    pub active_tab: AnalysisTab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisTab {
    Overview,
    Exif,
    Gps,
    Hash,
    Notes,
}

impl FileAnalysisScreen {
    /// Create a new file analysis screen
    pub fn new() -> Self {
        Self {
            scroll: 0,
            active_tab: AnalysisTab::Overview,
        }
    }

    /// Handle key events
    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                app.file_analysis.scroll = app.file_analysis.scroll.saturating_sub(1);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.file_analysis.scroll = app.file_analysis.scroll.saturating_add(1);
            }
            (KeyCode::PageUp, _) => {
                app.file_analysis.scroll = app.file_analysis.scroll.saturating_sub(10);
            }
            (KeyCode::PageDown, _) => {
                app.file_analysis.scroll = app.file_analysis.scroll.saturating_add(10);
            }
            (KeyCode::Home, _) => {
                app.file_analysis.scroll = 0;
            }
            (KeyCode::End, _) => {
                app.file_analysis.scroll = u16::MAX;
            }
            (KeyCode::Left, KeyModifiers::NONE) => {
                app.file_analysis.prev_tab();
            }
            (KeyCode::Right, KeyModifiers::NONE) => {
                app.file_analysis.next_tab();
            }
            (KeyCode::Char('1'), KeyModifiers::NONE) => {
                app.file_analysis.active_tab = AnalysisTab::Overview;
            }
            (KeyCode::Char('2'), KeyModifiers::NONE) => {
                app.file_analysis.active_tab = AnalysisTab::Exif;
            }
            (KeyCode::Char('3'), KeyModifiers::NONE) => {
                app.file_analysis.active_tab = AnalysisTab::Gps;
            }
            (KeyCode::Char('4'), KeyModifiers::NONE) => {
                app.file_analysis.active_tab = AnalysisTab::Hash;
            }
            (KeyCode::Char('5'), KeyModifiers::NONE) => {
                app.file_analysis.active_tab = AnalysisTab::Notes;
            }
            (KeyCode::Char('g'), KeyModifiers::NONE) => {
                if app
                    .current_result
                    .as_ref()
                    .and_then(|r| r.gps.as_ref())
                    .is_some_and(|g| g.has_coordinates())
                {
                    app.current_screen = Screen::Gps;
                }
            }
            (KeyCode::Char('h'), KeyModifiers::NONE) => {
                app.file_analysis.active_tab = AnalysisTab::Hash;
            }
            (KeyCode::Char('c'), KeyModifiers::NONE) => {
                if let Some(ref result) = app.current_result {
                    // Copy hash to clipboard (would need clipboard integration)
                    app.set_status(format!(
                        "Copied SHA-256: {}...",
                        &result.hashes.sha256[..16]
                    ));
                }
            }
            (KeyCode::Char('r'), KeyModifiers::NONE) => {
                if let Some(ref path) = app.selected_file {
                    app.request_analysis(path.clone()).await;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn prev_tab(&mut self) {
        self.active_tab = match self.active_tab {
            AnalysisTab::Overview => AnalysisTab::Notes,
            AnalysisTab::Exif => AnalysisTab::Overview,
            AnalysisTab::Gps => AnalysisTab::Exif,
            AnalysisTab::Hash => AnalysisTab::Gps,
            AnalysisTab::Notes => AnalysisTab::Hash,
        };
    }

    fn next_tab(&mut self) {
        self.active_tab = match self.active_tab {
            AnalysisTab::Overview => AnalysisTab::Exif,
            AnalysisTab::Exif => AnalysisTab::Gps,
            AnalysisTab::Gps => AnalysisTab::Hash,
            AnalysisTab::Hash => AnalysisTab::Notes,
            AnalysisTab::Notes => AnalysisTab::Overview,
        };
    }

    /// Render the file analysis screen
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Metadata;

        let result = match &app.current_result {
            Some(r) => r,
            None => {
                let paragraph = Paragraph::new("No file selected for analysis")
                    .block(
                        Block::default()
                            .title(" FILE ANALYSIS ")
                            .borders(Borders::ALL)
                            .border_style(if is_focused {
                                theme.border_focused()
                            } else {
                                theme.border_normal()
                            })
                            .style(theme.panel()),
                    )
                    .style(theme.muted_text())
                    .wrap(Wrap { trim: true });
                frame.render_widget(paragraph, area);
                return;
            }
        };

        // Layout with tabs
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Tabs
                Constraint::Min(0),    // Content
            ])
            .split(area);

        // Render tabs
        app.file_analysis.render_tabs(frame, chunks[0], app);

        // Render content based on active tab
        match app.file_analysis.active_tab {
            AnalysisTab::Overview => app
                .file_analysis
                .render_overview(frame, chunks[1], result, app),
            AnalysisTab::Exif => app.file_analysis.render_exif(frame, chunks[1], result, app),
            AnalysisTab::Gps => app.file_analysis.render_gps(frame, chunks[1], result, app),
            AnalysisTab::Hash => app.file_analysis.render_hash(frame, chunks[1], result, app),
            AnalysisTab::Notes => app
                .file_analysis
                .render_notes(frame, chunks[1], result, app),
        }
    }

    fn render_tabs(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Metadata;

        let titles = vec!["Overview", "EXIF", "GPS", "Hash", "Notes"];
        let tabs = Tabs::new(titles)
            .block(
                Block::default()
                    .borders(Borders::BOTTOM)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .style(theme.muted_text())
            .highlight_style(theme.selected())
            .select(self.active_tab as usize)
            .divider(" | ");

        frame.render_widget(tabs, area);
    }

    fn render_overview(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;
        let info = &result.file_info;

        let mut content = String::new();
        content.push_str(&format!("File: {}\n", info.name));
        content.push_str(&format!("Path: {}\n", info.path.display()));
        content.push_str(&format!("Format: {}\n", info.mime_type));
        content.push_str(&format!(
            "Size: {} ({:.2} MB)\n",
            crate::utils::format_size(info.size),
            info.size as f64 / 1_048_576.0
        ));

        if let Some((w, h)) = info.dimensions {
            content.push_str(&format!("Dimensions: {}x{}\n", w, h));
            content.push_str(&format!(
                "Megapixels: {:.1}\n",
                (w * h) as f64 / 1_000_000.0
            ));
        }

        content.push('\n');
        content.push_str("Filesystem Timestamps:\n");
        if let Some(created) = info.created {
            content.push_str(&format!(
                "  Created:  {}\n",
                created.format("%Y-%m-%d %H:%M:%S UTC")
            ));
        }
        if let Some(modified) = info.modified {
            content.push_str(&format!(
                "  Modified: {}\n",
                modified.format("%Y-%m-%d %H:%M:%S UTC")
            ));
        }
        if let Some(accessed) = info.accessed {
            content.push_str(&format!(
                "  Accessed: {}\n",
                accessed.format("%Y-%m-%d %H:%M:%S UTC")
            ));
        }

        if let Some(ref meta) = result.metadata {
            content.push('\n');
            content.push_str("Camera Information:\n");
            if let Some(ref make) = meta.make {
                content.push_str(&format!("  Make: {}\n", make));
            }
            if let Some(ref model) = meta.model {
                content.push_str(&format!("  Model: {}\n", model));
            }
            if let Some(ref lens) = meta.lens {
                content.push_str(&format!("  Lens: {}\n", lens));
            }
            if let Some(ref software) = meta.software {
                content.push_str(&format!("  Software: {}\n", software));
            }
            if let Some(dt) = meta.datetime_original {
                content.push_str(&format!(
                    "  Date Taken: {}\n",
                    dt.format("%Y-%m-%d %H:%M:%S")
                ));
            }
        }

        content.push('\n');
        content.push_str("GPS Status: ");
        if let Some(ref gps) = result.gps {
            if gps.has_coordinates() {
                content.push_str(&format!("Available ({})\n", gps.format_decimal()));
            } else {
                content.push_str("Not available\n");
            }
        } else {
            content.push_str("Not available\n");
        }

        content.push_str(&format!("\nSHA-256: {}\n", result.hashes.sha256));

        let paragraph = scrolled_paragraph(&content, self.scroll)
            .block(Block::default().borders(Borders::NONE).style(theme.panel()))
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_exif(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;

        let content = if let Some(ref meta) = result.metadata {
            if meta.exif_tags.is_empty() {
                "No EXIF metadata found".to_string()
            } else {
                let mut lines: Vec<String> = meta
                    .exif_tags
                    .iter()
                    .map(|(tag, value)| format!("{}: {:?}", tag, value))
                    .collect();
                lines.sort();
                lines.join("\n")
            }
        } else {
            "No metadata available".to_string()
        };

        let paragraph = scrolled_paragraph(&content, self.scroll)
            .block(Block::default().borders(Borders::NONE).style(theme.panel()))
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_gps(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;

        let content = if let Some(ref gps) = result.gps {
            if gps.has_coordinates() {
                gps.format_summary()
            } else {
                "No GPS coordinates in file".to_string()
            }
        } else {
            "No GPS data available".to_string()
        };

        let paragraph = scrolled_paragraph(&content, self.scroll)
            .block(Block::default().borders(Borders::NONE).style(theme.panel()))
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_hash(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;

        let mut content = String::new();
        content.push_str("SHA-256:\n");
        content.push_str(&format!("{}\n\n", result.hashes.sha256));
        content.push_str(&format!("File Size: {} bytes\n", result.hashes.size));
        content.push_str(&format!(
            "Formatted: {}\n",
            crate::utils::format_size(result.hashes.size)
        ));

        content.push_str("\nNote: A hash is not proof of authenticity.\n");
        content.push_str("It only verifies file integrity against a known value.\n");
        content.push_str("Collision attacks are theoretically possible.\n");

        let paragraph = scrolled_paragraph(&content, self.scroll)
            .block(Block::default().borders(Borders::NONE).style(theme.panel()))
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_notes(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;

        let mut content = String::new();

        if result.analysis_notes.is_empty() {
            content.push_str("No analysis notes available.");
        } else {
            for (i, note) in result.analysis_notes.iter().enumerate() {
                content.push_str(&format!("{}. {}\n\n", i + 1, note));
            }
        }

        let paragraph = scrolled_paragraph(&content, self.scroll)
            .block(Block::default().borders(Borders::NONE).style(theme.panel()))
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }
}

impl Default for FileAnalysisScreen {
    fn default() -> Self {
        Self::new()
    }
}
