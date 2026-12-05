//! GPS panel widget

use crate::gps::GpsData;
use crate::tui::theme::Theme;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    widgets::{Block, Borders, Paragraph, Widget, Wrap},
};

/// GPS panel widget
pub struct GpsPanel<'a> {
    gps: Option<&'a GpsData>,
    title: &'a str,
    focused: bool,
    theme: &'a Theme,
}

impl<'a> GpsPanel<'a> {
    pub fn new(gps: Option<&'a GpsData>, title: &'a str, focused: bool, theme: &'a Theme) -> Self {
        Self {
            gps,
            title,
            focused,
            theme,
        }
    }
}

impl Widget for GpsPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let theme = self.theme;

        let content = match &self.gps {
            Some(gps) if gps.has_coordinates() => gps.format_summary(),
            Some(_) => "No GPS coordinates in file".to_string(),
            None => "No GPS data available".to_string(),
        };

        let paragraph = Paragraph::new(content)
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
            .wrap(Wrap { trim: true })
            .style(theme.text());

        paragraph.render(area, buf);
    }
}
