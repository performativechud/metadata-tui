//! File list widget

use crate::tui::theme::Theme;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    widgets::{Block, Borders, List, ListItem, ListState, StatefulWidget, Widget},
};

/// File list widget
pub struct FileList<'a> {
    items: &'a [ListItem<'a>],
    state: &'a mut ListState,
    title: &'a str,
    focused: bool,
    theme: &'a Theme,
}

impl<'a> FileList<'a> {
    pub fn new(
        items: &'a [ListItem<'a>],
        state: &'a mut ListState,
        title: &'a str,
        focused: bool,
        theme: &'a Theme,
    ) -> Self {
        Self {
            items,
            state,
            title,
            focused,
            theme,
        }
    }
}

impl Widget for FileList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let theme = self.theme;

        let list = List::new(self.items.iter().cloned())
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
            .highlight_style(theme.selected())
            .highlight_symbol("► ");

        StatefulWidget::render(list, area, buf, self.state);
    }
}
