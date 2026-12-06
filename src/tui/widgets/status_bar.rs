//! Footer widget: status message on the left, contextual keys on the right
//! merged into a single line.

use crate::tui::theme::Theme;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

/// Footer widget
pub struct StatusBar<'a> {
    status: &'a str,
    error: Option<&'a str>,
    shortcuts: &'a [(&'static str, &'static str)],
    theme: &'a Theme,
}

impl<'a> StatusBar<'a> {
    pub fn new(
        status: &'a str,
        error: Option<&'a str>,
        shortcuts: &'a [(&'static str, &'static str)],
        theme: &'a Theme,
    ) -> Self {
        Self {
            status,
            error,
            shortcuts,
            theme,
        }
    }
}

impl Widget for StatusBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let theme = self.theme;

        let status_span = if let Some(error) = self.error {
            Span::styled(format!(" {}", error), theme.error_text())
        } else {
            Span::styled(format!(" {}", self.status), theme.muted_text())
        };

        let mut hint_spans: Vec<Span> = Vec::new();
        let mut hint_width = 0usize;
        for (i, (key, action)) in self.shortcuts.iter().enumerate() {
            if i > 0 {
                hint_spans.push(Span::styled(" · ", theme.dim_text()));
                hint_width += 3;
            }
            hint_spans.push(Span::styled((*key).to_string(), theme.highlight_text()));
            hint_spans.push(Span::styled(format!(" {}", action), theme.dim_text()));
            hint_width += key.chars().count() + 1 + action.chars().count();
        }

        let right_width = (hint_width as u16).saturating_add(1).min(area.width);
        let chunks =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(right_width)]).split(area);

        Paragraph::new(Line::from(status_span))
            .style(theme.footer())
            .render(chunks[0], buf);

        if !hint_spans.is_empty() {
            Paragraph::new(Line::from(hint_spans))
                .style(theme.footer())
                .alignment(ratatui::layout::Alignment::Right)
                .render(chunks[1], buf);
        }
    }
}
