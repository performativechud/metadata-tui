//! Integration tests for metadata-tui

use metadata_tui::{analyze_file, AnalysisResult, AppConfig};
use tempfile::NamedTempFile;

/// Create a minimal valid JPEG for testing
fn create_test_jpeg() -> NamedTempFile {
    // Minimal JPEG: SOI + APP0 (JFIF) + EOI
    let jpeg_data = vec![
        0xFF, 0xD8, // SOI
        0xFF, 0xE0, 0x00, 0x10, // APP0 marker + length (16)
        0x4A, 0x46, 0x49, 0x46, 0x00, // "JFIF\0"
        0x01, 0x01, // Version 1.1
        0x00, // Units: none
        0x00, 0x01, // X density
        0x00, 0x01, // Y density
        0x00, 0x00, // Thumbnail size
        0xFF, 0xD9, // EOI
    ];
    let file = NamedTempFile::with_suffix(".jpg").unwrap();
    std::fs::write(file.path(), jpeg_data).unwrap();
    file
}

#[test]
fn test_short_command_aliases_parse() {
    use clap::Parser;
    use metadata_tui::cli::{Cli, Commands};

    let parse = |args: &[&str]| {
        Cli::try_parse_from(std::iter::once("metadata-tui").chain(args.iter().copied()))
            .unwrap()
            .command
            .unwrap()
    };

    assert!(matches!(parse(&["a", "x.jpg"]), Commands::Analyze(_)));
    assert!(matches!(parse(&["g", "x.jpg"]), Commands::Gps(_)));
    assert!(matches!(parse(&["i", "x.jpg"]), Commands::Info(_)));
    assert!(matches!(parse(&["h", "x.jpg"]), Commands::Hash(_)));
    assert!(matches!(parse(&["b", "."]), Commands::Batch(_)));
    assert!(matches!(parse(&["cmp", "a", "b"]), Commands::Compare(_)));
    assert!(matches!(parse(&["dup", "."]), Commands::Duplicates(_)));
    assert!(matches!(parse(&["t", "."]), Commands::Timeline(_)));
    assert!(matches!(parse(&["id", "."]), Commands::Identify(_)));
    assert!(matches!(parse(&["fmt"]), Commands::Formats));
    assert!(matches!(parse(&["ui"]), Commands::Tui));
}

#[tokio::test]
async fn test_config_explicit_path_missing_is_error() {
    let missing = std::env::temp_dir().join("metadata-tui-does-not-exist.toml");
    let _ = std::fs::remove_file(&missing);
    assert!(metadata_tui::config::load_config_from(&missing)
        .await
        .is_err());
}

#[tokio::test]
async fn test_config_explicit_path_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("custom.toml");
    let mut config = AppConfig::default();
    config.theme.name = "high_contrast".to_string();

    metadata_tui::config::save_config_to(&path, &config)
        .await
        .unwrap();
    let loaded = metadata_tui::config::load_config_from(&path).await.unwrap();
    assert_eq!(loaded.theme.name, "high_contrast");
}

#[tokio::test]
async fn test_analyze_minimal_jpeg() {
    let file = create_test_jpeg();
    let config = AppConfig::default();
    let result = analyze_file(file.path(), &config).await;
    assert!(result.is_ok(), "Failed to analyze JPEG: {:?}", result.err());

    let analysis = result.unwrap();
    assert_eq!(analysis.file_info.mime_type, "image/jpeg");
    assert_eq!(
        analysis.file_info.name,
        file.path().file_name().unwrap().to_string_lossy()
    );
    assert!(analysis.hashes.sha256.len() == 64); // SHA-256 hex = 64 chars
}

