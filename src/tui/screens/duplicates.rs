use crate::tui::App;
use anyhow::Result;
use crossterm::event::KeyEvent;
use ratatui::{
    layout::Rect,
    widgets::{List, ListItem},
    Frame,
};
use std::path::PathBuf;

pub struct DuplicatesScreen {
    pub duplicates: Vec<(PathBuf, String)>,
}

impl DuplicatesScreen {
    pub fn new(duplicates: Vec<(PathBuf, String)>) -> Self {
        Self { duplicates }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let _theme = &app.theme;
        let items: Vec<ListItem> = self
            .duplicates
            .iter()
            .map(|(path, hash)| {
                let text = format!("{} ({})", path.display(), hash);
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
