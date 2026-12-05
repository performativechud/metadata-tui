//! Batch analysis screen

use crate::tui::app::App;
use crate::AnalysisResult;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, Gauge, List, ListItem, ListState, Paragraph},
    Frame,
};
use std::cell::RefCell;
use std::path::PathBuf;

/// Batch screen
pub struct BatchScreen {
    /// Selected directories
    pub directories: Vec<PathBuf>,
    /// Files to process
    pub files: Vec<BatchFile>,
    /// List state
    pub list_state: RefCell<ListState>,
    /// Current progress
    pub progress: f64,
    /// Current file being processed
    pub current_file: String,
    /// Is processing
    pub is_processing: bool,
    /// Results
    pub results: Vec<AnalysisResult>,
    /// Errors
    pub errors: Vec<(PathBuf, String)>,
    /// Scroll position
    pub scroll: u16,
}

#[derive(Debug, Clone)]
pub struct BatchFile {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub status: BatchStatus,
    pub result: Option<AnalysisResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BatchStatus {
    Pending,
    Processing,
    Complete,
    Error,
    Skipped,
}

impl BatchScreen {
    /// Create a new batch screen
    pub fn new() -> Self {
        let mut list_state = ListState::default();
        list_state.select(Some(0));

        Self {
            directories: Vec::new(),
            files: Vec::new(),
            list_state: RefCell::new(list_state),
            progress: 0.0,
            current_file: String::new(),
            is_processing: false,
            results: Vec::new(),
            errors: Vec::new(),
            scroll: 0,
        }
    }

    /// Add a directory to scan
    pub async fn add_directory(&mut self, path: PathBuf, recursive: bool) -> Result<()> {
        self.directories.push(path.clone());
        self.scan_directory(&path, recursive).await?;
        Ok(())
    }

    /// Scan directory for files
    async fn scan_directory(&mut self, path: &PathBuf, recursive: bool) -> Result<()> {
        use walkdir::WalkDir;

        let walker = WalkDir::new(path)
            .follow_links(false)
            .max_depth(if recursive { usize::MAX } else { 1 });

        for entry in walker {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();

                if matches!(
                    ext.as_str(),
                    "jpg" | "jpeg" | "tiff" | "tif" | "png" | "webp" | "pdf"
                ) {
                    let metadata = entry.metadata()?;
                    self.files.push(BatchFile {
                        path: path.to_path_buf(),
                        name: path.file_name().unwrap().to_string_lossy().to_string(),
                        size: metadata.len(),
                        status: BatchStatus::Pending,
                        result: None,
                        error: None,
                    });
                }
            }
        }

        Ok(())
    }

    /// Handle key events
    pub async fn handle_key(key: KeyEvent, app: &mut App) -> Result<()> {
        match (key.code, key.modifiers) {
            (KeyCode::Up, KeyModifiers::NONE) => {
                app.batch.move_up();
            }
            (KeyCode::Down, KeyModifiers::NONE) => {
                app.batch.move_down();
            }
            (KeyCode::PageUp, _) => {
                for _ in 0..10 {
                    app.batch.move_up();
                }
            }
            (KeyCode::PageDown, _) => {
                for _ in 0..10 {
                    app.batch.move_down();
                }
            }
            (KeyCode::Home, _) => {
                app.batch.list_state.borrow_mut().select(Some(0));
            }
            (KeyCode::End, _) => {
                let len = app.batch.files.len().saturating_sub(1);
                app.batch.list_state.borrow_mut().select(Some(len));
            }
            (KeyCode::Char(' '), KeyModifiers::NONE) => {
                app.batch.toggle_select();
            }
            (KeyCode::Char('a'), KeyModifiers::NONE) => {
                if !app.batch.is_processing {
                    app.batch.start_batch(&mut app.status).await;
                }
            }
            (KeyCode::Char('x'), KeyModifiers::NONE) => {
                app.batch.clear_selection();
            }
            (KeyCode::Char('c'), KeyModifiers::NONE) => {
                app.batch.clear_all().await;
            }
            (KeyCode::Enter, KeyModifiers::NONE) => {
                app.batch.view_selected(&mut app.status).await;
            }
            (KeyCode::Char('r'), KeyModifiers::NONE) => {
                app.batch.retry_failed().await;
            }
            _ => {}
        }
        Ok(())
    }

    fn move_up(&self) {
        let sel = self.list_state.borrow().selected();
        if let Some(selected) = sel {
            if selected > 0 {
                self.list_state.borrow_mut().select(Some(selected - 1));
            }
        }
    }

    fn move_down(&self) {
        let sel = self.list_state.borrow().selected();
        if let Some(selected) = sel {
            if selected + 1 < self.files.len() {
                self.list_state.borrow_mut().select(Some(selected + 1));
            }
        } else if !self.files.is_empty() {
            self.list_state.borrow_mut().select(Some(0));
        }
    }

    fn toggle_select(&self) {
        // Not implemented - could add multi-select for batch
    }

    fn clear_selection(&self) {
        // Clear any selection
    }

    async fn clear_all(&mut self) {
        self.files.clear();
        self.results.clear();
        self.errors.clear();
        self.progress = 0.0;
        self.current_file.clear();
        self.list_state.borrow_mut().select(Some(0));
    }

