//! Format inspector: format identification and the raw extracted field list.

use crate::tui::widgets::{kv_line, section_block};
use crate::tui::App;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};

pub struct FormatInspectorScreen {
    pub scroll: u16,
}

impl FormatInspectorScreen {
    pub fn new() -> Self {
        Self { scroll: 0 }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let block = section_block("Format inspector", false, theme);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let Some(result) = &app.current_result else {
            let paragraph = Paragraph::new(vec![
                Line::from(Span::styled(
                    "  Analyze a file to inspect its format",
                    theme.muted_text(),
                )),
                Line::from(Span::styled(
                    "  Select a file with Enter to analyze it",
                    theme.dim_text(),
                )),
            ]);
            frame.render_widget(paragraph, inner);
            return;
        };

        let document = &result.document;
        let mut lines = Vec::new();

        lines.push(Line::from(Span::styled("  Signature", theme.group())));
        if let Some(format) = &document.format {
            lines.push(kv_line("format", format.name.clone(), theme));
            lines.push(kv_line("family", format!("{:?}", format.family), theme));
            lines.push(kv_line(
                "confidence",
                format!("{:.0}%", format.confidence * 100.0),
                theme,
            ));
            if let Some(signature) = &format.signature_match {
                lines.push(kv_line("signature", signature.clone(), theme));
            }
            if let Some(mismatch) = &format.extension_mismatch {
                lines.push(kv_line("mismatch", mismatch.clone(), theme));
            }
        } else {
            lines.push(kv_line("format", "unidentified", theme));
        }

        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            format!("  Fields ({})", document.fields.len()),
            theme.group(),
        )));

        let mut fields: Vec<_> = document.fields.iter().collect();
        fields.sort_by(|a, b| a.name.cmp(&b.name));
        for field in fields {
            lines.push(Line::from(vec![
                Span::styled(format!("  {:<28}", field.name), theme.muted_text()),
                Span::styled(field.value.display(), theme.text()),
            ]));
        }

        if !document.diagnostics.is_empty() {
            lines.push(Line::default());
            lines.push(Line::from(Span::styled(
                format!("  Diagnostics ({})", document.diagnostics.len()),
                theme.group(),
            )));
            for diagnostic in &document.diagnostics {
                lines.push(Line::from(Span::styled(
                    format!("  · {}", diagnostic.message),
                    theme.dim_text(),
                )));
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
                app.format_inspector.scroll = app.format_inspector.scroll.saturating_sub(1);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.format_inspector.scroll = app.format_inspector.scroll.saturating_add(1);
            }
            (KeyCode::PageUp, _) => {
                app.format_inspector.scroll = app.format_inspector.scroll.saturating_sub(10);
            }
            (KeyCode::PageDown, _) => {
                app.format_inspector.scroll = app.format_inspector.scroll.saturating_add(10);
            }
            (KeyCode::Home, _) => app.format_inspector.scroll = 0,
            _ => {}
        }
        Ok(())
    }
}

impl Default for FormatInspectorScreen {
    fn default() -> Self {
        Self::new()
    }
}
