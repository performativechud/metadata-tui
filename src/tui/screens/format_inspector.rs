use crate::tui::App;
use anyhow::Result;
use crossterm::event::KeyEvent;
use ratatui::{
    layout::Rect,
    widgets::{List, ListItem},
    Frame,
};

pub struct FormatInspectorScreen {
    pub metadata: Vec<(String, String)>,
}

impl FormatInspectorScreen {
    pub fn new(metadata: Vec<(String, String)>) -> Self {
        Self { metadata }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let _theme = &app.theme;
        let items: Vec<ListItem> = self
            .metadata
            .iter()
            .map(|(key, value)| {
                let text = format!("{}: {}", key, value);
                ListItem::new(text)
            })
            .collect();
        let list = List::new(items);
        frame.render_widget(list, area);
    }

    pub async fn handle_key(_key: KeyEvent, _app: &mut App) -> Result<()> {
        Ok(())
    }
}
