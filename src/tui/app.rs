//! TUI application state and logic

use crate::tui::{
    screens::{
        BatchScreen, CompareScreen, DashboardScreen, DuplicatesScreen, FileAnalysisScreen,
        FileExplorerScreen, FormatInspectorScreen, GpsScreen, HelpScreen, SettingsScreen,
        TimelineScreen,
    },
    theme::Theme,
    widgets::StatusBar,
};
use crate::{AnalysisResult, AppConfig};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Margin, Rect},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};
use std::path::PathBuf;
use tokio::sync::mpsc;

/// Main application state
pub struct App {
    /// Application configuration
    pub config: AppConfig,
    /// Explicit config file path from `--config` (default path when None)
    pub config_path: Option<PathBuf>,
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

/// Result of one batch file, boxed to keep the task enum small.
#[derive(Debug)]
pub struct BatchFileOutcome {
    pub path: PathBuf,
    pub outcome: std::result::Result<AnalysisResult, String>,
}

/// Background tasks
#[derive(Debug)]
pub enum BackgroundTask {
    AnalyzeFile(PathBuf),
    BatchAnalyze(Vec<PathBuf>),
    /// One batch file finished; sent from the spawned batch worker.
    BatchFileDone(Box<BatchFileOutcome>),
    /// Progress tick from the batch worker.
    BatchProgress {
        done: usize,
        total: usize,
        file: String,
    },
    /// The batch worker sent its last message.
    BatchFinished,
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

impl Screen {
    /// Short screen name shown in the header
    pub fn label(self) -> &'static str {
        match self {
            Screen::Dashboard => "dashboard",
            Screen::FileExplorer => "explorer",
            Screen::FileAnalysis => "analysis",
            Screen::Gps => "location",
            Screen::Batch => "batch",
            Screen::Settings => "settings",
            Screen::Help => "help",
            Screen::Compare => "compare",
            Screen::Timeline => "timeline",
            Screen::Duplicates => "duplicates",
            Screen::FormatInspector => "formats",
        }
    }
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
        let theme = if config.theme.name == "high_contrast" {
            Theme::high_contrast()
        } else {
            Theme::default()
        };
        let file_explorer = FileExplorerScreen::new();
        let dashboard = DashboardScreen::new();
        let file_analysis = FileAnalysisScreen::new();
        let gps = GpsScreen::new();
        let batch = BatchScreen::new();
        let settings = SettingsScreen::new(&config);
        let help = HelpScreen::new();
        let compare = CompareScreen::new();
        let timeline = TimelineScreen::new();
        let duplicates = DuplicatesScreen::new();
        let format_inspector = FormatInspectorScreen::new();

