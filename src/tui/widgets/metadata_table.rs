//! Metadata table widget

use crate::tui::theme::Theme;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Rect},
    widgets::{Block, Borders, Cell, Row, Table, Widget},
};

/// Metadata table widget
pub struct MetadataTable<'a> {
    rows: &'a [(&'a str, &'a str)],
    title: &'a str,
    focused: bool,
    theme: &'a Theme,
}

impl<'a> MetadataTable<'a> {
    pub fn new(
        rows: &'a [(&'a str, &'a str)],
        title: &'a str,
        focused: bool,
        theme: &'a Theme,
    ) -> Self {
        Self {
            rows,
            title,
            focused,
            theme,
        }
    }
}

impl Widget for MetadataTable<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let theme = self.theme;

        let table_rows: Vec<Row> = self
            .rows
            .iter()
            .map(|(key, value)| {
                Row::new(vec![
                    Cell::new(key.to_string()).style(theme.accent_text()),
                    Cell::new(value.to_string()).style(theme.text()),
                ])
            })
            .collect();

        let table = Table::new(
            table_rows,
            [Constraint::Percentage(40), Constraint::Percentage(60)],
        )
        .block(
            Block::default()
                .title(self.title)
                .borders(Borders::ALL)
                .border_style(if self.focused {
                    theme.border_focused()
                } else {
                    theme.border_normal()
                })
                .style(theme.panel()),
        )
        .style(theme.text());

        table.render(area, buf);
    }
}
