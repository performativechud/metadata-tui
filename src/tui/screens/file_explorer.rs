//! File explorer screen

use crate::tui::app::{App, FocusedPanel};
use crate::tui::theme::Theme;
use crate::tui::widgets::{empty_state, section_block};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph},
    Frame,
};
use std::cell::RefCell;
use std::path::PathBuf;
use tokio::fs;

/// File explorer screen
pub struct FileExplorerScreen {
    /// Current directory
    pub current_dir: PathBuf,
    /// Directory entries
    pub entries: Vec<DirEntry>,
    /// List state
    pub list_state: RefCell<ListState>,
    /// Filter text
    pub filter: String,
    /// Filter input is receiving keystrokes
    pub filter_active: bool,
    /// Show hidden files
    pub show_hidden: bool,
    /// Selected entries (for multi-select)
    pub selected: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DirEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<chrono::DateTime<chrono::Utc>>,
    pub is_image: bool,
}

impl FileExplorerScreen {
    /// Create a new file explorer screen
    pub fn new() -> Self {
        let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let mut list_state = ListState::default();
        list_state.select(Some(0));

        Self {
            current_dir,
            entries: Vec::new(),
            list_state: RefCell::new(list_state),
            filter: String::new(),
            filter_active: false,
            show_hidden: false,
            selected: Vec::new(),
        }
    }

    /// Initialize with a directory
    pub async fn init(&mut self, dir: Option<PathBuf>) -> Result<()> {
        if let Some(dir) = dir {
            self.current_dir = dir;
        }
        self.refresh().await
    }

    /// Refresh directory listing
    pub async fn refresh(&mut self) -> Result<()> {
        self.entries = self.read_directory(&self.current_dir).await?;
        self.entries.sort_by(|a, b| {
            // Directories first, then files
            match (a.is_dir, b.is_dir) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            }
        });

        // Apply filter
        if !self.filter.is_empty() {
            self.entries
                .retain(|e| e.name.to_lowercase().contains(&self.filter.to_lowercase()));
        }

