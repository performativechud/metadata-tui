//! Shortcut bar widget

use crate::tui::theme::Theme;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Paragraph, Widget, Wrap},
};

/// Shortcut bar widget
pub struct ShortcutBar<'a> {
    shortcuts: &'a [(&'static str, &'static str)],
    theme: &'a Theme,
}

impl<'a> ShortcutBar<'a> {
    pub fn new(shortcuts: &'a [(&'static str, &'static str)], theme: &'a Theme) -> Self {
        Self { shortcuts, theme }
    }
}

impl Widget for ShortcutBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let theme = self.theme;

        let spans: Vec<Span> = self
            .shortcuts
            .iter()
            .flat_map(|(key, action)| {
                vec![
                    Span::styled(key.to_string(), theme.highlight_text()),
                    Span::styled(format!(" {}", action), theme.muted_text()),
                    Span::styled("  |  ", theme.muted_text()),
                ]
            })
            .collect();

        let line = Line::from(spans);

        let paragraph = Paragraph::new(line)
            .block(Block::default().style(theme.footer()))
            .alignment(ratatui::layout::Alignment::Left)
            .wrap(Wrap { trim: false });

        paragraph.render(area, buf);
    }
}
