//! TUI screens

pub mod batch;
pub mod compare;
pub mod dashboard;
pub mod duplicates;
pub mod file_analysis;
pub mod file_explorer;
pub mod format_inspector;
pub mod gps;
pub mod help;
pub mod settings;
pub mod timeline;

pub use batch::BatchScreen;
pub use compare::CompareScreen;
pub use dashboard::DashboardScreen;
pub use duplicates::DuplicatesScreen;
pub use file_analysis::FileAnalysisScreen;
pub use file_explorer::FileExplorerScreen;
pub use format_inspector::FormatInspectorScreen;
pub use gps::GpsScreen;
pub use help::HelpScreen;
pub use settings::SettingsScreen;
pub use timeline::TimelineScreen;
