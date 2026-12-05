//! Output formatting module

use crate::{gps::GpsData, hashing::FileHashes, AnalysisResult, FileInfo};
use anyhow::Result;
use std::path::Path;

/// Output formatters
pub struct OutputFormatter;

impl OutputFormatter {
    /// Format analysis results as JSON
    pub fn format_json(results: &[AnalysisResult], pretty: bool) -> Result<String> {
        if pretty {
            Ok(serde_json::to_string_pretty(results)?)
        } else {
            Ok(serde_json::to_string(results)?)
        }
    }

    /// Format analysis results as text
    pub fn format_text(results: &[AnalysisResult]) -> String {
        let mut out = String::new();

        for (i, result) in results.iter().enumerate() {
            if i > 0 {
                out.push('\n');
                out.push_str(&"═".repeat(60));
                out.push('\n');
            }

            out.push_str(&format!("FILE: {}\n", result.file_info.name));
            out.push_str(&format!("Path: {}\n", result.file_info.path.display()));
            out.push_str(&format!("Format: {}\n", result.file_info.mime_type));
            out.push_str(&format!(
                "Size: {} bytes ({:.2} MB)\n",
                result.file_info.size,
                result.file_info.size as f64 / 1_048_576.0
            ));

            if let Some((w, h)) = result.file_info.dimensions {
                out.push_str(&format!("Dimensions: {}x{}\n", w, h));
            }

            if let Some(created) = result.file_info.created {
                out.push_str(&format!(
                    "Created: {}\n",
                    created.format("%Y-%m-%d %H:%M:%S UTC")
                ));
            }
            if let Some(modified) = result.file_info.modified {
                out.push_str(&format!(
                    "Modified: {}\n",
                    modified.format("%Y-%m-%d %H:%M:%S UTC")
                ));
            }
            if let Some(accessed) = result.file_info.accessed {
                out.push_str(&format!(
                    "Accessed: {}\n",
                    accessed.format("%Y-%m-%d %H:%M:%S UTC")
                ));
            }

            if let Some(ref meta) = result.metadata {
                out.push_str("\n--- EXIF Metadata ---\n");
                out.push_str(&meta.format_summary());
            }

            if let Some(ref gps) = result.gps {
                out.push_str("\n--- GPS Data ---\n");
                out.push_str(&gps.format_summary());
            }

            if !result.document.fields.is_empty() {
                out.push_str("\n--- Extracted Metadata ---\n");
                for field in &result.document.fields {
                    out.push_str(&format!(
                        "  [{:?}] {}: {}\n",
                        field.category,
                        field.label,
                        field.value.display()
                    ));
                }
            }

            if !result.document.diagnostics.is_empty() {
                out.push_str("\n--- Diagnostics ---\n");
                for d in &result.document.diagnostics {
                    out.push_str(&format!("  {:?} [{}]: {}\n", d.level, d.source, d.message));
                }
            }

            out.push_str("\n--- Hashes ---\n");
            out.push_str(&format!("SHA-256: {}\n", result.hashes.sha256));
            out.push_str(&format!("Size: {} bytes\n", result.hashes.size));

            if !result.analysis_notes.is_empty() {
                out.push_str("\n--- Analysis Notes ---\n");
                for note in &result.analysis_notes {
                    out.push_str(&format!("  • {}\n", note));
                }
            }
        }

        out
    }

    /// Format GPS-only output
    pub fn format_gps_json(gps_data: &[GpsData], pretty: bool) -> Result<String> {
        if pretty {
            Ok(serde_json::to_string_pretty(gps_data)?)
        } else {
            Ok(serde_json::to_string(gps_data)?)
        }
    }

    pub fn format_gps_text(gps_data: &[GpsData]) -> String {
        let mut out = String::new();

        for (i, gps) in gps_data.iter().enumerate() {
            if i > 0 {
                out.push_str("\n---\n");
            }
            out.push_str(&gps.format_summary());
        }

        out
    }

