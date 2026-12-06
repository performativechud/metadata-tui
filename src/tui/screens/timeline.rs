//! Timeline screen: chronological events for the current file.

use crate::model::Timeline;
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

pub struct TimelineScreen {
    pub scroll: u16,
}

impl TimelineScreen {
    pub fn new() -> Self {
        Self { scroll: 0 }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let block = section_block("Timeline", false, theme);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let events = app.current_result.as_ref().map(|result| {
            let mut timeline: Timeline =
                crate::analysis::build_timeline(&result.document, &result.file_info);
            timeline.sort();
            timeline.events
        });

        let lines: Vec<Line> = match events {
            Some(events) if !events.is_empty() => events
                .into_iter()
                .map(|event| {
                    let when = event
                        .time
                        .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string())
                        .unwrap_or_else(|| event.raw.clone());
                    let suffix = if event.time.is_some() && !event.tz_known {
                        " (tz unknown)"
                    } else {
                        ""
                    };
                    Line::from(vec![
                        Span::styled(format!("  {:<20}", when), theme.text()),
                        Span::styled(format!("{:<22}", event.label), theme.muted_text()),
                        Span::styled(format!("{}{}", event.source, suffix), theme.dim_text()),
                    ])
                })
                .collect(),
            Some(_) => vec![Line::from(Span::styled(
                "  No timestamped events in this file",
                theme.muted_text(),
            ))],
            None => vec![Line::from(Span::styled(
                "  Analyze a file to build its timeline",
                theme.muted_text(),
            ))],
        };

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
                app.timeline.scroll = app.timeline.scroll.saturating_sub(1);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.timeline.scroll = app.timeline.scroll.saturating_add(1);
            }
            (KeyCode::PageUp, _) => {
                app.timeline.scroll = app.timeline.scroll.saturating_sub(10);
            }
            (KeyCode::PageDown, _) => {
                app.timeline.scroll = app.timeline.scroll.saturating_add(10);
            }
            (KeyCode::Home, _) => app.timeline.scroll = 0,
            _ => {}
        }
        Ok(())
    }
}

impl Default for TimelineScreen {
    fn default() -> Self {
        Self::new()
    }
}
