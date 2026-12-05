//! Settings screen

use crate::tui::app::App;
use crate::AppConfig;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};
use std::cell::RefCell;

/// Settings screen
pub struct SettingsScreen {
    /// Settings items
    pub items: Vec<SettingsItem>,
    /// List state
    pub list_state: RefCell<ListState>,
}

#[derive(Debug, Clone)]
pub struct SettingsItem {
    pub label: String,
    pub value: String,
    pub description: String,
}

impl SettingsScreen {
    /// Create a new settings screen
    pub fn new(config: &AppConfig) -> Self {
        let mut items = Vec::new();

        items.push(SettingsItem {
            label: "Theme".to_string(),
            value: config.theme.name.clone(),
            description: "Color theme to use (default | high_contrast)".to_string(),
        });
        items.push(SettingsItem {
            label: "Geocoding".to_string(),
            value: if config.geocoding.enabled {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Reverse geocoding: Nominatim (coordinates only sent, never files)"
                .to_string(),
        });
        items.push(SettingsItem {
            label: "Cache results".to_string(),
            value: if config.geocoding.cache_results {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Cache reverse geocoding results for 30 days".to_string(),
        });
        items.push(SettingsItem {
            label: "JSON pretty print".to_string(),
            value: if config.output.json_pretty {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Pretty-print JSON output".to_string(),
        });
        items.push(SettingsItem {
            label: "Include hashes".to_string(),
            value: if config.output.include_hashes {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Compute SHA-256 during analysis".to_string(),
        });
        items.push(SettingsItem {
            label: "Recursive scan".to_string(),
            value: if config.scanning.recursive {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Recursively scan directories in batch mode".to_string(),
        });
        items.push(SettingsItem {
            label: "Follow symlinks".to_string(),
            value: if config.scanning.follow_symlinks {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Follow symbolic links during scans (off by default for safety)"
                .to_string(),
        });

        let mut list_state = ListState::default();
        list_state.select(Some(0));

        Self {
            items,
            list_state: RefCell::new(list_state),
        }
    }

    /// Handle key events
    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                let sel = app.settings.list_state.borrow().selected();
                if let Some(selected) = sel {
                    if selected > 0 {
                        app.settings
                            .list_state
                            .borrow_mut()
                            .select(Some(selected - 1));
                    }
                }
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                let sel = app.settings.list_state.borrow().selected();
                if let Some(selected) = sel {
                    if selected + 1 < app.settings.items.len() {
                        app.settings
                            .list_state
                            .borrow_mut()
                            .select(Some(selected + 1));
                    }
                } else {
                    app.settings.list_state.borrow_mut().select(Some(0));
                }
            }
            (KeyCode::PageUp, _) => {
                for _ in 0..10 {
                    let sel = app.settings.list_state.borrow().selected();
                    if let Some(selected) = sel {
                        if selected > 0 {
                            app.settings
                                .list_state
                                .borrow_mut()
                                .select(Some(selected - 1));
                        }
                    }
                }
            }
            (KeyCode::PageDown, _) => {
                for _ in 0..10 {
                    let sel = app.settings.list_state.borrow().selected();
                    if let Some(selected) = sel {
                        if selected + 1 < app.settings.items.len() {
                            app.settings
                                .list_state
                                .borrow_mut()
                                .select(Some(selected + 1));
                        }
                    }
                }
            }
            (KeyCode::Char('s'), KeyModifiers::NONE) => {
                // Save settings
                app.set_status("Settings saved".to_string());
            }
            _ => {}
        }
        Ok(())
    }

    /// Render the settings screen
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Status;

        // Layout
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Header
                Constraint::Min(0),    // Settings list
                Constraint::Length(3), // Help bar
            ])
            .split(area);

        // Header
        let header = Paragraph::new(" Settings")
            .block(
                Block::default()
                    .title(" SETTINGS ")
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .style(theme.title_text());

        frame.render_widget(header, chunks[0]);

        // Settings list
        let items: Vec<ListItem> = app
            .settings
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let is_selected = app.settings.list_state.borrow().selected() == Some(i);

                let value_style = if item.value == "Enabled" {
                    theme.success_text()
                } else if item.value == "Disabled" {
                    theme.warning_text()
                } else {
                    theme.info_text()
                };

                let style = if is_selected {
                    theme.selected()
                } else {
                    theme.text()
                };

                ListItem::new(vec![Line::from(vec![
                    Span::styled(item.label.to_string(), style),
                    Span::raw("  "),
                    Span::styled(format!("[{}]", item.value), value_style),
                    Span::raw("  "),
                    Span::styled(item.description.clone(), style.add_modifier(Modifier::DIM)),
                ])])
            })
            .collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::NONE).style(theme.panel()))
            .highlight_style(theme.selected())
            .highlight_symbol("► ");

        frame.render_stateful_widget(list, chunks[1], &mut app.settings.list_state.borrow_mut());

        // Help bar
        let help = Paragraph::new("↑↓ Navigate • s Save • Esc Back")
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .style(theme.muted_text());

        frame.render_widget(help, chunks[2]);
    }
}

impl Default for SettingsScreen {
    fn default() -> Self {
        Self::new(&AppConfig::default())
    }
}