        // Reset selection
        self.list_state
            .borrow_mut()
            .select(if self.entries.is_empty() {
                None
            } else {
                Some(0)
            });
        Ok(())
    }

    async fn read_directory(&self, path: &PathBuf) -> Result<Vec<DirEntry>> {
        let mut entries = Vec::new();
        let mut dir = fs::read_dir(path).await?;

        // Add parent directory entry if not at root
        if path.parent().is_some() {
            entries.push(DirEntry {
                path: path.join(".."),
                name: "..".to_string(),
                is_dir: true,
                size: 0,
                modified: None,
                is_image: false,
            });
        }

        while let Some(entry) = dir.next_entry().await? {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();

            // Skip hidden files unless show_hidden is true
            if !self.show_hidden && name.starts_with('.') && name != ".." {
                continue;
            }

            let metadata = entry.metadata().await?;
            let is_dir = metadata.is_dir();
            let size = metadata.len();
            let modified = metadata
                .modified()
                .ok()
                .map(chrono::DateTime::<chrono::Utc>::from);

            let is_image = if is_dir {
                false
            } else {
                matches!(
                    path.extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase()
                        .as_str(),
                    "jpg" | "jpeg" | "png" | "tiff" | "tif" | "webp" | "bmp" | "gif"
                )
            };

            entries.push(DirEntry {
                path,
                name,
                is_dir,
                size,
                modified,
                is_image,
            });
        }

        Ok(entries)
    }

    /// Handle key events
    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        // While filtering, every key belongs to the filter box.
        if app.file_explorer.filter_active {
            if matches!(key.code, KeyCode::Esc) {
                app.file_explorer.filter.clear();
                app.file_explorer.filter_active = false;
                app.file_explorer.refresh().await?;
                return Ok(());
            }
            if matches!(key.code, KeyCode::Enter) {
                app.file_explorer.filter_active = false;
                return Ok(());
            }
            if matches!(key.code, KeyCode::Backspace) {
                if app.file_explorer.filter.pop().is_some() {
                    app.file_explorer.refresh().await?;
                }
                return Ok(());
            }
            match (key.code, key.modifiers) {
                (KeyCode::Up, KeyModifiers::NONE) => app.file_explorer.move_up(),
                (KeyCode::Down, KeyModifiers::NONE) => app.file_explorer.move_down(),
                (KeyCode::Char(c), KeyModifiers::NONE) if c.is_ascii_graphic() || c == ' ' => {
                    app.file_explorer.filter.push(c);
                    app.file_explorer.refresh().await?;
                }
                _ => {}
            }
            return Ok(());
        }

        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                app.file_explorer.move_up();
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.file_explorer.move_down();
            }
            (KeyCode::PageUp, _) => app.file_explorer.move_by(-10),
            (KeyCode::PageDown, _) => app.file_explorer.move_by(10),
            (KeyCode::Home, _) => app.file_explorer.move_to(0),
            (KeyCode::End, _) => {
                let last = app.file_explorer.entries.len().saturating_sub(1);
                app.file_explorer.move_to(last);
            }
            (KeyCode::Left, KeyModifiers::NONE) => {
                app.file_explorer.go_up().await?;
            }
            (KeyCode::Right, KeyModifiers::NONE) => {
                app.file_explorer.enter_dir().await?;
            }
            (KeyCode::Enter, KeyModifiers::NONE) => {
                let target = app
                    .file_explorer
                    .list_state
                    .borrow()
                    .selected()
                    .and_then(|i| app.file_explorer.entries.get(i))
                    .map(|entry| (entry.is_dir, entry.path.clone()));

                if let Some((is_dir, path)) = target {
                    if is_dir {
                        app.file_explorer.enter_dir().await?;
                    } else {
                        app.request_analysis(path).await;
                    }
                }
            }
            (KeyCode::Char(' '), KeyModifiers::NONE) => {
                app.file_explorer.toggle_select();
            }
            (KeyCode::Char('a'), KeyModifiers::NONE) => {
                let paths = app.file_explorer.collect_analysis_paths();
                for path in paths {
                    app.request_analysis(path).await;
                }
            }
            (KeyCode::Char('r'), KeyModifiers::NONE) => {
                app.file_explorer.refresh().await?;
            }
            (KeyCode::Char('h'), KeyModifiers::NONE) => {
                app.file_explorer.show_hidden = !app.file_explorer.show_hidden;
                app.file_explorer.refresh().await?;
            }
            (KeyCode::Char('/'), KeyModifiers::NONE) => {
                app.file_explorer.filter_active = true;
            }
            (KeyCode::Esc, KeyModifiers::NONE) if !app.file_explorer.filter.is_empty() => {
                app.file_explorer.filter.clear();
                app.file_explorer.refresh().await?;
            }
            _ => {}
        }
        Ok(())
    }

    fn move_up(&mut self) {
        self.move_by(-1);
    }

    fn move_down(&mut self) {
        self.move_by(1);
    }

    fn move_by(&mut self, delta: isize) {
        let current = self
            .list_state
            .borrow()
            .selected()
            .map(|i| i as isize)
            .unwrap_or(0);
        self.move_to((current + delta).max(0) as usize);
    }

    fn move_to(&mut self, index: usize) {
        if self.entries.is_empty() {
            return;
        }
        let index = index.min(self.entries.len() - 1);
        self.list_state.borrow_mut().select(Some(index));
    }

    /// Collect the files the user wants analyzed (multi-select or highlighted file)
    fn collect_analysis_paths(&mut self) -> Vec<PathBuf> {
        if self.selected.is_empty() {
            let sel = self.list_state.borrow().selected();
            if let Some(selected) = sel {
                if selected < self.entries.len() {
                    let entry = &self.entries[selected];
                    if !entry.is_dir {
                        return vec![entry.path.clone()];
                    }
                }
            }
            vec![]
        } else {
            std::mem::take(&mut self.selected)
        }
    }

    pub fn can_go_up(&self) -> bool {
        self.current_dir.parent().is_some()
    }

    pub async fn go_up(&mut self) -> Result<()> {
        if let Some(parent) = self.current_dir.parent() {
            self.current_dir = parent.to_path_buf();
            self.refresh().await?;
        }
        Ok(())
    }

    async fn enter_dir(&mut self) -> Result<()> {
        let target = {
            let selected = self.list_state.borrow().selected();
            selected
                .and_then(|i| self.entries.get(i))
                .filter(|entry| entry.is_dir)
                .map(|entry| (entry.name == "..", entry.path.clone()))
        };
        if let Some((is_parent, path)) = target {
            // Keep current_dir canonical instead of appending "..".
            self.current_dir = if is_parent {
                self.current_dir
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or(path)
            } else {
                path
            };
            self.refresh().await?;
        }
        Ok(())
    }

    fn toggle_select(&mut self) {
        let sel = self.list_state.borrow().selected();
        if let Some(selected) = sel {
            if selected < self.entries.len() {
                let entry = &self.entries[selected];
                if !entry.is_dir {
                    let path = entry.path.clone();
                    if let Some(pos) = self.selected.iter().position(|p| p == &path) {
                        self.selected.remove(pos);
                    } else {
                        self.selected.push(path);
                    }
                }
            }
        }
    }

    /// Render the file explorer
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // Path
                Constraint::Min(0),    // File list
                Constraint::Length(1), // Info
            ])
            .split(area);

        let theme = &app.theme;
        let is_focused = app.focused_panel == FocusedPanel::Explorer;

        app.file_explorer.render_path_bar(frame, chunks[0], app);
        app.file_explorer
            .render_file_list(frame, chunks[1], theme, is_focused);
        app.file_explorer.render_info_bar(frame, chunks[2], app);
    }

    fn render_path_bar(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let mut spans = vec![Span::styled(
            self.current_dir.to_string_lossy().to_string(),
            theme.text(),
        )];

        if self.show_hidden {
            spans.push(Span::styled("   hidden", theme.dim_text()));
        }
        if self.filter_active {
            spans.push(Span::styled("   filter: ", theme.muted_text()));
            spans.push(Span::styled(
                format!("{}▏", self.filter),
                theme.accent_text(),
            ));
        } else if !self.filter.is_empty() {
            spans.push(Span::styled(
                format!("   filter: {}", self.filter),
                theme.dim_text(),
            ));
        }

        let paragraph = Paragraph::new(Line::from(spans)).style(theme.canvas());
        frame.render_widget(paragraph, area);
    }

    fn render_file_list(&self, frame: &mut Frame, area: Rect, theme: &Theme, is_focused: bool) {
        let block = section_block(format!("Files ({})", self.entries.len()), is_focused, theme);

        if self.entries.is_empty() {
            let message = if self.filter.is_empty() {
                "Empty directory"
            } else {
                "No matches"
            };
            let paragraph = empty_state(theme, message, "").block(block);
            frame.render_widget(paragraph, area);
            return;
        }

        let items: Vec<ListItem> = self
            .entries
            .iter()
            .map(|entry| {
                let is_multi_selected = self.selected.contains(&entry.path);
                let name = if entry.is_dir {
                    format!("{}/", entry.name)
                } else {
                    entry.name.clone()
                };
                let name_style = if entry.is_dir {
                    theme.text().add_modifier(Modifier::BOLD)
                } else {
                    theme.text()
                };

                let mut spans = vec![Span::styled(name, name_style)];
                if !entry.is_dir {
                    spans.push(Span::styled(
                        format!("  {}", crate::utils::format_size(entry.size)),
                        theme.dim_text(),
                    ));
                }
                if is_multi_selected {
                    spans.push(Span::styled("  ✓", theme.accent_text()));
                }

                ListItem::new(Line::from(spans))
            })
            .collect();

        let list = List::new(items)
            .block(block)
            .style(theme.text())
            .highlight_style(theme.selected())
            .highlight_symbol("▸ ");

        frame.render_stateful_widget(list, area, &mut self.list_state.borrow_mut());
    }

    fn render_info_bar(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;

        let info = if let Some(idx) = self.list_state.borrow().selected() {
            if idx < self.entries.len() {
                let entry = &self.entries[idx];
                if entry.is_dir {
                    format!("{}/", entry.name)
                } else {
                    let modified = entry
                        .modified
                        .map(|m| format!(" · {}", m.format("%Y-%m-%d %H:%M")))
                        .unwrap_or_default();
                    format!(
                        "{} · {}{}",
                        entry.name,
                        crate::utils::format_size(entry.size),
                        modified
                    )
                }
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let content = if !self.selected.is_empty() {
            format!("{} selected · {}", self.selected.len(), info)
        } else {
            info
        };

        let paragraph = Paragraph::new(Line::from(Span::styled(
            format!(" {}", content),
            theme.muted_text(),
        )))
        .style(theme.canvas());

        frame.render_widget(paragraph, area);
    }
}

impl Default for FileExplorerScreen {
    fn default() -> Self {
        Self::new()
    }
}