        Ok(Self {
            config,
            config_path: None,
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
        // Ctrl+C quits even while typing in a filter.
        if key.code == KeyCode::Char('c') && key.modifiers == KeyModifiers::CONTROL {
            self.running = false;
            return Ok(());
        }
        // Filter input owns the keyboard so typing cannot trigger global shortcuts.
        if self.current_screen == Screen::FileExplorer && self.file_explorer.filter_active {
            FileExplorerScreen::handle_key(key, self).await?;
            return Ok(());
        }
        // An inactive filter still reserves Esc for clearing it.
        if self.current_screen == Screen::FileExplorer
            && key.code == KeyCode::Esc
            && !self.file_explorer.filter.is_empty()
        {
            FileExplorerScreen::handle_key(key, self).await?;
            return Ok(());
        }

        // Global shortcuts. Screen-specific keys below take precedence where noted.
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
            (KeyCode::F(1), _) => {
                self.current_screen = Screen::Help;
                return Ok(());
            }
            (KeyCode::Char('r'), KeyModifiers::NONE)
                if self.current_screen != Screen::FileExplorer =>
            {
                if let Some(ref path) = self.selected_file {
                    self.request_analysis(path.clone()).await;
                }
                return Ok(());
            }
            // `g` is "open map" on the location screen.
            (KeyCode::Char('g'), KeyModifiers::NONE) if self.current_screen != Screen::Gps => {
                if self.current_result.is_some() {
                    self.current_screen = Screen::Gps;
                }
                return Ok(());
            }
            // `h` is "hash tab" in analysis and "hidden files" in the explorer.
            (KeyCode::Char('h'), KeyModifiers::NONE)
                if !matches!(
                    self.current_screen,
                    Screen::FileAnalysis | Screen::FileExplorer
                ) =>
            {
                if self.current_result.is_some() {
                    self.current_screen = Screen::FileAnalysis;
                }
                return Ok(());
            }
            // `o` is "open map" on the location screen.
            (KeyCode::Char('o'), KeyModifiers::NONE) if self.current_screen != Screen::Gps => {
                if let Some(ref path) = self.selected_file {
                    self.open_file(path).await;
                }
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
            Screen::Dashboard => self.running = false,
            _ => self.current_screen = Screen::Dashboard,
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
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        self.status = format!("Analyzing {}...", name);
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
        self.file_analysis.scroll = 0;
        self.gps.scroll = 0;
        *self.dashboard.metadata_scroll.borrow_mut() = 0;
        *self.dashboard.gps_scroll.borrow_mut() = 0;
        self.status = "Analysis complete".to_string();
        self.error = None;
        if self.current_screen == Screen::FileExplorer {
            self.current_screen = Screen::FileAnalysis;
        }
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

        // Paint the canvas once so no terminal background shows through.
        frame.render_widget(Block::default().style(self.theme.canvas()), area);

        let inner = area.inner(Margin {
            horizontal: 1,
            vertical: 0,
        });

        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // Header
                Constraint::Length(1), // Rule
                Constraint::Min(0),    // Content
                Constraint::Length(1), // Footer
            ])
            .split(inner);

        self.render_header(frame, main_chunks[0]);
        self.render_rule(frame, main_chunks[1]);

        // Render content based on current screen
        match self.current_screen {
            Screen::Dashboard => {
                DashboardScreen::render(frame, main_chunks[2], self);
            }
            Screen::FileExplorer => {
                FileExplorerScreen::render(frame, main_chunks[2], self);
            }
            Screen::FileAnalysis => {
                FileAnalysisScreen::render(frame, main_chunks[2], self);
            }
            Screen::Gps => {
                GpsScreen::render(frame, main_chunks[2], self);
            }
            Screen::Batch => {
                BatchScreen::render(frame, main_chunks[2], self);
            }
            Screen::Settings => {
                SettingsScreen::render(frame, main_chunks[2], self);
            }
            Screen::Compare => {
                self.compare.render(frame, main_chunks[2], self);
            }
            Screen::Timeline => {
                self.timeline.render(frame, main_chunks[2], self);
            }
            Screen::Duplicates => {
                self.duplicates.render(frame, main_chunks[2], self);
            }
            Screen::FormatInspector => {
                self.format_inspector.render(frame, main_chunks[2], self);
            }
            Screen::Help => {
                self.help.render(frame, main_chunks[2], self);
            }
        }

        // Status message + contextual keys on one line.
        let shortcuts = self.get_shortcuts();
        let status_bar =
            StatusBar::new(&self.status, self.error.as_deref(), &shortcuts, &self.theme);
        frame.render_widget(status_bar, main_chunks[3]);
    }

    /// Render the one-line header
    fn render_header(&self, frame: &mut Frame, area: Rect) {
        let mut spans = vec![
            Span::styled("metadata", self.theme.title_text()),
            Span::styled(" tui", self.theme.muted_text()),
            Span::styled("   ", self.theme.dim_text()),
            Span::styled(self.current_screen.label(), self.theme.subtitle_text()),
        ];
        if let Some(name) = self
            .current_result
            .as_ref()
            .map(|r| r.file_info.name.as_str())
        {
            spans.push(Span::styled("   ", self.theme.dim_text()));
            spans.push(Span::styled(name.to_string(), self.theme.muted_text()));
        }

        let paragraph = Paragraph::new(Line::from(spans)).style(self.theme.canvas());
        frame.render_widget(paragraph, area);
    }

    /// Render the thin rule under the header
    fn render_rule(&self, frame: &mut Frame, area: Rect) {
        let rule = "─".repeat(area.width as usize);
        let paragraph = Paragraph::new(rule).style(self.theme.rule());
        frame.render_widget(paragraph, area);
    }

    /// Get contextual shortcuts (kept short; full list lives in Help)
    fn get_shortcuts(&self) -> Vec<(&'static str, &'static str)> {
        match self.current_screen {
            Screen::Dashboard => vec![
                ("↑↓", "move"),
                ("Tab", "pane"),
                ("e", "explore"),
                ("c", "compare"),
                ("t", "timeline"),
                ("?", "help"),
            ],
            Screen::FileExplorer => vec![
                ("↑↓", "move"),
                ("Enter", "open"),
                ("/", "filter"),
                ("a", "analyze"),
                ("?", "help"),
            ],
            Screen::FileAnalysis => vec![
                ("←→", "tabs"),
                ("g", "location"),
                ("r", "refresh"),
                ("?", "help"),
            ],
            Screen::Gps => vec![("d", "dms"), ("o", "map"), ("c", "copy"), ("?", "help")],
            Screen::Batch => vec![
                ("a", "analyze"),
                ("Enter", "view"),
                ("c", "clear"),
                ("r", "retry"),
                ("?", "help"),
            ],
            Screen::Settings => vec![("↑↓", "move"), ("Enter", "toggle"), ("Esc", "back")],
            Screen::Help => vec![("Esc", "close"), ("↑↓", "scroll")],
            Screen::Compare | Screen::Timeline | Screen::Duplicates | Screen::FormatInspector => {
                vec![("↑↓", "scroll"), ("Esc", "back"), ("?", "help")]
            }
        }
    }
}
