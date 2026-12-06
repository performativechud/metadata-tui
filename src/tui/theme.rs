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
    /// Default dark theme (single soft blue accent)
    fn default() -> Self {
        Self {
            bg: Color::Rgb(0x0B, 0x0C, 0x0F),
            fg: Color::Rgb(0xD6, 0xD8, 0xDE),
            accent: Color::Rgb(0x7A, 0x9B, 0xFF),
            accent_dim: Color::Rgb(0x5B, 0x77, 0xCC),
            border: Color::Rgb(0x2A, 0x2D, 0x34),
            border_focus: Color::Rgb(0x7A, 0x9B, 0xFF),
            selected_bg: Color::Rgb(0x1A, 0x1D, 0x24),
            selected_fg: Color::Rgb(0xE8, 0xEA, 0xEF),
            success: Color::Rgb(0x8F, 0xBF, 0x7F),
            warning: Color::Rgb(0xD9, 0xA4, 0x5B),
            error: Color::Rgb(0xE0, 0x6C, 0x75),
            info: Color::Rgb(0x6F, 0xB7, 0xC9),
            muted: Color::Rgb(0x7A, 0x7E, 0x87),
            panel_bg: Color::Rgb(0x0B, 0x0C, 0x0F),
            panel_border: Color::Rgb(0x2A, 0x2D, 0x34),
            title: Color::Rgb(0x7A, 0x9B, 0xFF),
            subtitle: Color::Rgb(0x7A, 0x7E, 0x87),
            highlight: Color::Rgb(0x7A, 0x9B, 0xFF),
            dim: Color::Rgb(0x4A, 0x4E, 0x57),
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
        theme.selected_bg = Color::Cyan;
        theme.selected_fg = Color::Black;
        theme.title = Color::White;
        theme.subtitle = Color::Gray;
        theme.highlight = Color::Cyan;
        theme.muted = Color::Gray;
        theme.dim = Color::DarkGray;
        theme
    }

    /// Background canvas, painted once per frame
    pub fn canvas(&self) -> Style {
        Style::default().fg(self.fg).bg(self.bg)
    }

    /// Get style for normal text
    pub fn text(&self) -> Style {
        Style::default().fg(self.fg)
    }

    /// Get style for muted text
    pub fn muted_text(&self) -> Style {
        Style::default().fg(self.muted)
    }

    /// Get style for dim text
    pub fn dim_text(&self) -> Style {
        Style::default().fg(self.dim)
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
        Style::default().fg(self.highlight)
    }

    /// Get style for selected item (subtle, no full-width accent fill)
    pub fn selected(&self) -> Style {
        Style::default().fg(self.selected_fg).bg(self.selected_bg)
    }

    /// Section label, focused
    pub fn section_focused(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    /// Section label, idle
    pub fn section(&self) -> Style {
        Style::default().fg(self.muted)
    }

    /// Group heading inside a section
    pub fn group(&self) -> Style {
        Style::default()
            .fg(self.subtitle)
            .add_modifier(Modifier::BOLD)
    }

    /// Horizontal rule
    pub fn rule(&self) -> Style {
        Style::default().fg(self.dim)
    }

    /// Active tab
    pub fn tab_active(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    }

    /// Inactive tab
    pub fn tab_inactive(&self) -> Style {
        Style::default().fg(self.muted)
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
        Style::default().fg(self.muted).add_modifier(Modifier::BOLD)
    }

    /// Get style for table
    pub fn table_style(&self) -> Style {
        Style::default().fg(self.fg).bg(self.panel_bg)
    }

    /// Get style for table header
    pub fn header_style(&self) -> Style {
        Style::default()
            .fg(self.muted)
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
