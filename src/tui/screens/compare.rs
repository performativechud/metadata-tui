use crate::tui::App;
use anyhow::Result;
use crossterm::event::KeyEvent;
use ratatui::{
    layout::{Constraint, Rect},
    widgets::{Cell, Row, Table},
    Frame,
};

pub struct CompareScreen;

impl CompareScreen {
    pub fn render(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let header = Row::new(vec![
            Cell::new("File").style(theme.header_style()),
            Cell::new("Difference").style(theme.header_style()),
        ]);
        let rows: Vec<Row> = Vec::new();
        let table = Table::new(
            rows,
            [Constraint::Percentage(30), Constraint::Percentage(70)],
        )
        .style(theme.table_style())
        .header(header);
        frame.render_widget(table, area);
    }

    pub async fn handle_key(_key: KeyEvent, _app: &mut App) -> Result<()> {
        Ok(())
    }
}
