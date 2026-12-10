//! TUI widgets

pub mod status_bar;

pub use status_bar::StatusBar;

use crate::tui::theme::Theme;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

/// Borderless section header with a focus marker.
pub fn section_block(title: impl Into<String>, focused: bool, theme: &Theme) -> Block<'static> {
    let (prefix, prefix_style, title_style) = if focused {
        ("▍ ", theme.accent_text(), theme.section_focused())
    } else {
        ("  ", theme.muted_text(), theme.section())
    };

    Block::default()
        .title(Line::from(vec![
            Span::styled(prefix, prefix_style),
            Span::styled(title.into(), title_style),
        ]))
        .style(theme.panel())
}

/// Aligned label/value line.
pub fn kv_line(label: &str, value: impl Into<String>, theme: &Theme) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {:<14}", label), theme.muted_text()),
        Span::styled(value.into(), theme.text()),
    ])
}

/// Build a borderless empty-state paragraph: a muted message plus a dim
/// hint, both indented to match `kv_line`.
pub fn empty_state(theme: &Theme, message: &str, hint: &str) -> Paragraph<'static> {
    let mut line = Line::from(Span::styled(format!("  {}", message), theme.muted_text()));
    if line.width() == 0 {
        line = Line::from(Span::styled("  —", theme.muted_text()));
    }
    let mut lines = vec![line];
    if !hint.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {}", hint),
            theme.dim_text(),
        )));
    }
    Paragraph::new(lines)
}

/// Group heading inside a section, aligned to the section gutter.
pub fn group_heading(text: &str, theme: &Theme) -> Line<'static> {
    Line::from(Span::styled(text.to_string(), theme.group()))
}

/// Convert a `Key: value` summary into aligned label/value lines.
pub fn summary_lines(content: &str, theme: &Theme) -> Vec<Line<'static>> {
    content
        .lines()
        .map(|line| match line.split_once(": ") {
            Some((key, value)) => kv_line(key.trim(), value.to_string(), theme),
            None if line.is_empty() => Line::default(),
            None => Line::from(Span::styled(format!("  {}", line), theme.muted_text())),
        })
        .collect()
}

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
