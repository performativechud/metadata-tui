//! GPS/Location detail screen

use crate::gps::GpsData;
use crate::tui::app::App;
use crate::tui::theme::Theme;
use crate::tui::widgets::{kv_line, section_block};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};

/// GPS screen
pub struct GpsScreen {
    /// Scroll position
    pub scroll: u16,
    /// Show DMS format first
    pub show_dms: bool,
}

impl GpsScreen {
    /// Create a new GPS screen
    pub fn new() -> Self {
        Self {
            scroll: 0,
            show_dms: false,
        }
    }

    /// Handle key events
    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                app.gps.scroll = app.gps.scroll.saturating_sub(1);
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.gps.scroll = app.gps.scroll.saturating_add(1);
            }
            (KeyCode::PageUp, _) => {
                app.gps.scroll = app.gps.scroll.saturating_sub(10);
            }
            (KeyCode::PageDown, _) => {
                app.gps.scroll = app.gps.scroll.saturating_add(10);
            }
            (KeyCode::Home, _) => {
                app.gps.scroll = 0;
            }
            (KeyCode::End, _) => {
                app.gps.scroll = u16::MAX;
            }
            (KeyCode::Char('d'), KeyModifiers::NONE) => {
                app.gps.show_dms = !app.gps.show_dms;
            }
            (KeyCode::Char('c'), KeyModifiers::NONE) => {
                if let Some(ref result) = app.current_result {
                    if let Some(ref gps) = result.gps {
                        if gps.has_coordinates() {
                            let coords = if app.gps.show_dms {
                                gps.format_dms()
                            } else {
                                gps.format_decimal()
                            };
                            app.set_status(format!("Copied coordinates: {}", coords));
                        }
                    }
                }
            }
            (KeyCode::Char('o'), KeyModifiers::NONE) => {
                if let Some(ref result) = app.current_result {
                    if let Some(ref gps) = result.gps {
                        if let (Some(lat), Some(lon)) = (gps.latitude, gps.longitude) {
                            let url = format!(
                                "https://www.openstreetmap.org/?mlat={}&mlon={}#map=15/{}/{}",
                                lat, lon, lat, lon
                            );
                            let _ = tokio::process::Command::new("xdg-open").arg(&url).spawn();
                            app.set_status("Opened in browser".to_string());
                        }
                    }
                }
            }
            (KeyCode::Char('g'), KeyModifiers::NONE) => {
                if let Some(ref result) = app.current_result {
                    if let Some(ref gps) = result.gps {
                        if let (Some(lat), Some(lon)) = (gps.latitude, gps.longitude) {
                            let url = format!("https://maps.google.com/?q={},{}", lat, lon);
                            let _ = tokio::process::Command::new("xdg-open").arg(&url).spawn();
                            app.set_status("Opened in Google Maps".to_string());
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Render the GPS screen
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;

        let gps = match &app.current_result {
            Some(r) => r.gps.as_ref(),
            None => {
                let paragraph = Paragraph::new(vec![
                    Line::default(),
                    Line::from(Span::styled("  No file selected", theme.muted_text())),
                ])
                .block(section_block("Location", false, theme));
                frame.render_widget(paragraph, area);
                return;
            }
        };

        let lines = match gps {
            Some(gps) => app.gps.detail_lines(gps, theme),
            None => vec![Line::from(Span::styled(
                "  No GPS data available in this file",
                theme.muted_text(),
            ))],
        };

        // Only the empty states get a section title; detail content supplies
        // its own group headings.
        let show_title = !gps.is_some_and(|g| g.has_coordinates());

        let offset = app.gps.scroll as usize;
        let visible: Vec<Line> = lines.into_iter().skip(offset).collect();
        let mut paragraph = Paragraph::new(visible)
            .wrap(Wrap { trim: false })
            .style(theme.text());
        if show_title {
            paragraph = paragraph.block(section_block("Location", false, theme));
        }

        frame.render_widget(paragraph, area);
    }

    fn detail_lines(&self, gps: &GpsData, theme: &Theme) -> Vec<Line<'static>> {
        let mut lines = Vec::new();

        if !gps.has_coordinates() {
            lines.push(Line::from(Span::styled(
                "No GPS coordinates found in this file.",
                theme.text(),
            )));
            lines.push(Line::from(Span::styled(
                "The file may not have embedded location data.",
                theme.muted_text(),
            )));
            return lines;
        }

        lines.push(heading("Coordinates", theme));
        if self.show_dms {
            lines.push(kv_line("dms", gps.format_dms(), theme));
            lines.push(kv_line("decimal", gps.format_decimal(), theme));
        } else {
            lines.push(kv_line("decimal", gps.format_decimal(), theme));
            lines.push(kv_line("dms", gps.format_dms(), theme));
        }

        if let Some(alt) = gps.altitude {
            lines.push(Line::default());
            lines.push(heading("Altitude", theme));
            lines.push(kv_line(
                "altitude",
                format!("{:.1} m ({:.1} ft)", alt, alt * 3.28084),
                theme,
            ));
            if let Some(ref_val) = gps.alt_ref {
                lines.push(kv_line(
                    "reference",
                    if ref_val == 0 {
                        "above sea level"
                    } else {
                        "below sea level"
                    },
                    theme,
                ));
            }
        }

        if gps.timestamp.is_some() || gps.date_stamp.is_some() {
            lines.push(Line::default());
            lines.push(heading("Timestamp", theme));
            if let Some(ts) = gps.timestamp {
                lines.push(kv_line(
                    "gps time",
                    ts.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                    theme,
                ));
            }
            if let Some(ref date) = gps.date_stamp {
                lines.push(kv_line("date stamp", date.clone(), theme));
            }
        }

        let mut movement = Vec::new();
        if let Some(speed) = gps.speed {
            movement.push(kv_line("speed", format!("{:.1} km/h", speed), theme));
        }
        if let Some(track) = gps.track {
            movement.push(kv_line("track", format!("{:.1}°", track), theme));
        }
        if let Some(img_dir) = gps.img_direction {
            movement.push(kv_line("direction", format!("{:.1}°", img_dir), theme));
        }
        if let Some(ref sats) = gps.satellites {
            movement.push(kv_line("satellites", sats.clone(), theme));
        }
        if let Some(hpe) = gps.h_positioning_error {
            movement.push(kv_line("accuracy", format!("±{:.1} m", hpe), theme));
        }
        if !movement.is_empty() {
            lines.push(Line::default());
            lines.push(heading("Movement", theme));
            lines.extend(movement);
        }

        if let Some(ref addr) = gps.address {
            lines.push(Line::default());
            lines.push(heading("Address", theme));
            lines.push(kv_line("address", addr.clone(), theme));
        }

        if gps.processing_method.is_some() || gps.map_datum.is_some() {
            lines.push(Line::default());
            lines.push(heading("Processing", theme));
            if let Some(ref method) = gps.processing_method {
                lines.push(kv_line("method", method.clone(), theme));
            }
            if let Some(ref datum) = gps.map_datum {
                lines.push(kv_line("datum", datum.clone(), theme));
            }
        }

        lines
    }
}

fn heading(text: &str, theme: &Theme) -> Line<'static> {
    Line::from(Span::styled(text.to_string(), theme.group()))
}

impl Default for GpsScreen {
    fn default() -> Self {
        Self::new()
    }
}
