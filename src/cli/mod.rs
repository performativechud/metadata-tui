//! CLI module for metadata-tui

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "metadata-tui",
    version,
    about = "Premium Rust Metadata Intelligence & Digital Forensics",
    long_about = "A comprehensive metadata analysis tool with both CLI and TUI interfaces.\n\nRun without arguments to launch the TUI.",
    disable_help_subcommand = true,
    subcommand_required = false,
    arg_required_else_help = false
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Enable verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Suppress non-error output
    #[arg(short, long, global = true, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Output format
    #[arg(short, long, global = true, value_enum, default_value_t = OutputFormat::Text)]
    pub format: OutputFormat,

    /// Output file path
    #[arg(short, long, global = true)]
    pub output: Option<PathBuf>,

    /// Configuration file path
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Analyze file metadata comprehensively
    #[command(visible_alias = "a")]
    Analyze(AnalyzeArgs),

    /// Extract GPS/location data from files
    #[command(visible_alias = "g")]
    Gps(GpsArgs),

    /// Show basic file information
    #[command(visible_alias = "i")]
    Info(InfoArgs),

    /// Calculate file hashes
    #[command(visible_alias = "h")]
    Hash(HashArgs),

    /// Batch analyze multiple files/directories
    #[command(visible_alias = "b")]
    Batch(BatchArgs),

    /// List supported file formats
    #[command(visible_alias = "fmt")]
    Formats,

    /// Launch the TUI interface
    #[command(visible_alias = "ui")]
    Tui,

    /// Compare two files
    #[command(visible_aliases = ["cmp", "diff"])]
    Compare(CompareArgs),

    /// Find duplicate files
    #[command(visible_aliases = ["dup", "d"])]
    Duplicates(BatchArgs),

    /// Build metadata timeline
    #[command(visible_alias = "t")]
    Timeline(InfoArgs),

    /// Identify file format
    #[command(visible_alias = "id")]
    Identify(InfoArgs),

    /// Scan directory (alias for analyze)
    #[command(visible_alias = "s")]
    Scan(AnalyzeArgs),
}

#[derive(Args, Debug)]
pub struct CompareArgs {
    /// First file to compare
    #[arg(required = true)]
    pub file1: PathBuf,

    /// Second file to compare
    #[arg(required = true)]
    pub file2: PathBuf,
}

#[derive(Args, Debug)]
pub struct AnalyzeArgs {
    /// Files or directories to analyze
    #[arg(required = true, value_name = "PATH")]
    pub paths: Vec<PathBuf>,

    /// Recursively scan directories
    #[arg(short, long)]
    pub recursive: bool,

    /// Include filesystem timestamps
    #[arg(long, default_value_t = true)]
    pub timestamps: bool,

    /// Include camera/device info
    #[arg(long, default_value_t = true)]
    pub device_info: bool,
}

#[derive(Args, Debug)]
pub struct GpsArgs {
    /// Files or directories to analyze
    #[arg(required = true, value_name = "PATH")]
    pub paths: Vec<PathBuf>,

    /// Recursively scan directories
    #[arg(short, long)]
    pub recursive: bool,

    /// Enable reverse geocoding
    #[arg(long)]
    pub geocode: bool,

    /// Show coordinates in DMS format
    #[arg(long)]
    pub dms: bool,
}

#[derive(Args, Debug)]
pub struct InfoArgs {
    /// Files or directories to analyze
    #[arg(required = true, value_name = "PATH")]
    pub paths: Vec<PathBuf>,

    /// Recursively scan directories
    #[arg(short, long)]
    pub recursive: bool,
}

#[derive(Args, Debug)]
pub struct HashArgs {
    /// Files or directories to hash
    #[arg(required = true, value_name = "PATH")]
    pub paths: Vec<PathBuf>,

    /// Recursively scan directories
    #[arg(short, long)]
    pub recursive: bool,

    /// Hash algorithm (currently only SHA-256)
    #[arg(short, long, default_value = "sha256")]
    pub algorithm: String,

    /// Verify against known hash
    #[arg(long, value_name = "HASH")]
    pub verify: Option<String>,
}

#[derive(Args, Debug)]
pub struct BatchArgs {
    /// Directories to scan
    #[arg(required = true, value_name = "DIR")]
    pub paths: Vec<PathBuf>,

    /// Recursively scan directories
    #[arg(short, long, default_value_t = true)]
    pub recursive: bool,

    /// Show progress bar
    #[arg(short, long, default_value_t = true)]
    pub progress: bool,

    /// Number of parallel workers
    #[arg(short, long, default_value = "4")]
    pub workers: usize,

    /// Continue on errors
    #[arg(long, default_value_t = true)]
    pub continue_on_error: bool,
}

#[derive(ValueEnum, Clone, Debug, Default)]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
    Csv,
}
