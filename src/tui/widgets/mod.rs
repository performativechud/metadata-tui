//! TUI widgets

pub mod file_list;
pub mod gps_panel;
pub mod metadata_table;
pub mod shortcut_bar;
pub mod status_bar;

pub use file_list::FileList;
pub use gps_panel::GpsPanel;
pub use metadata_table::MetadataTable;
pub use shortcut_bar::ShortcutBar;
pub use status_bar::StatusBar;

use ratatui::text::Line;
use ratatui::widgets::Paragraph;

/// Build a [`Paragraph`] whose visible content starts at line `offset`.
///
/// ratatui 0.28 removed `Paragraph::scroll`; lines are sliced manually.
/// Shortcut: with `Wrap` enabled the offset is in logical lines, not rows.
pub fn scrolled_paragraph(content: &str, offset: u16) -> Paragraph<'static> {
    let lines: Vec<Line<'static>> = content
        .lines()
        .map(|line| Line::from(line.to_string()))
        .collect();
    let start = offset as usize;
    let visible = if lines.is_empty() || start >= lines.len() {
        Vec::new()
    } else {
        lines[start..].to_vec()
    };
    Paragraph::new(visible)
}
