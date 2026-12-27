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

/// Copy text to the terminal clipboard using OSC 52 (works over SSH/tmux).
pub fn copy_to_clipboard(text: &str) -> bool {
    use std::io::Write;
    let payload = base64_encode(text.as_bytes());
    let mut out = std::io::stdout();
    write!(out, "\x1b]52;c;{payload}\x07")
        .and_then(|_| out.flush())
        .is_ok()
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        out.push(TABLE[(b[0] >> 2) as usize] as char);
        out.push(TABLE[(((b[0] & 0x03) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b[1] & 0x0f) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b[2] & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64_encode;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }
}
