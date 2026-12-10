//! Duplicates screen: files in the history that share a SHA-256.

use crate::model::DuplicateGroup;
use crate::tui::widgets::section_block;
use crate::tui::App;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};

pub struct DuplicatesScreen {
    pub scroll: u16,
}

impl DuplicatesScreen {
    pub fn new() -> Self {
        Self { scroll: 0 }
    }

    fn groups(app: &App) -> Vec<DuplicateGroup> {
        crate::analysis::find_duplicates(&app.history)
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let block = section_block("Duplicates", false, theme);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let groups = Self::groups(app);

        let mut lines = Vec::new();
        if groups.is_empty() {
            if app.history.len() < 2 {
                lines.push(Line::from(Span::styled(
                    "  Analyze at least two files to detect duplicates",
                    theme.muted_text(),
                )));
                lines.push(Line::from(Span::styled(
                    "  Press a on files to build a history",
                    theme.dim_text(),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    "  No duplicate files in the analyzed history",
                    theme.muted_text(),
                )));
            }
        } else {
            let wasted: u64 = groups
                .iter()
                .map(|g| {
                    g.size
                        .saturating_mul(g.files.len().saturating_sub(1) as u64)
                })
                .sum();
            lines.push(Line::from(Span::styled(
                format!(
                    "  {} groups · {} recoverable",
                    groups.len(),
                    crate::utils::format_size(wasted)
                ),
                theme.muted_text(),
            )));
            lines.push(Line::default());

            for group in &groups {
                let id = if group.sha256.len() > 16 {
                    format!("{}…", &group.sha256[..12])
                } else {
                    group.sha256.clone()
                };
                lines.push(Line::from(vec![
                    Span::styled(format!("  {}", id), theme.accent_text()),
                    Span::styled(
                        format!(
                            "  {} files · {}",
                            group.files.len(),
                            crate::utils::format_size(group.size)
                        ),
                        theme.dim_text(),
                    ),
                ]));
                for path in &group.files {
                    lines.push(Line::from(Span::styled(
                        format!("    {}", path.display()),
                        theme.text(),
                    )));
                }
                lines.push(Line::default());
            }
        }

        let offset = self.scroll as usize;
        let visible: Vec<Line> = lines.into_iter().skip(offset).collect();
        let paragraph = Paragraph::new(visible)
            .wrap(Wrap { trim: false })
            .style(theme.text());
        frame.render_widget(paragraph, inner);
    }

    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                app.duplicates.scroll = app.duplicates.scroll.saturating_sub(1);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.duplicates.scroll = app.duplicates.scroll.saturating_add(1);
            }
            (KeyCode::PageUp, _) => {
                app.duplicates.scroll = app.duplicates.scroll.saturating_sub(10);
            }
            (KeyCode::PageDown, _) => {
                app.duplicates.scroll = app.duplicates.scroll.saturating_add(10);
            }
            (KeyCode::Home, _) => app.duplicates.scroll = 0,
            _ => {}
        }
        Ok(())
    }
}

impl Default for DuplicatesScreen {
    fn default() -> Self {
        Self::new()
    }
}
