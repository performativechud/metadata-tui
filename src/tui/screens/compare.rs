//! Compare screen: diff the current result against the previous one.

use crate::model::Comparison;
use crate::tui::widgets::section_block;
use crate::tui::{app::App, theme::Theme};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};

pub struct CompareScreen {
    pub scroll: u16,
    pub comparison: Option<Comparison>,
    /// Display names for the two compared files.
    pub names: Option<(String, String)>,
}

impl CompareScreen {
    pub fn new() -> Self {
        Self {
            scroll: 0,
            comparison: None,
            names: None,
        }
    }

    /// Recompute the comparison from the current result and the newest
    /// different entry in the history.
    pub fn build(
        current: Option<&crate::AnalysisResult>,
        history: &[crate::AnalysisResult],
    ) -> (Option<Comparison>, Option<(String, String)>) {
        let other = history
            .iter()
            .find(|r| current.is_none_or(|c| c.file_info.path != r.file_info.path));
        match (current, other) {
            (Some(a), Some(b)) => (
                Some(crate::analysis::compare_documents(&b.document, &a.document)),
                Some((b.file_info.name.clone(), a.file_info.name.clone())),
            ),
            _ => (None, None),
        }
    }

    /// Refresh from the app state and reset scroll.
    pub fn refresh(&mut self, app: &App) {
        let (comparison, names) = Self::build(app.current_result.as_ref(), &app.history);
        self.comparison = comparison;
        self.names = names;
        self.scroll = 0;
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let block = section_block("Compare", false, theme);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let Some(comparison) = &self.comparison else {
            let paragraph = Paragraph::new(vec![
                Line::default(),
                Line::from(Span::styled(
                    "Need two analyzed files to compare",
                    theme.muted_text(),
                )),
                Line::from(Span::styled(
                    "Analyze more files, then reopen this screen",
                    theme.dim_text(),
                )),
            ]);
            frame.render_widget(paragraph, inner);
            return;
        };

        let (left, right) = self
            .names
            .clone()
            .unwrap_or_else(|| ("file a".to_string(), "file b".to_string()));

        let mut lines = vec![
            Line::from(vec![
                Span::styled(format!("  {}", left), theme.muted_text()),
                Span::styled("  vs  ", theme.dim_text()),
                Span::styled(right, theme.text()),
            ]),
            Line::default(),
        ];

        if comparison.hash_match {
            lines.push(Line::from(Span::styled(
                "  hashes match",
                theme.success_text(),
            )));
        }
        if let Some(distance) = comparison.gps_distance_km {
            lines.push(Line::from(Span::styled(
                format!("  gps distance {:.2} km", distance),
                theme.info_text(),
            )));
        }
        if comparison.hash_match || comparison.gps_distance_km.is_some() {
            lines.push(Line::default());
        }

        append_group(&mut lines, "changed", &comparison.changed, theme);
        append_group(&mut lines, "only in left", &comparison.only_in_a, theme);
        append_group(&mut lines, "only in right", &comparison.only_in_b, theme);

        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            format!("  {} fields identical", comparison.identical.len()),
            theme.dim_text(),
        )));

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
                app.compare.scroll = app.compare.scroll.saturating_sub(1);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.compare.scroll = app.compare.scroll.saturating_add(1);
            }
            (KeyCode::PageUp, _) => {
                app.compare.scroll = app.compare.scroll.saturating_sub(10);
            }
            (KeyCode::PageDown, _) => {
                app.compare.scroll = app.compare.scroll.saturating_add(10);
            }
            (KeyCode::Home, _) => app.compare.scroll = 0,
            _ => {}
        }
        Ok(())
    }
}

fn append_group(
    lines: &mut Vec<Line<'static>>,
    heading: &str,
    diffs: &[crate::model::FieldDiff],
    theme: &Theme,
) {
    if diffs.is_empty() {
        return;
    }
    lines.push(Line::from(Span::styled(
        format!("  {}", heading),
        theme.group(),
    )));
    for diff in diffs {
        let (left, right) = match (&diff.value_a, &diff.value_b) {
            (Some(a), Some(b)) => (a.clone(), b.clone()),
            (Some(a), None) => (a.clone(), "—".to_string()),
            (None, Some(b)) => ("—".to_string(), b.clone()),
            (None, None) => ("—".to_string(), "—".to_string()),
        };
        lines.push(Line::from(vec![
            Span::styled(format!("    {:<22}", diff.label), theme.muted_text()),
            Span::styled(clip(&left, 30), theme.text()),
            Span::styled("  →  ", theme.dim_text()),
            Span::styled(clip(&right, 30), theme.text()),
        ]));
    }
    lines.push(Line::default());
}

/// Keep one long value from wrapping the whole diff row.
fn clip(value: &str, max: usize) -> String {
    if value.chars().count() > max {
        let head: String = value.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", head)
    } else {
        value.to_string()
    }
}

impl Default for CompareScreen {
    fn default() -> Self {
        Self::new()
    }
}