    /// Format file info only
    pub fn format_info_json(file_info: &[&FileInfo], pretty: bool) -> Result<String> {
        if pretty {
            Ok(serde_json::to_string_pretty(file_info)?)
        } else {
            Ok(serde_json::to_string(file_info)?)
        }
    }

    pub fn format_info_text(file_info: &[&FileInfo]) -> String {
        let mut out = String::new();

        for (i, info) in file_info.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }

            out.push_str(&format!("=== {} ===\n", info.name));
            out.push_str(&format!("Path: {}\n", info.path.display()));
            out.push_str(&format!("MIME: {}\n", info.mime_type));
            out.push_str(&format!(
                "Size: {} bytes ({:.2} MB)\n",
                info.size,
                info.size as f64 / 1_048_576.0
            ));

            if let Some((w, h)) = info.dimensions {
                out.push_str(&format!("Dimensions: {}x{}\n", w, h));
            }

            if let Some(created) = info.created {
                out.push_str(&format!(
                    "Created: {}\n",
                    created.format("%Y-%m-%d %H:%M:%S UTC")
                ));
            }
            if let Some(modified) = info.modified {
                out.push_str(&format!(
                    "Modified: {}\n",
                    modified.format("%Y-%m-%d %H:%M:%S UTC")
                ));
            }
            if let Some(accessed) = info.accessed {
                out.push_str(&format!(
                    "Accessed: {}\n",
                    accessed.format("%Y-%m-%d %H:%M:%S UTC")
                ));
            }
        }

        out
    }

    /// Format hashes only
    pub fn format_hash_json(hashes: &[(&FileInfo, &FileHashes)], pretty: bool) -> Result<String> {
        #[derive(serde::Serialize)]
        struct HashEntry<'a> {
            file: &'a FileInfo,
            hash: &'a FileHashes,
        }

        let entries: Vec<_> = hashes
            .iter()
            .map(|(f, h)| HashEntry { file: f, hash: h })
            .collect();

        if pretty {
            Ok(serde_json::to_string_pretty(&entries)?)
        } else {
            Ok(serde_json::to_string(&entries)?)
        }
    }

    pub fn format_hash_text(hashes: &[(&FileInfo, &FileHashes)]) -> String {
        let mut out = String::new();

        for (info, hash) in hashes {
            out.push_str(&format!("{}  {}\n", hash.sha256, info.path.display()));
        }

        out
    }

    /// Format file info as CSV.
    pub fn format_info_csv(results: &[AnalysisResult]) -> String {
        let mut out = String::from("file,path,mime,size,width,height,created,modified,accessed\n");
        for r in results {
            let (w, h) = r
                .file_info
                .dimensions
                .map(|(w, h)| (w.to_string(), h.to_string()))
                .unwrap_or_default();
            let fmt = |d: Option<chrono::DateTime<chrono::Utc>>| {
                d.map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_default()
            };
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{}\n",
                escape_csv(&r.file_info.name),
                escape_csv(&r.file_info.path.to_string_lossy()),
                escape_csv(&r.file_info.mime_type),
                r.file_info.size,
                w,
                h,
                escape_csv(&fmt(r.file_info.created)),
                escape_csv(&fmt(r.file_info.modified)),
                escape_csv(&fmt(r.file_info.accessed)),
            ));
        }
        out
    }

    /// Format hashes as CSV.
    pub fn format_hash_csv(results: &[AnalysisResult]) -> String {
        let mut out = String::from("sha256,size,path\n");
        for r in results {
            out.push_str(&format!(
                "{},{},{}\n",
                escape_csv(&r.hashes.sha256),
                r.hashes.size,
                escape_csv(&r.file_info.path.to_string_lossy())
            ));
        }
        out
    }

    /// Format GPS data as CSV (files with coordinates only).
    pub fn format_gps_csv(results: &[AnalysisResult]) -> String {
        let mut out = String::from("file,path,latitude,longitude,altitude,address\n");
        for r in results {
            let Some(gps) = r.gps.as_ref().filter(|g| g.has_coordinates()) else {
                continue;
            };
            out.push_str(&format!(
                "{},{},{},{},{},{}\n",
                escape_csv(&r.file_info.name),
                escape_csv(&r.file_info.path.to_string_lossy()),
                gps.latitude.map(|v| v.to_string()).unwrap_or_default(),
                gps.longitude.map(|v| v.to_string()).unwrap_or_default(),
                gps.altitude.map(|v| v.to_string()).unwrap_or_default(),
                escape_csv(gps.address.as_deref().unwrap_or("")),
            ));
        }
        out
    }

    /// Write output to file
    pub async fn write_output(content: &str, path: &Path) -> Result<()> {
        tokio::fs::write(path, content).await?;
        Ok(())
    }
}