    async fn start_batch(&mut self, status: &mut String) {
        self.is_processing = true;
        self.progress = 0.0;
        self.results.clear();
        self.errors.clear();

        let mut pending_files: Vec<_> = self
            .files
            .iter_mut()
            .filter(|f| f.status == BatchStatus::Pending)
            .collect();

        let total = pending_files.len();

        for (i, file) in pending_files.iter_mut().enumerate() {
            self.current_file = file.name.clone();
            file.status = BatchStatus::Processing;
            self.progress = (i as f64 / total as f64) * 100.0;
            *status = format!("Processing: {}", file.name);

            // Simulate async analysis - in real implementation would call analyzer
            // For now we'll just mark as complete
            file.status = BatchStatus::Complete;
        }

        self.progress = 100.0;
        self.is_processing = false;
        self.current_file.clear();
        *status = "Batch complete".to_string();
    }

    async fn view_selected(&mut self, status: &mut String) {
        let sel = self.list_state.borrow().selected();
        if let Some(selected) = sel {
            if selected < self.files.len() {
                let file = &self.files[selected];
                if file.status == BatchStatus::Complete {
                    // In real implementation, would load the result
                    *status = format!("Viewing: {}", file.name);
                }
            }
        }
    }

    async fn retry_failed(&mut self) {
        for file in &mut self.files {
            if file.status == BatchStatus::Error {
                file.status = BatchStatus::Pending;
                file.error = None;
            }
        }
    }

    /// Render the batch screen
    pub fn render(frame: &mut Frame, area: Rect, app: &App) {
        // Layout
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Header with progress
                Constraint::Min(0),    // File list
                Constraint::Length(3), // Stats bar
            ])
            .split(area);

        // Header with progress
        app.batch.render_header(frame, chunks[0], app);

        // File list
        app.batch.render_file_list(frame, chunks[1], app);

        // Stats bar
        app.batch.render_stats(frame, chunks[2], app);
    }

    fn render_header(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Explorer;

        let progress_text = if self.is_processing {
            format!("Processing: {} ({:.1}%)", self.current_file, self.progress)
        } else if self.progress > 0.0 {
            format!("Complete: {:.0}%", self.progress)
        } else {
            "Ready".to_string()
        };

        let gauge = Gauge::default()
            .block(
                Block::default()
                    .title(" BATCH PROGRESS ")
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .gauge_style(Style::default().fg(theme.accent).bg(theme.panel_bg))
            .percent(self.progress as u16)
            .label(progress_text);

        frame.render_widget(gauge, area);
    }

    fn render_file_list(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Explorer;

        let items: Vec<ListItem> = self
            .files
            .iter()
            .enumerate()
            .map(|(i, file)| {
                let is_selected = self.list_state.borrow().selected() == Some(i);

                let (status_char, _status_style) = match file.status {
                    BatchStatus::Pending => ("⏳", theme.muted_text()),
                    BatchStatus::Processing => ("⚙", theme.info_text()),
                    BatchStatus::Complete => ("✓", theme.success_text()),
                    BatchStatus::Error => ("✗", theme.error_text()),
                    BatchStatus::Skipped => ("⊘", theme.warning_text()),
                };

                let style = if is_selected && is_focused {
                    theme.selected()
                } else if is_selected {
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    theme.text()
                };

                let size_str = crate::utils::format_size(file.size);
                let error_str = file
                    .error
                    .as_ref()
                    .map(|e| format!(" - {}", e))
                    .unwrap_or_default();

                ListItem::new(format!(
                    "{} {} [{}]{}",
                    status_char, file.name, size_str, error_str
                ))
                .style(style)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .title(format!(" FILES ({}) ", self.files.len()))
                    .borders(Borders::ALL)
                    .border_style(if is_focused {
                        theme.border_focused()
                    } else {
                        theme.border_normal()
                    })
                    .style(theme.panel()),
            )
            .highlight_style(theme.selected())
            .highlight_symbol("► ");

        frame.render_stateful_widget(list, area, &mut self.list_state.borrow_mut());
    }

    fn render_stats(&self, frame: &mut Frame, area: Rect, app: &App) {
        let theme = &app.theme;
        let is_focused = app.focused_panel == crate::tui::app::FocusedPanel::Explorer;

        let complete = self
            .files
            .iter()
            .filter(|f| f.status == BatchStatus::Complete)
            .count();
        let error = self
            .files
            .iter()
            .filter(|f| f.status == BatchStatus::Error)
            .count();
        let pending = self
            .files
            .iter()
            .filter(|f| f.status == BatchStatus::Pending)
            .count();
        let processing = self
            .files
            .iter()
            .filter(|f| f.status == BatchStatus::Processing)
            .count();

        let content = format!(
            "Total: {}  ✓ Complete: {}  ✗ Errors: {}  ⏳ Pending: {}  ⚙ Processing: {}",
            self.files.len(),
            complete,
            error,
            pending,
            processing
        );

        let paragraph = Paragraph::new(content)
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

        frame.render_widget(paragraph, area);
    }
}

impl Default for BatchScreen {
    fn default() -> Self {
        Self::new()
    }
}
