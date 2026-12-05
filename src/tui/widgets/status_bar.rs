//! Status bar widget

use crate::tui::theme::Theme;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Paragraph, Widget},
};

/// Status bar widget
pub struct StatusBar<'a> {
    status: &'a str,
    error: Option<&'a str>,
    theme: &'a Theme,
}

impl<'a> StatusBar<'a> {
    pub fn new(status: &'a str, error: Option<&'a str>, theme: &'a Theme) -> Self {
        Self {
            status,
            error,
            theme,
        }
    }
}

impl Widget for StatusBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let theme = self.theme;

        let content = if let Some(error) = self.error {
            Span::styled(error, theme.error_text())
        } else {
            Span::styled(self.status, theme.text())
        };

        let line = Line::from(vec![
            Span::styled(" STATUS ", theme.header()),
            Span::raw("  "),
            content,
        ]);

        let paragraph = Paragraph::new(line)
            .block(Block::default().style(theme.footer()))
            .alignment(ratatui::layout::Alignment::Left);

        paragraph.render(area, buf);
    }
}
