//! Settings screen

use crate::tui::app::App;
use crate::tui::widgets::section_block;
use crate::AppConfig;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph},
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
    pub id: SettingId,
    pub label: String,
    pub value: String,
    pub description: String,
}

/// Identifies which config field a settings row edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingId {
    Theme,
    Geocoding,
    CacheResults,
    JsonPretty,
    IncludeHashes,
    Recursive,
    FollowSymlinks,
}

impl SettingsScreen {
    /// Create a new settings screen
    pub fn new(config: &AppConfig) -> Self {
        let mut items = Vec::new();

        items.push(SettingsItem {
            id: SettingId::Theme,
            label: "Theme".to_string(),
            value: config.theme.name.clone(),
            description: "Color theme to use (default | high_contrast)".to_string(),
        });
        items.push(SettingsItem {
            id: SettingId::Geocoding,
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
            id: SettingId::CacheResults,
            label: "Cache results".to_string(),
            value: if config.geocoding.cache_results {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Cache reverse geocoding results for 30 days".to_string(),
        });
        items.push(SettingsItem {
            id: SettingId::JsonPretty,
            label: "JSON pretty print".to_string(),
            value: if config.output.json_pretty {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Pretty-print JSON output".to_string(),
        });
        items.push(SettingsItem {
            id: SettingId::IncludeHashes,
            label: "Include hashes".to_string(),
            value: if config.output.include_hashes {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Compute SHA-256 during analysis".to_string(),
        });
        items.push(SettingsItem {
            id: SettingId::Recursive,
            label: "Recursive scan".to_string(),
            value: if config.scanning.recursive {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            },
            description: "Recursively scan directories in batch mode".to_string(),
        });
        items.push(SettingsItem {
            id: SettingId::FollowSymlinks,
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

    /// Update visible values from the config.
    pub fn sync_from_config(&mut self, config: &AppConfig) {
        for item in &mut self.items {
            item.value = match item.id {
                SettingId::Theme => config.theme.name.clone(),
                SettingId::Geocoding => toggle_label(config.geocoding.enabled),
                SettingId::CacheResults => toggle_label(config.geocoding.cache_results),
                SettingId::JsonPretty => toggle_label(config.output.json_pretty),
                SettingId::IncludeHashes => toggle_label(config.output.include_hashes),
                SettingId::Recursive => toggle_label(config.scanning.recursive),
                SettingId::FollowSymlinks => toggle_label(config.scanning.follow_symlinks),
            };
        }
    }

    /// Flip the selected setting. Returns a status message.
    pub fn toggle_selected(&mut self, config: &mut AppConfig) -> Option<String> {
        let index = self.list_state.borrow().selected()?;
        let item = self.items.get(index)?;
        let message = match item.id {
            SettingId::Theme => {
                config.theme.name = if config.theme.name == "high_contrast" {
                    "default".to_string()
                } else {
                    "high_contrast".to_string()
                };
                format!("Theme: {}", config.theme.name)
            }
            SettingId::Geocoding => {
                config.geocoding.enabled = !config.geocoding.enabled;
                format!("Geocoding: {}", toggle_label(config.geocoding.enabled))
            }
            SettingId::CacheResults => {
                config.geocoding.cache_results = !config.geocoding.cache_results;
                format!(
                    "Cache results: {}",
                    toggle_label(config.geocoding.cache_results)
                )
            }
            SettingId::JsonPretty => {
                config.output.json_pretty = !config.output.json_pretty;
                format!(
                    "JSON pretty print: {}",
                    toggle_label(config.output.json_pretty)
                )
            }
            SettingId::IncludeHashes => {
                config.output.include_hashes = !config.output.include_hashes;
                format!(
                    "Include hashes: {}",
                    toggle_label(config.output.include_hashes)
                )
            }
            SettingId::Recursive => {
                config.scanning.recursive = !config.scanning.recursive;
                format!(
                    "Recursive scan: {}",
                    toggle_label(config.scanning.recursive)
                )
            }
            SettingId::FollowSymlinks => {
                config.scanning.follow_symlinks = !config.scanning.follow_symlinks;
                format!(
                    "Follow symlinks: {}",
                    toggle_label(config.scanning.follow_symlinks)
                )
            }
        };
        self.sync_from_config(config);
        Some(message)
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
            (KeyCode::Enter, KeyModifiers::NONE) | (KeyCode::Char(' '), KeyModifiers::NONE) => {
                let message = app.settings.toggle_selected(&mut app.config);
                if let Some(message) = message {
                    app.theme = if app.config.theme.name == "high_contrast" {
                        crate::tui::theme::Theme::high_contrast()
                    } else {
                        crate::tui::theme::Theme::default()
                    };
                    let save_result = match app.config_path.as_deref() {
                        Some(path) => crate::config::save_config_to(path, &app.config).await,
                        None => crate::config::save_config(&app.config).await,
                    };
                    match save_result {
                        Ok(()) => app.set_status(format!("{} (saved)", message)),
                        Err(e) => {
                            app.set_status(message);
                            app.error = Some(format!("Could not save config: {}", e));
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Render the settings screen
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(0),    // Settings list
                Constraint::Length(1), // Description of selected item
            ])
            .split(area);

        let items: Vec<ListItem> = app
            .settings
            .items
            .iter()
            .map(|item| {
                let value_style = if item.value == "Disabled" {
                    theme.dim_text()
                } else {
                    theme.text()
                };

                ListItem::new(Line::from(vec![
                    Span::styled(format!("  {:<20}", item.label), theme.text()),
                    Span::styled(item.value.clone(), value_style),
                ]))
            })
            .collect();

        let list = List::new(items)
            .block(section_block("Settings", false, theme))
            .style(theme.text())
            .highlight_style(theme.selected())
            .highlight_symbol("▸ ");

        frame.render_stateful_widget(list, chunks[0], &mut app.settings.list_state.borrow_mut());

        let description = app
            .settings
            .list_state
            .borrow()
            .selected()
            .and_then(|i| app.settings.items.get(i))
            .map(|item| item.description.clone())
            .unwrap_or_else(|| "↑↓ to select a setting".to_string());

        let help = Paragraph::new(Line::from(Span::styled(
            format!("  {}", description),
            theme.muted_text(),
        )))
        .style(theme.canvas());

        frame.render_widget(help, chunks[1]);
    }
}

impl Default for SettingsScreen {
    fn default() -> Self {
        Self::new(&AppConfig::default())
    }
}

fn toggle_label(enabled: bool) -> String {
    if enabled {
        "Enabled".to_string()
    } else {
        "Disabled".to_string()
    }
}
