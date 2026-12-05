//! GPS/Location detail screen

use crate::gps::GpsData;
use crate::tui::app::App;
use crate::tui::widgets::scrolled_paragraph;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

/// GPS screen
pub struct GpsScreen {
    /// Scroll position
    pub scroll: u16,
    /// Show DMS format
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
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Gps;

        let gps = match &app.current_result {
            Some(r) => r.gps.as_ref(),
            None => {
                let paragraph = Paragraph::new("No file selected")
                    .block(
                        Block::default()
                            .title(" GPS / LOCATION ")
                            .borders(Borders::ALL)
                            .border_style(if is_focused {
                                theme.border_focused()
                            } else {
                                theme.border_normal()
                            })
                            .style(theme.panel()),
                    )
                    .style(theme.muted_text())
                    .wrap(Wrap { trim: true });
                frame.render_widget(paragraph, area);
                return;
            }
        };

        let content = if let Some(gps) = gps {
            app.gps.format_gps_detail(gps)
        } else {
            "No GPS data available in this file".to_string()
        };

        let paragraph = scrolled_paragraph(&content, app.gps.scroll)
            .block(
                Block::default()
                    .title(" GPS / LOCATION ")
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .wrap(Wrap { trim: true })
            .style(theme.text());

        frame.render_widget(paragraph, area);
    }

    fn format_gps_detail(&self, gps: &GpsData) -> String {
        let mut out = String::new();

        if !gps.has_coordinates() {
            out.push_str("No GPS coordinates found in this file.\n\n");
            out.push_str("This file may not have GPS data embedded,\nor the GPS data may have been stripped.\n");
            return out;
        }

        out.push_str("═══ COORDINATES ═══\n\n");

        if self.show_dms {
            out.push_str(&format!("DMS Format:  {}\n", gps.format_dms()));
            out.push_str(&format!("Decimal:     {}\n\n", gps.format_decimal()));
        } else {
            out.push_str(&format!("Decimal:     {}\n", gps.format_decimal()));
            out.push_str(&format!("DMS Format:  {}\n\n", gps.format_dms()));
        }

        if let Some(lat_dms) = &gps.latitude_dms {
            out.push_str(&format!(
                "Latitude:  {}°{}'{:.4}\"{} ({:+.6}°)\n",
                lat_dms.degrees,
                lat_dms.minutes,
                lat_dms.seconds,
                lat_dms.hemisphere,
                gps.latitude.unwrap_or(0.0)
            ));
        }
        if let Some(lon_dms) = &gps.longitude_dms {
            out.push_str(&format!(
                "Longitude: {}°{}'{:.4}\"{} ({:+.6}°)\n\n",
                lon_dms.degrees,
                lon_dms.minutes,
                lon_dms.seconds,
                lon_dms.hemisphere,
                gps.longitude.unwrap_or(0.0)
            ));
        }

        if let Some(alt) = gps.altitude {
            out.push_str("═══ ALTITUDE ═══\n");
            out.push_str(&format!(
                "Altitude: {:.1} meters ({:.1} feet)\n",
                alt,
                alt * 3.28084
            ));
            if let Some(ref_val) = gps.alt_ref {
                out.push_str(&format!(
                    "Reference: {}\n",
                    if ref_val == 0 {
                        "Above sea level"
                    } else {
                        "Below sea level"
                    }
                ));
            }
            out.push('\n');
        }

        if let Some(ts) = gps.timestamp {
            out.push_str("═══ TIMESTAMP ═══\n");
            out.push_str(&format!(
                "GPS Time: {}\n",
                ts.format("%Y-%m-%d %H:%M:%S UTC")
            ));
            if let Some(ref date) = gps.date_stamp {
                out.push_str(&format!("Date Stamp: {}\n", date));
            }
            out.push('\n');
        }

        if let Some(speed) = gps.speed {
            out.push_str("═══ MOVEMENT ═══\n");
            out.push_str(&format!("Speed: {:.1} km/h\n", speed));
        }
        if let Some(track) = gps.track {
            out.push_str(&format!("Track: {:.1}°\n", track));
        }
        if let Some(img_dir) = gps.img_direction {
            out.push_str(&format!("Image Direction: {:.1}°\n", img_dir));
        }
        if let Some(ref sats) = gps.satellites {
            out.push_str(&format!("Satellites: {}\n", sats));
        }
        if let Some(hpe) = gps.h_positioning_error {
            out.push_str(&format!("Accuracy: ±{:.1} m\n", hpe));
        }
        out.push('\n');

        if let Some(ref addr) = gps.address {
            out.push_str("═══ LOCATION (Reverse Geocoded) ═══\n");
            out.push_str(addr);
            out.push('\n');
        }

        if let Some(ref method) = gps.processing_method {
            out.push_str("═══ PROCESSING ═══\n");
            out.push_str(&format!("Method: {}\n", method));
        }
        if let Some(ref datum) = gps.map_datum {
            out.push_str(&format!("Map Datum: {}\n", datum));
        }

        // Shortcuts hint
        out.push_str("\n═══ SHORTCUTS ═══\n");
        out.push_str("d  Toggle DMS/Decimal\n");
        out.push_str("c  Copy coordinates\n");
        out.push_str("o  Open in OpenStreetMap\n");
        out.push_str("g  Open in Google Maps\n");

        out
    }
}

impl Default for GpsScreen {
    fn default() -> Self {
        Self::new()
    }
}