/// Batch report generator
pub struct BatchReport;

impl BatchReport {
    /// Generate a summary report for batch analysis
    pub fn generate_summary(results: &[AnalysisResult]) -> String {
        let total = results.len();
        let with_gps = results
            .iter()
            .filter(|r| r.gps.as_ref().is_some_and(|g| g.has_coordinates()))
            .count();
        let with_metadata = results.iter().filter(|r| r.metadata.is_some()).count();
        let with_exif = results
            .iter()
            .filter(|r| r.metadata.as_ref().is_some_and(|m| !m.raw_tags.is_empty()))
            .count();

        let total_size: u64 = results.iter().map(|r| r.file_info.size).sum();

        let mut formats = std::collections::HashMap::new();
        for r in results {
            *formats.entry(r.file_info.mime_type.clone()).or_insert(0) += 1;
        }

        let mut out = String::new();
        out.push_str("╔═══════════════════════════════════════════════════════════╗\n");
        out.push_str("║                    BATCH ANALYSIS REPORT                    ║\n");
        out.push_str("╠═══════════════════════════════════════════════════════════╣\n");
        out.push_str(&format!("║  Files Analyzed: {:>42} ║\n", total));
        out.push_str(&format!(
            "║  Total Size: {:>45.2} MB ║\n",
            total_size as f64 / 1_048_576.0
        ));
        out.push_str(&format!("║  With EXIF Data: {:>41} ║\n", with_exif));
        out.push_str(&format!("║  With GPS Data: {:>42} ║\n", with_gps));
        out.push_str(&format!("║  With Metadata: {:>42} ║\n", with_metadata));
        out.push_str("╠═══════════════════════════════════════════════════════════╣\n");
        out.push_str("║  Format Distribution:                                       ║\n");
        for (fmt, count) in formats {
            out.push_str(&format!("║    {}: {:>48} ║\n", fmt, count));
        }
        out.push_str("╚═══════════════════════════════════════════════════════════╝\n");

        out
    }

    /// Generate CSV export
    pub fn generate_csv(results: &[AnalysisResult]) -> String {
        let mut out = String::new();
        out.push_str("file,path,format,size,width,height,created,modified,has_gps,latitude,longitude,altitude,sha256\n");

        for r in results {
            let gps = r.gps.as_ref();
            let lat = gps
                .and_then(|g| g.latitude)
                .map(|v| v.to_string())
                .unwrap_or_default();
            let lon = gps
                .and_then(|g| g.longitude)
                .map(|v| v.to_string())
                .unwrap_or_default();
            let alt = gps
                .and_then(|g| g.altitude)
                .map(|v| v.to_string())
                .unwrap_or_default();
            let has_gps = gps.is_some_and(|g| g.has_coordinates());

            let (w, h) = r
                .file_info
                .dimensions
                .map(|(w, h)| (w.to_string(), h.to_string()))
                .unwrap_or_default();

            let created = r
                .file_info
                .created
                .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                .unwrap_or_default();
            let modified = r
                .file_info
                .modified
                .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                .unwrap_or_default();

            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                escape_csv(&r.file_info.name),
                escape_csv(&r.file_info.path.to_string_lossy()),
                escape_csv(&r.file_info.mime_type),
                r.file_info.size,
                w,
                h,
                escape_csv(&created),
                escape_csv(&modified),
                has_gps,
                escape_csv(&lat),
                escape_csv(&lon),
                escape_csv(&alt),
                r.hashes.sha256
            ));
        }

        out
    }
}

fn escape_csv(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