#[tokio::test]
async fn test_analyze_nonexistent_file() {
    let config = AppConfig::default();
    let result = analyze_file(std::path::Path::new("/nonexistent/path.jpg"), &config).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_config_defaults() {
    let config = AppConfig::default();
    assert_eq!(config.theme.name, "default");
    assert!(config.theme.dark_mode);
    assert!(!config.geocoding.enabled);
    assert!(config.output.json_pretty);
    assert!(config.output.include_hashes);
    assert!(!config.scanning.recursive);
    assert!(!config.scanning.follow_symlinks);
}

#[tokio::test]
async fn test_gps_data_validation() {
    use metadata_tui::gps::GpsData;

    let mut gps = GpsData::new();
    assert!(!gps.has_coordinates());

    gps.latitude = Some(37.7749);
    gps.longitude = Some(-122.4194);
    assert!(gps.has_coordinates());

    gps.latitude_dms = Some(metadata_tui::gps::DmsCoordinate {
        degrees: 37,
        minutes: 46,
        seconds: 29.4,
        hemisphere: 'N',
    });
    gps.longitude_dms = Some(metadata_tui::gps::DmsCoordinate {
        degrees: 122,
        minutes: 25,
        seconds: 11.6,
        hemisphere: 'W',
    });

    let decimal = gps.format_decimal();
    assert!(decimal.contains("37.7749"));
    assert!(decimal.contains("-122.4194"));

    let dms = gps.format_dms();
    assert!(dms.contains("°"));
    assert!(dms.contains("'"));
    assert!(dms.contains("\""));
}

#[tokio::test]
async fn test_hash_calculation() {
    use metadata_tui::hashing::FileHashes;
    use std::io::Write;
    use tempfile::NamedTempFile;

    let mut file = NamedTempFile::new().unwrap();
    file.write_all(b"test content").unwrap();
    file.flush().unwrap();

    let hashes = FileHashes::calculate(file.path()).await.unwrap();
    assert_eq!(hashes.size, 12);
    assert_eq!(hashes.sha256.len(), 64);

    // Same content = same hash
    let mut file2 = NamedTempFile::new().unwrap();
    file2.write_all(b"test content").unwrap();
    file2.flush().unwrap();

    let hashes2 = FileHashes::calculate(file2.path()).await.unwrap();
    assert_eq!(hashes.sha256, hashes2.sha256);

    // Different content = different hash
    let mut file3 = NamedTempFile::new().unwrap();
    file3.write_all(b"different content").unwrap();
    file3.flush().unwrap();

    let hashes3 = FileHashes::calculate(file3.path()).await.unwrap();
    assert_ne!(hashes.sha256, hashes3.sha256);
}

#[tokio::test]
async fn test_format_size() {
    use metadata_tui::utils::format_size;

    assert_eq!(format_size(0), "0 B");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1024), "1.00 KB");
    assert_eq!(format_size(1024 * 1024), "1.00 MB");
    assert_eq!(format_size(1024 * 1024 * 1024), "1.00 GB");
    assert_eq!(format_size(1536), "1.50 KB");
}

#[tokio::test]
async fn test_analysis_result_serialization() {
    let file = create_test_jpeg();
    let config = AppConfig::default();
    let result = analyze_file(file.path(), &config).await.unwrap();

    // Test JSON serialization
    let json = serde_json::to_string(&result).unwrap();
    assert!(json.contains("file_info"));
    assert!(json.contains("sha256"));

    // Test deserialization
    let deserialized: AnalysisResult = serde_json::from_str(&json).unwrap();
    assert_eq!(deserialized.hashes.sha256, result.hashes.sha256);
}

#[tokio::test]
async fn test_output_formatter_json() {
    let file = create_test_jpeg();
    let config = AppConfig::default();
    let result = analyze_file(file.path(), &config).await.unwrap();
    let results = vec![result];

    let json = metadata_tui::output::OutputFormatter::format_json(&results, true).unwrap();
    assert!(json.starts_with('['));
    assert!(json.contains("file_info"));
}

#[tokio::test]
async fn test_compare_logic() {
    let file1 = create_test_jpeg();
    let file2 = create_test_jpeg();
    let config = AppConfig::default();
    let res1 = analyze_file(file1.path(), &config).await.unwrap();
    let res2 = analyze_file(file2.path(), &config).await.unwrap();
    let comp = metadata_tui::analysis::compare_documents(&res1.document, &res2.document);
    // Should be equal
    assert!(comp.hash_match);
}

#[tokio::test]
async fn test_identify_path() {
    let file = create_test_jpeg();
    let info = metadata_tui::identify::identify_path(file.path())
        .await
        .unwrap();
    assert_eq!(info.name, "JPEG");
}
