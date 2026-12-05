//! TUI application state and logic

use crate::tui::{
    screens::{
        BatchScreen, CompareScreen, DashboardScreen, DuplicatesScreen, FileAnalysisScreen,
        FileExplorerScreen, FormatInspectorScreen, GpsScreen, HelpScreen, SettingsScreen,
        TimelineScreen,
    },
    theme::Theme,
    widgets::{ShortcutBar, StatusBar},
};
use crate::{AnalysisResult, AppConfig};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    Frame,
};
use std::path::PathBuf;
use tokio::sync::mpsc;

/// Main application state
pub struct App {
    /// Application configuration
    pub config: AppConfig,
    /// Current theme
    pub theme: Theme,
    /// Current screen
    pub current_screen: Screen,
    /// File explorer state
    pub file_explorer: FileExplorerScreen,
    /// Dashboard screen
    pub dashboard: DashboardScreen,
    /// File analysis screen
    pub file_analysis: FileAnalysisScreen,
    /// GPS screen
    pub gps: GpsScreen,
    /// Batch screen
    pub batch: BatchScreen,
    /// Settings screen
    pub settings: SettingsScreen,
    /// Compare screen
    pub compare: CompareScreen,
    /// Timeline screen
    pub timeline: TimelineScreen,
    /// Duplicates screen
    pub duplicates: DuplicatesScreen,
    /// Format inspector screen
    pub format_inspector: FormatInspectorScreen,
    /// Currently selected file
    pub selected_file: Option<PathBuf>,
    /// Current analysis result
    pub current_result: Option<AnalysisResult>,
    /// Recent analysis history
    pub history: Vec<AnalysisResult>,
    /// Status message
    pub status: String,
    /// Error message
    pub error: Option<String>,
    /// Is running
    pub running: bool,
    /// Focused panel
    pub focused_panel: FocusedPanel,
    /// Terminal size
    pub terminal_size: Rect,
    /// Sender for background tasks
    pub task_sender: Option<mpsc::UnboundedSender<BackgroundTask>>,
    /// Help screen
    pub help: HelpScreen,
}

/// Background tasks
#[derive(Debug)]
pub enum BackgroundTask {
    AnalyzeFile(PathBuf),
    BatchAnalyze(Vec<PathBuf>),
    ReverseGeocode(f64, f64),
    LoadDirectory(PathBuf),
}

/// Screen identifiers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    FileExplorer,
    FileAnalysis,
    Gps,
    Batch,
    Settings,
    Help,
    Compare,
    Timeline,
    Duplicates,
    FormatInspector,
}

/// Focused panel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedPanel {
    Explorer,
    Overview,
    Metadata,
    Gps,
    Status,
}

impl App {
    /// Create a new application instance
    pub async fn new(config: AppConfig) -> Result<Self> {
        let theme = Theme::default();
        let file_explorer = FileExplorerScreen::new();
        let dashboard = DashboardScreen::new();
        let file_analysis = FileAnalysisScreen::new();
        let gps = GpsScreen::new();
        let batch = BatchScreen::new();
        let settings = SettingsScreen::new(&config);
        let help = HelpScreen::new();
        let compare = CompareScreen;
        let timeline = TimelineScreen;
        let duplicates = DuplicatesScreen { duplicates: vec![] };
        let format_inspector = FormatInspectorScreen { metadata: vec![] };

        Ok(Self {
            config,
            theme,
            current_screen: Screen::Dashboard,
            file_explorer,
            dashboard,
            file_analysis,
            gps,
            batch,
            settings,
            help,
            compare,
            timeline,
            duplicates,
            format_inspector,
            selected_file: None,
            current_result: None,
            history: Vec::new(),
            status: "Ready".to_string(),
            error: None,
            running: true,
            focused_panel: FocusedPanel::Explorer,
            terminal_size: Rect::default(),
            task_sender: None,
        })
    }

    /// Set the task sender for background operations
    pub fn set_task_sender(&mut self, sender: mpsc::UnboundedSender<BackgroundTask>) {
        self.task_sender = Some(sender);
    }

