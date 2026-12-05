//! metadata-tui - Premium Rust Metadata Intelligence & Digital Forensics
//!
//! A comprehensive metadata analysis tool with both CLI and TUI interfaces.

pub mod analysis;
pub mod analyzer;
pub mod cli;
pub mod config;
pub mod extractor;
pub mod formats;
#[cfg(feature = "reverse-geocoding")]
pub mod geocoding;
pub mod gps;
pub mod hashing;
pub mod identify;
pub mod metadata;
pub mod model;
pub mod output;
pub mod tui;
pub mod utils;

use anyhow::Result;
use std::path::PathBuf;

/// Main analysis result containing all extracted information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AnalysisResult {
    pub file_info: FileInfo,
    pub metadata: Option<metadata::ExtractedMetadata>,
    pub gps: Option<gps::GpsData>,
    pub hashes: hashing::FileHashes,
    pub analysis_notes: Vec<String>,
    /// Unified metadata document (extractor registry + identification)
    pub document: model::MetadataDocument,
}

/// Basic file information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileInfo {
    pub path: PathBuf,
    pub name: String,
    pub extension: Option<String>,
    pub mime_type: String,
    pub size: u64,
    pub created: Option<chrono::DateTime<chrono::Utc>>,
    pub modified: Option<chrono::DateTime<chrono::Utc>>,
    pub accessed: Option<chrono::DateTime<chrono::Utc>>,
    pub dimensions: Option<(u32, u32)>,
    pub format: Option<String>,
}

/// Configuration for the application
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AppConfig {
    pub theme: ThemeConfig,
    pub geocoding: GeocodingConfig,
    pub output: OutputConfig,
    pub scanning: ScanningConfig,
}

/// Theme configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ThemeConfig {
    pub name: String,
    pub dark_mode: bool,
}

/// Geocoding configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GeocodingConfig {
    pub enabled: bool,
    pub provider: String,
    pub cache_results: bool,
}

/// Output configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OutputConfig {
    pub json_pretty: bool,
    pub include_hashes: bool,
    pub include_gps: bool,
}

/// Scanning configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScanningConfig {
    pub recursive: bool,
    pub follow_symlinks: bool,
    pub max_depth: Option<usize>,
    pub excluded_patterns: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeConfig {
                name: "default".to_string(),
                dark_mode: true,
            },
            geocoding: GeocodingConfig {
                enabled: false,
                provider: "nominatim".to_string(),
                cache_results: true,
            },
            output: OutputConfig {
                json_pretty: true,
                include_hashes: true,
                include_gps: true,
            },
            scanning: ScanningConfig {
                recursive: false,
                follow_symlinks: false,
                max_depth: None,
                excluded_patterns: vec![],
            },
        }
    }
}

/// Main entry point for analysis
pub async fn analyze_file(path: &std::path::Path, config: &AppConfig) -> Result<AnalysisResult> {
    analyzer::analyze_file(path, config).await
}

/// Batch analyze multiple files
#[allow(clippy::type_complexity)]
pub async fn analyze_batch(
    paths: &[PathBuf],
    config: &AppConfig,
    progress_callback: Option<Box<dyn Fn(usize, usize, &PathBuf) + Send + Sync>>,
) -> Result<Vec<AnalysisResult>> {
    analyzer::analyze_batch(paths, config, progress_callback).await
}
