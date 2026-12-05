//! TUI theme definitions

use ratatui::style::{Color, Modifier, Style};

/// Color palette for the application
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub accent: Color,
    pub accent_dim: Color,
    pub border: Color,
    pub border_focus: Color,
    pub selected_bg: Color,
    pub selected_fg: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub info: Color,
    pub muted: Color,
    pub panel_bg: Color,
    pub panel_border: Color,
    pub title: Color,
    pub subtitle: Color,
    pub highlight: Color,
    pub dim: Color,
}

impl Default for Theme {
    /// Default dark theme (royal blue accent)
    fn default() -> Self {
        Self {
            bg: Color::Rgb(0x08, 0x09, 0x0B),     // #08090B
            fg: Color::Rgb(0xE4, 0xE4, 0xE7),     // Zinc-100
            accent: Color::Rgb(0x41, 0x69, 0xE1), // Royal Blue #4169E1
            accent_dim: Color::Rgb(0x3A, 0x5A, 0xC0),
            border: Color::Rgb(0x3F, 0x3F, 0x46), // Zinc-700
            border_focus: Color::Rgb(0x41, 0x69, 0xE1),
            selected_bg: Color::Rgb(0x41, 0x69, 0xE1),
            selected_fg: Color::Rgb(0xFA, 0xFA, 0xFA),
            success: Color::Rgb(0x22, 0xC5, 0x5E),  // Green-500
            warning: Color::Rgb(0xF5, 0x9E, 0x0B),  // Amber-500
            error: Color::Rgb(0xEF, 0x44, 0x44),    // Red-500
            info: Color::Rgb(0x06, 0xB6, 0xD4),     // Cyan-500
            muted: Color::Rgb(0x71, 0x71, 0x7A),    // Zinc-500
            panel_bg: Color::Rgb(0x0F, 0x10, 0x14), // Slightly lighter than bg
            panel_border: Color::Rgb(0x27, 0x27, 0x2A), // Zinc-800
            title: Color::Rgb(0x41, 0x69, 0xE1),
            subtitle: Color::Rgb(0xA1, 0xA1, 0xAA), // Zinc-400
            highlight: Color::Rgb(0xF5, 0x9E, 0x0B),
            dim: Color::Rgb(0x52, 0x52, 0x5B), // Zinc-600
        }
    }
}

impl Theme {
    /// High contrast theme
    #[allow(clippy::field_reassign_with_default)]
    pub fn high_contrast() -> Self {
        let mut theme = Self::default();
        theme.bg = Color::Black;
        theme.fg = Color::White;
        theme.accent = Color::Cyan;
        theme.border = Color::White;
        theme.panel_bg = Color::Black;
        theme.panel_border = Color::White;
        theme.muted = Color::Gray;
        theme.dim = Color::DarkGray;
        theme
    }

    /// Get style for normal text
    pub fn text(&self) -> Style {
        Style::default().fg(self.fg)
    }

    /// Get style for muted text
    pub fn muted_text(&self) -> Style {
        Style::default().fg(self.muted)
    }

    /// Get style for accent text
    pub fn accent_text(&self) -> Style {
        Style::default().fg(self.accent)
    }

    /// Get style for title text
    pub fn title_text(&self) -> Style {
        Style::default().fg(self.title).add_modifier(Modifier::BOLD)
    }

    /// Get style for subtitle text
    pub fn subtitle_text(&self) -> Style {
        Style::default().fg(self.subtitle)
    }

    /// Get style for success text
    pub fn success_text(&self) -> Style {
        Style::default().fg(self.success)
    }

    /// Get style for warning text
    pub fn warning_text(&self) -> Style {
        Style::default().fg(self.warning)
    }

    /// Get style for error text
    pub fn error_text(&self) -> Style {
        Style::default().fg(self.error)
    }

    /// Get style for info text
    pub fn info_text(&self) -> Style {
        Style::default().fg(self.info)
    }

    /// Get style for highlighted text
    pub fn highlight_text(&self) -> Style {
        Style::default()
            .fg(self.highlight)
            .add_modifier(Modifier::BOLD)
    }

    /// Get style for selected item
    pub fn selected(&self) -> Style {
        Style::default()
            .fg(self.selected_fg)
            .bg(self.selected_bg)
            .add_modifier(Modifier::BOLD)
    }

    /// Get style for normal panel
    pub fn panel(&self) -> Style {
        Style::default().bg(self.panel_bg)
    }

    /// Get style for focused panel border
    pub fn border_focused(&self) -> Style {
        Style::default().fg(self.border_focus)
    }

    /// Get style for normal panel border
    pub fn border_normal(&self) -> Style {
        Style::default().fg(self.panel_border)
    }

    /// Get style for header
    pub fn header(&self) -> Style {
        Style::default()
            .fg(self.fg)
            .bg(self.panel_bg)
            .add_modifier(Modifier::BOLD)
    }

    /// Get style for footer
    pub fn footer(&self) -> Style {
        Style::default().fg(self.muted).bg(self.bg)
    }

    /// Get style for table header
    pub fn table_header(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    }

    /// Get style for table
    pub fn table_style(&self) -> Style {
        Style::default().fg(self.fg).bg(self.panel_bg)
    }

    /// Get style for table header
    pub fn header_style(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .bg(self.panel_bg)
            .add_modifier(Modifier::BOLD)
    }

    /// Get style for list
    pub fn list_style(&self) -> Style {
        Style::default().fg(self.fg).bg(self.panel_bg)
    }

    /// Get style for table row (even)
    pub fn table_row_even(&self) -> Style {
        Style::default().bg(self.panel_bg)
    }

    /// Get style for table row (odd)
    pub fn table_row_odd(&self) -> Style {
        Style::default().bg(self.bg)
    }
}