    /// Handle a key event
    pub async fn handle_key(&mut self, key: KeyEvent) -> Result<()> {
        // Global shortcuts
        match (key.code, key.modifiers) {
            (KeyCode::Char('q'), KeyModifiers::NONE) => {
                self.running = false;
                return Ok(());
            }
            (KeyCode::Char('?'), KeyModifiers::NONE) => {
                self.current_screen = Screen::Help;
                return Ok(());
            }
            (KeyCode::Esc, KeyModifiers::NONE) => {
                self.handle_escape();
                return Ok(());
            }
            (KeyCode::Tab, KeyModifiers::NONE) => {
                self.cycle_focus_forward();
                return Ok(());
            }
            (KeyCode::BackTab, KeyModifiers::NONE) => {
                self.cycle_focus_backward();
                return Ok(());
            }
            (KeyCode::Char('r'), KeyModifiers::NONE) => {
                if let Some(ref path) = self.selected_file {
                    self.request_analysis(path.clone()).await;
                }
                return Ok(());
            }
            (KeyCode::Char('g'), KeyModifiers::NONE) => {
                if self.current_result.is_some() {
                    self.current_screen = Screen::Gps;
                }
                return Ok(());
            }
            (KeyCode::Char('h'), KeyModifiers::NONE) => {
                if self.current_result.is_some() {
                    self.current_screen = Screen::FileAnalysis;
                }
                return Ok(());
            }
            (KeyCode::Char('o'), KeyModifiers::NONE) => {
                if let Some(ref path) = self.selected_file {
                    self.open_file(path).await;
                }
                return Ok(());
            }
            (KeyCode::F(1), _) => {
                self.current_screen = Screen::Help;
                return Ok(());
            }
            _ => {}
        }

        // Screen-specific handling
        match self.current_screen {
            Screen::Dashboard => {
                DashboardScreen::handle_key(key, self).await?;
            }
            Screen::FileExplorer => {
                FileExplorerScreen::handle_key(key, self).await?;
            }
            Screen::FileAnalysis => {
                FileAnalysisScreen::handle_key(key, self).await?;
            }
            Screen::Gps => {
                GpsScreen::handle_key(key, self).await?;
            }
            Screen::Batch => {
                BatchScreen::handle_key(key, self).await?;
            }
            Screen::Settings => {
                SettingsScreen::handle_key(key, self).await?;
            }
            Screen::Help => {
                HelpScreen::handle_key(key, self).await?;
            }
            Screen::Compare => {
                CompareScreen::handle_key(key, self).await?;
            }
            Screen::Timeline => {
                TimelineScreen::handle_key(key, self).await?;
            }
            Screen::Duplicates => {
                DuplicatesScreen::handle_key(key, self).await?;
            }
            Screen::FormatInspector => {
                FormatInspectorScreen::handle_key(key, self).await?;
            }
        }

        Ok(())
    }

    /// Handle escape key
    fn handle_escape(&mut self) {
        match self.current_screen {
            Screen::FileAnalysis
            | Screen::Gps
            | Screen::Batch
            | Screen::Settings
            | Screen::Help => {
                self.current_screen = Screen::Dashboard;
            }
            Screen::FileExplorer => {
                self.current_screen = Screen::Dashboard;
            }
            Screen::Dashboard => {
                self.running = false;
            }
            _ => {}
        }
    }

    /// Cycle focus forward
    fn cycle_focus_forward(&mut self) {
        self.focused_panel = match self.focused_panel {
            FocusedPanel::Explorer => FocusedPanel::Overview,
            FocusedPanel::Overview => FocusedPanel::Metadata,
            FocusedPanel::Metadata => FocusedPanel::Gps,
            FocusedPanel::Gps => FocusedPanel::Status,
            FocusedPanel::Status => FocusedPanel::Explorer,
        };
    }

    /// Cycle focus backward
    fn cycle_focus_backward(&mut self) {
        self.focused_panel = match self.focused_panel {
            FocusedPanel::Explorer => FocusedPanel::Status,
            FocusedPanel::Status => FocusedPanel::Gps,
            FocusedPanel::Gps => FocusedPanel::Metadata,
            FocusedPanel::Metadata => FocusedPanel::Overview,
            FocusedPanel::Overview => FocusedPanel::Explorer,
        };
    }

    /// Request file analysis
    pub async fn request_analysis(&mut self, path: PathBuf) {
        self.status = format!(
            "Analyzing {}...",
            path.file_name().unwrap().to_string_lossy()
        );
        if let Some(ref sender) = self.task_sender {
            let _ = sender.send(BackgroundTask::AnalyzeFile(path));
        }
    }

    /// Open file with system default
    pub async fn open_file(&self, path: &PathBuf) {
        let _ = tokio::process::Command::new("xdg-open").arg(path).spawn();
    }

