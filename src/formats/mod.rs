//! File format detection and handling
//!
//! Legacy v1 path, retained deliberately: it fills `FileInfo.dimensions` and
//! `FileInfo.format`, which remain part of the public `AnalysisResult` schema.
//! The unified `document.format` is authoritative for new code. This module
//! stays until the schema break that removes the duplicated fields.

use anyhow::Result;
use mime_guess::from_path;
use std::path::Path;

/// Supported file format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FileFormat {
    Jpeg,
    Tiff,
    Png,
    WebP,
    Pdf,
    Mp4,
    Unknown,
}

impl FileFormat {
    /// Detect format from file extension
    pub fn from_extension(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        match ext.as_str() {
            "jpg" | "jpeg" | "jpe" | "jfif" => FileFormat::Jpeg,
            "tiff" | "tif" => FileFormat::Tiff,
            "png" => FileFormat::Png,
            "webp" => FileFormat::WebP,
            "pdf" => FileFormat::Pdf,
            "mp4" | "m4v" | "mov" => FileFormat::Mp4,
            _ => FileFormat::Unknown,
        }
    }

    /// Detect format from MIME type
    pub fn from_mime(mime: &str) -> Self {
        match mime {
            "image/jpeg" => FileFormat::Jpeg,
            "image/tiff" => FileFormat::Tiff,
            "image/png" => FileFormat::Png,
            "image/webp" => FileFormat::WebP,
            "application/pdf" => FileFormat::Pdf,
            "video/mp4" => FileFormat::Mp4,
            _ => FileFormat::Unknown,
        }
    }

    /// Get MIME type for format
    pub fn mime_type(&self) -> &'static str {
        match self {
            FileFormat::Jpeg => "image/jpeg",
            FileFormat::Tiff => "image/tiff",
            FileFormat::Png => "image/png",
            FileFormat::WebP => "image/webp",
            FileFormat::Pdf => "application/pdf",
            FileFormat::Mp4 => "video/mp4",
            FileFormat::Unknown => "application/octet-stream",
        }
    }

    /// Check if format supports EXIF
    pub fn supports_exif(&self) -> bool {
        matches!(self, FileFormat::Jpeg | FileFormat::Tiff | FileFormat::WebP)
    }

    /// Check if format supports GPS
    pub fn supports_gps(&self) -> bool {
        matches!(self, FileFormat::Jpeg | FileFormat::Tiff)
    }

    /// Get format description
    pub fn description(&self) -> &'static str {
        match self {
            FileFormat::Jpeg => "JPEG Image (EXIF, GPS, ICC)",
            FileFormat::Tiff => "TIFF Image (EXIF, GPS, ICC)",
            FileFormat::Png => "PNG Image (Basic metadata, text chunks)",
            FileFormat::WebP => "WebP Image (EXIF, XMP, ICC)",
            FileFormat::Pdf => "PDF Document (Info dict, XMP)",
            FileFormat::Mp4 => "MP4 Video (Basic container info)",
            FileFormat::Unknown => "Unknown format",
        }
    }

    /// Get file extensions for format
    pub fn extensions(&self) -> &'static [&'static str] {
        match self {
            FileFormat::Jpeg => &["jpg", "jpeg", "jpe", "jfif"],
            FileFormat::Tiff => &["tiff", "tif"],
            FileFormat::Png => &["png"],
            FileFormat::WebP => &["webp"],
            FileFormat::Pdf => &["pdf"],
            FileFormat::Mp4 => &["mp4", "m4v", "mov"],
            FileFormat::Unknown => &[],
        }
    }
}

/// Detect file format from path
pub fn detect_format(path: &Path) -> FileFormat {
    // Try extension first
    let format = FileFormat::from_extension(path);
    if format != FileFormat::Unknown {
        return format;
    }

    // Try MIME type
    let mime = from_path(path).first_or_octet_stream();
    FileFormat::from_mime(mime.as_ref())
}

/// Get image dimensions for supported formats
pub async fn get_dimensions(path: &Path) -> Result<Option<(u32, u32)>> {
    let format = detect_format(path);

    match format {
        FileFormat::Jpeg | FileFormat::Tiff | FileFormat::Png | FileFormat::WebP => {
            let img = image::io::Reader::open(path)?.decode()?;
            Ok(Some((img.width(), img.height())))
        }
        _ => Ok(None),
    }
}

/// Check if a file format is supported for metadata extraction
pub fn is_supported_for_metadata(format: FileFormat) -> bool {
    !matches!(format, FileFormat::Unknown | FileFormat::Mp4)
}

/// Check if a file format is supported for GPS extraction
pub fn is_supported_for_gps(format: FileFormat) -> bool {
    matches!(format, FileFormat::Jpeg | FileFormat::Tiff)
}

/// Get all supported formats
pub fn supported_formats() -> Vec<FileFormat> {
    vec![
        FileFormat::Jpeg,
        FileFormat::Tiff,
        FileFormat::Png,
        FileFormat::WebP,
        FileFormat::Pdf,
        FileFormat::Mp4,
    ]
}
