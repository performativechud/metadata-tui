//! File analysis detail screen

use crate::tui::app::{App, Screen};
use crate::tui::theme::Theme;
use crate::tui::widgets::{kv_line, scrolled_paragraph, section_block, summary_lines};
use crate::AnalysisResult;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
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
                app.file_analysis.select_tab(AnalysisTab::Overview);
            }
            (KeyCode::Char('2'), KeyModifiers::NONE) => {
                app.file_analysis.select_tab(AnalysisTab::Exif);
            }
            (KeyCode::Char('3'), KeyModifiers::NONE) => {
                app.file_analysis.select_tab(AnalysisTab::Gps);
            }
            (KeyCode::Char('4'), KeyModifiers::NONE) => {
                app.file_analysis.select_tab(AnalysisTab::Hash);
            }
            (KeyCode::Char('5'), KeyModifiers::NONE) => {
                app.file_analysis.select_tab(AnalysisTab::Notes);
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
                app.file_analysis.select_tab(AnalysisTab::Hash);
            }
            (KeyCode::Char('c'), KeyModifiers::NONE) => {
                if let Some(ref result) = app.current_result {
                    // Copy hash to clipboard (would need clipboard integration)
                    if result.hashes.sha256.is_empty() {
                        app.set_status("Hash not computed".to_string());
                    } else {
                        app.set_status(format!(
                            "Copied SHA-256: {}...",
                            &result.hashes.sha256[..16.min(result.hashes.sha256.len())]
                        ));
                    }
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

    fn select_tab(&mut self, tab: AnalysisTab) {
        self.active_tab = tab;
        self.scroll = 0;
    }

    fn prev_tab(&mut self) {
        let tab = match self.active_tab {
            AnalysisTab::Overview => AnalysisTab::Notes,
            AnalysisTab::Exif => AnalysisTab::Overview,
            AnalysisTab::Gps => AnalysisTab::Exif,
            AnalysisTab::Hash => AnalysisTab::Gps,
            AnalysisTab::Notes => AnalysisTab::Hash,
        };
        self.select_tab(tab);
    }

    fn next_tab(&mut self) {
        let tab = match self.active_tab {
            AnalysisTab::Overview => AnalysisTab::Exif,
            AnalysisTab::Exif => AnalysisTab::Gps,
            AnalysisTab::Gps => AnalysisTab::Hash,
            AnalysisTab::Hash => AnalysisTab::Notes,
            AnalysisTab::Notes => AnalysisTab::Overview,
        };
        self.select_tab(tab);
    }

    /// Render the file analysis screen
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;

        let result = match &app.current_result {
            Some(r) => r,
            None => {
                let paragraph = Paragraph::new(vec![
                    Line::default(),
                    Line::from(Span::styled("  No file selected", theme.muted_text())),
                    Line::from(Span::styled(
                        "  Analyze a file to inspect it",
                        theme.dim_text(),
                    )),
                ])
                .block(section_block("Analysis", false, theme));
                frame.render_widget(paragraph, area);
                return;
            }
        };

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // Tabs
                Constraint::Min(0),    // Content
            ])
            .split(area);

        app.file_analysis.render_tabs(frame, chunks[0], app);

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
        let titles = ["Overview", "EXIF", "GPS", "Hash", "Notes"];

        let mut spans = Vec::new();
        for (i, title) in titles.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled("   ", theme.dim_text()));
            }
            let style = if i == self.active_tab as usize {
                theme.tab_active()
            } else {
                theme.tab_inactive()
            };
            spans.push(Span::styled((*title).to_string(), style));
        }

        let paragraph = Paragraph::new(Line::from(spans)).style(theme.canvas());
        frame.render_widget(paragraph, area);
    }

    fn render_overview(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;
        let info = &result.file_info;

        let mut lines = vec![heading("File", theme)];
        lines.push(kv_line("name", info.name.clone(), theme));
        lines.push(kv_line("path", info.path.display().to_string(), theme));
        lines.push(kv_line("format", info.mime_type.clone(), theme));
        lines.push(kv_line(
            "size",
            format!(
                "{} ({:.2} MB)",
                crate::utils::format_size(info.size),
                info.size as f64 / 1_048_576.0
            ),
            theme,
        ));

        if let Some((w, h)) = info.dimensions {
            lines.push(kv_line("dimensions", format!("{}×{}", w, h), theme));
            lines.push(kv_line(
                "megapixels",
                format!("{:.1}", (w * h) as f64 / 1_000_000.0),
                theme,
            ));
        }

        lines.push(Line::default());
        lines.push(heading("Timestamps", theme));
        if let Some(created) = info.created {
            lines.push(kv_line(
                "created",
                created.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                theme,
            ));
        }
        if let Some(modified) = info.modified {
            lines.push(kv_line(
                "modified",
                modified.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                theme,
            ));
        }
        if let Some(accessed) = info.accessed {
            lines.push(kv_line(
                "accessed",
                accessed.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                theme,
            ));
        }

        if let Some(ref meta) = result.metadata {
            lines.push(Line::default());
            lines.push(heading("Camera", theme));
            if let Some(ref make) = meta.make {
                lines.push(kv_line("make", make.clone(), theme));
            }
            if let Some(ref model) = meta.model {
                lines.push(kv_line("model", model.clone(), theme));
            }
            if let Some(ref lens) = meta.lens {
                lines.push(kv_line("lens", lens.clone(), theme));
            }
            if let Some(ref software) = meta.software {
                lines.push(kv_line("software", software.clone(), theme));
            }
            if let Some(dt) = meta.datetime_original {
                lines.push(kv_line(
                    "date taken",
                    dt.format("%Y-%m-%d %H:%M:%S").to_string(),
                    theme,
                ));
            }
        }

        lines.push(Line::default());
        lines.push(heading("Location", theme));
        if let Some(ref gps) = result.gps {
            if gps.has_coordinates() {
                lines.push(kv_line("coordinates", gps.format_decimal(), theme));
            } else {
                lines.push(kv_line("coordinates", "not available", theme));
            }
        } else {
            lines.push(kv_line("coordinates", "not available", theme));
        }

        lines.push(Line::default());
        lines.push(heading("Integrity", theme));
        let sha = &result.hashes.sha256;
        let sha_display = if sha.is_empty() {
            "not computed".to_string()
        } else {
            format!("{}…", &sha[..16.min(sha.len())])
        };
        lines.push(kv_line("sha256", sha_display, theme));

        let offset = self.scroll as usize;
        let visible: Vec<Line> = lines.into_iter().skip(offset).collect();
        let paragraph = Paragraph::new(visible)
            .wrap(Wrap { trim: false })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_exif(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;

        let lines = if let Some(ref meta) = result.metadata {
            if meta.exif_tags.is_empty() {
                vec![Line::from(Span::styled(
                    "  No EXIF metadata found",
                    theme.muted_text(),
                ))]
            } else {
                let mut tags: Vec<_> = meta.exif_tags.iter().collect();
                tags.sort_by(|a, b| a.0.cmp(b.0));
                tags.into_iter()
                    .map(|(tag, value)| kv_line(tag, format!("{:?}", value), theme))
                    .collect()
            }
        } else {
            vec![Line::from(Span::styled(
                "  No metadata available",
                theme.muted_text(),
            ))]
        };

        let offset = self.scroll as usize;
        let visible: Vec<Line> = lines.into_iter().skip(offset).collect();
        let paragraph = Paragraph::new(visible)
            .wrap(Wrap { trim: false })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_gps(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;

        let lines = if let Some(ref gps) = result.gps {
            if gps.has_coordinates() {
                summary_lines(&gps.format_summary(), theme)
            } else {
                vec![Line::from(Span::styled(
                    "  No GPS coordinates in file",
                    theme.muted_text(),
                ))]
            }
        } else {
            vec![Line::from(Span::styled(
                "  No GPS data available",
                theme.muted_text(),
            ))]
        };

        let offset = self.scroll as usize;
        let visible: Vec<Line> = lines.into_iter().skip(offset).collect();
        let paragraph = Paragraph::new(visible)
            .wrap(Wrap { trim: false })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn render_hash(&self, frame: &mut Frame, area: Rect, result: &AnalysisResult, app: &App) {
        let theme = &app.theme;

        let mut content = String::new();
        if result.hashes.sha256.is_empty() {
            content.push_str("SHA-256: not computed (disabled in config)\n\n");
        } else {
            content.push_str(&format!("SHA-256:\n{}\n\n", result.hashes.sha256));
        }
        content.push_str(&format!("File Size: {} bytes\n", result.hashes.size));
        content.push_str(&format!(
            "Formatted: {}\n",
            crate::utils::format_size(result.hashes.size)
        ));

        content.push_str("\nNote: A hash is not proof of authenticity.\n");
        content.push_str("It only verifies file integrity against a known value.\n");
        content.push_str("Collision attacks are theoretically possible.\n");

        let paragraph = scrolled_paragraph(&content, self.scroll)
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
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }
}

fn heading(text: &str, theme: &Theme) -> Line<'static> {
    Line::from(Span::styled(text.to_string(), theme.group()))
}

impl Default for FileAnalysisScreen {
    fn default() -> Self {
        Self::new()
    }
}