    /// Update with analysis result
    pub fn update_result(&mut self, result: AnalysisResult) {
        self.current_result = Some(result.clone());
        self.selected_file = Some(result.file_info.path.clone());
        self.history.insert(0, result);
        if self.history.len() > 50 {
            self.history.truncate(50);
        }
        self.status = "Analysis complete".to_string();
        self.error = None;
    }

    /// Set error
    pub fn set_error(&mut self, error: String) {
        self.error = Some(error.clone());
        self.status = format!("Error: {}", error);
    }

    /// Set status
    pub fn set_status(&mut self, status: String) {
        self.status = status;
    }

    /// Render the application
    pub fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();
        self.terminal_size = area;

        // Main layout
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Header
                Constraint::Min(0),    // Content
                Constraint::Length(1), // Status bar
                Constraint::Length(1), // Shortcuts
            ])
            .split(area);

        // Render header
        self.render_header(frame, main_chunks[0]);

        // Render content based on current screen
        match self.current_screen {
            Screen::Dashboard => {
                DashboardScreen::render(frame, main_chunks[1], self);
            }
            Screen::FileExplorer => {
                FileExplorerScreen::render(frame, main_chunks[1], self);
            }
            Screen::FileAnalysis => {
                FileAnalysisScreen::render(frame, main_chunks[1], self);
            }
            Screen::Gps => {
                GpsScreen::render(frame, main_chunks[1], self);
            }
            Screen::Batch => {
                BatchScreen::render(frame, main_chunks[1], self);
            }
            Screen::Settings => {
                SettingsScreen::render(frame, main_chunks[1], self);
            }
            Screen::Compare => {
                self.compare.render(frame, main_chunks[1], self);
            }
            Screen::Timeline => {
                self.timeline.render(frame, main_chunks[1], self);
            }
            Screen::Duplicates => {
                self.duplicates.render(frame, main_chunks[1], self);
            }
            Screen::FormatInspector => {
                self.format_inspector.render(frame, main_chunks[1], self);
            }
            Screen::Help => {
                self.help.render(frame, main_chunks[1], self);
            }
        }

        // Render status bar
        let status_bar = StatusBar::new(&self.status, self.error.as_deref(), &self.theme);
        frame.render_widget(status_bar, main_chunks[2]);

        // Render shortcut bar
        let shortcuts = self.get_shortcuts();
        let shortcut_bar = ShortcutBar::new(&shortcuts, &self.theme);
        frame.render_widget(shortcut_bar, main_chunks[3]);
    }

    /// Render header
    fn render_header(&self, frame: &mut Frame, area: Rect) {
        use ratatui::layout::Alignment;
        use ratatui::widgets::Paragraph;

        let title = Paragraph::new("METADATA-TUI")
            .style(self.theme.title_text())
            .alignment(Alignment::Left);

        let subtitle = Paragraph::new("METADATA INTELLIGENCE & DIGITAL FORENSICS")
            .style(self.theme.subtitle_text())
            .alignment(Alignment::Right);

        let header_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        frame.render_widget(title, header_layout[0]);
        frame.render_widget(subtitle, header_layout[1]);
    }

    /// Get contextual shortcuts
    fn get_shortcuts(&self) -> Vec<(&'static str, &'static str)> {
        let mut shortcuts = vec![
            ("↑↓", "Navigate"),
            ("Tab", "Switch panel"),
            ("Enter", "Select"),
            ("Esc", "Back"),
            ("?", "Help"),
            ("q", "Quit"),
        ];

        match self.current_screen {
            Screen::Dashboard => {
                shortcuts.extend([
                    ("/", "Search"),
                    ("e", "Explorer"),
                    ("b", "Batch"),
                    ("s", "Settings"),
                ]);
            }
            Screen::FileExplorer => {
                shortcuts.extend([
                    ("←", "Up dir"),
                    ("→", "Enter dir"),
                    ("Space", "Select"),
                    ("a", "Analyze"),
                ]);
            }
            Screen::FileAnalysis => {
                shortcuts.extend([("g", "GPS"), ("h", "Hash"), ("c", "Copy hash")]);
            }
            Screen::Gps => {
                shortcuts.extend([("c", "Copy coords"), ("o", "Open map")]);
            }
            Screen::Batch => {
                shortcuts.extend([("Space", "Toggle"), ("a", "Analyze all"), ("x", "Clear")]);
            }
            Screen::Settings => {
                shortcuts.extend([("t", "Theme"), ("g", "Geocoding")]);
            }
            Screen::Help => {
                shortcuts.clear();
                shortcuts.extend([("Esc", "Close"), ("↑↓", "Scroll")]);
            }
            _ => {}
        }

        shortcuts
    }
}
