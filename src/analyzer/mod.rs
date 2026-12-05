//! Core analysis engine

use crate::{
    extractor, formats, gps, gps::GpsData, hashing, identify, metadata, model, AnalysisResult,
    AppConfig, FileInfo,
};
use anyhow::Result;
use std::path::Path;
use tokio::fs;

/// Analyze a single file
pub async fn analyze_file(path: &Path, config: &AppConfig) -> Result<AnalysisResult> {
    // Get file info
    let file_info = get_file_info(path).await?;

    // Calculate hashes
    let hashes = if config.output.include_hashes {
        hashing::FileHashes::calculate(path).await?
    } else {
        hashing::FileHashes {
            sha256: String::new(),
            size: file_info.size,
        }
    };

    // Unified metadata document: build bounded input, run extractor registry,
    // cross-check with signature-based identification.
    let sha = if config.output.include_hashes {
        Some(hashes.sha256.clone())
    } else {
        None
    };
    let input = model::open_file_input(path, &file_info.mime_type, sha).await?;
    let mut document = extractor::extract_all(&input);
    document.format = Some(identify::identify(&input.header, input.ext.as_deref()));

    // Legacy extraction (kept for backward compat; consumers migrate to
    // `document`, then this path is removed). A failure here must not abort
    // the unified pipeline.
    let metadata = match metadata::extract_metadata(path).await {
        Ok(m) => m,
        Err(e) => {
            document.diagnostics.push(model::Diagnostic {
                level: model::DiagnosticLevel::Warning,
                source: "metadata:legacy".to_string(),
                message: format!("legacy metadata extraction failed: {e}"),
            });
            None
        }
    };

    // Extract GPS
    let gps = match gps::extract_gps(path).await {
        Ok(g) => g,
        Err(e) => {
            document.diagnostics.push(model::Diagnostic {
                level: model::DiagnosticLevel::Warning,
                source: "gps:legacy".to_string(),
                message: format!("GPS extraction failed: {e}"),
            });
            None
        }
    };

    // Generate analysis notes
    let analysis_notes = generate_analysis_notes(&file_info, &metadata, &gps);

    Ok(AnalysisResult {
        file_info,
        metadata,
        gps,
        hashes,
        analysis_notes,
        document,
    })
}

/// Batch analyze multiple files
#[allow(clippy::type_complexity)]
pub async fn analyze_batch(
    paths: &[std::path::PathBuf],
    config: &AppConfig,
    progress_callback: Option<Box<dyn Fn(usize, usize, &std::path::PathBuf) + Send + Sync>>,
) -> Result<Vec<AnalysisResult>> {
    let mut results = Vec::with_capacity(paths.len());

    for (i, path) in paths.iter().enumerate() {
        if let Some(ref cb) = progress_callback {
            cb(i + 1, paths.len(), path);
        }

        match analyze_file(path, config).await {
            Ok(result) => results.push(result),
            Err(e) => {
                eprintln!("Error analyzing {}: {}", path.display(), e);
                // Continue with other files
            }
        }
    }

    Ok(results)
}

/// Get file information
async fn get_file_info(path: &Path) -> Result<FileInfo> {
    let metadata = fs::metadata(path).await?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();

    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());

    let mime_type = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();

    let size = metadata.len();

    let created = metadata
        .created()
        .ok()
        .map(chrono::DateTime::<chrono::Utc>::from);

    let modified = metadata
        .modified()
        .ok()
        .map(chrono::DateTime::<chrono::Utc>::from);

    let accessed = metadata
        .accessed()
        .ok()
        .map(chrono::DateTime::<chrono::Utc>::from);

    // Get dimensions for images
    let dimensions = formats::get_dimensions(path).await.ok().flatten();

    // Detect format
    let format = Some(formats::detect_format(path).description().to_string());

    Ok(FileInfo {
        path: path.to_path_buf(),
        name,
        extension,
        mime_type,
        size,
        created,
        modified,
        accessed,
        dimensions,
        format,
    })
}

/// Generate analysis notes based on extracted data
fn generate_analysis_notes(
    file_info: &FileInfo,
    metadata: &Option<metadata::ExtractedMetadata>,
    gps: &Option<GpsData>,
) -> Vec<String> {
    let mut notes = Vec::new();

    // Check for GPS
    if gps.as_ref().is_none_or(|g| !g.has_coordinates()) {
        notes.push("No GPS coordinates found in file".to_string());
    } else {
        notes.push("GPS coordinates present".to_string());
    }

    // Check for camera info
    if let Some(meta) = metadata {
        if meta.make.is_none() && meta.model.is_none() {
            notes.push("No camera make/model information found".to_string());
        }

        // Check for software/editing info
        if let Some(ref software) = meta.software {
            let lower = software.to_lowercase();
            if lower.contains("photoshop")
                || lower.contains("lightroom")
                || lower.contains("gimp")
                || lower.contains("edit")
                || lower.contains("adobe")
            {
                notes.push(format!("Edited with: {}", software));
            }
        }

        // Check for timestamp inconsistencies
        if let (Some(original), Some(modified)) = (meta.datetime_original, meta.datetime_modified) {
            if original != modified {
                let diff = (modified - original).num_seconds().abs();
                if diff > 60 {
                    notes.push(format!(
                        "Timestamp mismatch: original vs modified differs by {} seconds",
                        diff
                    ));
                }
            }
        }

        // Check for missing EXIF
        if meta.raw_tags.is_empty() && file_info.mime_type.starts_with("image/") {
            notes.push("No EXIF metadata found (may be stripped)".to_string());
        }
    }

    // Check file size vs dimensions
    if let Some((w, h)) = file_info.dimensions {
        let expected_min_size = (w * h * 3) as u64; // Rough estimate for RGB
        if file_info.size < expected_min_size / 10 {
            notes.push(
                "File size unusually small for dimensions (heavy compression or corrupt)"
                    .to_string(),
            );
        }
    }

    notes
}
