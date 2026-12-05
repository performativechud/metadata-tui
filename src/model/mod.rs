//! Unified metadata data model
//!
//! This module defines the canonical metadata representation used by all extractors,
//! analysis modules, and output formats. It is format-agnostic and preserves
//! original values, source information, and confidence levels.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Type of confidence for extracted metadata fields.
/// Range 0.0 (guess) to 1.0 (authoritative). Standard levels:
/// - HIGH = 0.90
/// - MEDIUM = 0.50
/// - LOW = 0.20
pub type Confidence = f32;

pub const CONF_HIGH: Confidence = 0.90;
pub const CONF_MED: Confidence = 0.50;
pub const CONF_LOW: Confidence = 0.20;

/// Metadata value with type preservation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum MetadataValue {
    /// Text string (UTF-8). May be truncated with a note in diagnostics.
    Text(String),
    /// Signed integer.
    Integer(i64),
    /// Floating point number.
    Float(f64),
    /// Boolean.
    Bool(bool),
    /// DateTime with timezone (Utc).
    DateTime(DateTime<Utc>),
    /// DateTime from source with unknown/missing timezone (stored as raw string).
    RawDateTime(String),
    /// Binary data reference (stored as length + hex preview, not full blob).
    Binary { byte_len: u64, hex_preview: String },
    /// Array of values.
    Array(Vec<MetadataValue>),
}

impl MetadataValue {
    /// Get a display string for UI/logging.
    pub fn display(&self) -> String {
        match self {
            MetadataValue::Text(s) => s.clone(),
            MetadataValue::Integer(i) => i.to_string(),
            MetadataValue::Float(f) => format!("{:.6}", f)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string(),
            MetadataValue::Bool(b) => b.to_string(),
            MetadataValue::DateTime(dt) => dt.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            MetadataValue::RawDateTime(s) => format!("{} (tz unknown)", s),
            MetadataValue::Binary { byte_len, .. } => format!("[binary {} bytes]", byte_len),
            MetadataValue::Array(v) => format!("[{} items]", v.len()),
        }
    }

    /// Try to get as text (for comparison/search).
    pub fn as_text(&self) -> Option<&str> {
        match self {
            MetadataValue::Text(s) => Some(s),
            _ => None,
        }
    }
}

/// High-level category of a metadata field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetadataCategory {
    /// Camera/exposure/lens settings
    Camera,
    /// Image properties (dimensions, color space, compression)
    Image,
    /// Audio properties (codec, bitrate, sample rate, tags)
    Audio,
    /// Video properties (codec, resolution, frame rate, streams)
    Video,
    /// Document properties (author, title, page count, revision)
    Document,
    /// Container/box structure (MP4 atoms, RIFF chunks, etc.)
    Container,
    /// Archive metadata (compression method, entry count, sizes)
    Archive,
    /// Executable/binary metadata (architecture, imports, sections)
    Executable,
    /// Font metadata (family, designer, version, tables)
    Font,
    /// GPS / location data
    Gps,
    /// Timestamps (embedded or filesystem)
    Timestamp,
    /// Encoding / character set information
    Encoding,
    /// Filesystem metadata (permissions, ownership, inode)
    Filesystem,
    /// Cryptographic hashes
    Hash,
    /// Network-related (not currently used)
    Network,
    /// Uncategorized / other
    Other,
}

/// Source standard or format from which a field was extracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MetadataSource {
    /// EXIF (JPEG/TIFF/WEBP)
    Exif,
    /// XMP (embedded XML)
    Xmp,
    /// IPTC / IIM (legacy press photo metadata)
    Iptc,
    /// ID3v2 (MP3/AIFF)
    Id3,
    /// Vorbis Comments (OGG/FLAC/Opus)
    Vorbis,
    /// MP4/MOV atoms (ISO-BMFF)
    Mp4Atom,
    /// Matroska/WebM (EBML)
    Matroska,
    /// RIFF (WAV/AVI)
    Riff,
    /// ZIP central directory
    Zip,
    /// TAR header
    Tar,
    /// GZIP header
    Gzip,
    /// BZIP2 header
    Bzip2,
    /// XZ/LZMA header
    Xz,
    /// 7-Zip header
    SevenZip,
    /// RAR header
    Rar,
    /// PDF Info dictionary / XMP
    Pdf,
    /// OOXML core/app/custom properties (docx/xlsx/pptx)
    Ooxml,
    /// ODF meta.xml (odt/ods/odp)
    Odf,
    /// RTF header
    Rtf,
    /// ELF sections/symbols
    Elf,
    /// PE/COFF headers
    Pe,
    /// Mach-O load commands
    Macho,
    /// SFNT (TTF/OTF name table)
    Sfnt,
    /// WOFF / WOFF2 header
    Woff,
    /// Filesystem stat
    Fs,
    /// Generic / fallback (magic bytes, MIME, extension)
    Generic,
    /// Unknown
    None_,
}

/// A single metadata field with full provenance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataField {
    /// Machine-readable field name (stable key, e.g., "exif:exposure_time")
    pub name: String,
    /// Human-readable label (e.g., "Exposure Time")
    pub label: String,
    /// The value with type information
    pub value: MetadataValue,
    /// High-level category
    pub category: MetadataCategory,
    /// Source standard
    pub source: MetadataSource,
    /// Extraction confidence [0.0, 1.0]
    pub confidence: Confidence,
}

impl MetadataField {
    pub fn new(
        name: impl Into<String>,
        label: impl Into<String>,
        value: MetadataValue,
        category: MetadataCategory,
        source: MetadataSource,
        confidence: Confidence,
    ) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            value,
            category,
            source,
            confidence,
        }
    }
}

/// Extraction diagnostic (warning, truncation, corruption notice).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Severity level
    pub level: DiagnosticLevel,
    /// Source of the diagnostic (extractor id or "parser")
    pub source: String,
    /// Human-readable message
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Error,
}

/// Information about the detected file format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatInfo {
    /// Format name (e.g., "JPEG", "MP4", "PDF")
    pub name: String,
    /// Format family
    pub family: FormatFamily,
    /// Detection confidence [0.0, 1.0]
    pub confidence: Confidence,
    /// Matched signature (hex) if applicable
    pub signature_match: Option<String>,
    /// Extension/signature mismatch description
    pub extension_mismatch: Option<String>,
}

/// Top-level format family for UI grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatFamily {
    Image,
    Audio,
    Video,
    Document,
    Archive,
    Executable,
    Font,
    Database,
    Text,
    Data,
    Unknown,
}

/// Complete metadata document from all extractors for a file.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetadataDocument {
    /// Format identification
    pub format: Option<FormatInfo>,
    /// All extracted fields
    pub fields: Vec<MetadataField>,
    /// Diagnostics from extraction
    pub diagnostics: Vec<Diagnostic>,
}

impl MetadataDocument {
    /// Merge another document into this one.
    pub fn merge(&mut self, other: MetadataDocument) {
        self.fields.extend(other.fields);
        self.diagnostics.extend(other.diagnostics);
        // Keep the highest-confidence format info
        if let Some(other_fmt) = other.format {
            if !self
                .format
                .as_ref()
                .is_some_and(|f| f.confidence >= other_fmt.confidence)
            {
                self.format = Some(other_fmt);
            }
        }
    }

    /// Get all fields of a given category.
    pub fn fields_by_category(&self, cat: MetadataCategory) -> Vec<&MetadataField> {
        self.fields.iter().filter(|f| f.category == cat).collect()
    }

    /// Find a field by name (first match).
    pub fn field(&self, name: &str) -> Option<&MetadataField> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// Get field's display value as text (for comparison/search).
    pub fn field_text(&self, name: &str) -> Option<String> {
        self.field(name).map(|f| f.value.display())
    }

    /// Check if any field of a category exists.
    pub fn has_category(&self, cat: MetadataCategory) -> bool {
        self.fields.iter().any(|f| f.category == cat)
    }

    /// Total field count.
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

/// Timeline event for chronological analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    /// Descriptive label (e.g., "File created", "Photo taken", "GPS fix")
    pub label: String,
    /// Source of this timestamp
    pub source: String,
    /// Parsed timestamp in UTC (None if unparseable)
    pub time: Option<DateTime<Utc>>,
    /// Original raw string from source
    pub raw: String,
    /// Whether the timezone is known (true for filesystem timestamps, false for naive EXIF)
    pub tz_known: bool,
}

/// Normalized timeline for a file.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Timeline {
    pub events: Vec<TimelineEvent>,
}

impl Timeline {
    /// Sort events chronologically (None times go to end).
    pub fn sort(&mut self) {
        self.events.sort_by(|a, b| match (a.time, b.time) {
            (Some(ta), Some(tb)) => ta.cmp(&tb),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
    }

    /// Get events within a time range.
    pub fn range(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Vec<&TimelineEvent> {
        self.events
            .iter()
            .filter(|e| matches!(e.time, Some(t) if t >= start && t <= end))
            .collect()
    }
}

/// Metadata stripping assessment finding.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrippingFinding {
    /// Short indicator (e.g., "no_exif", "timestamp_mismatch")
    pub indicator: String,
    /// Human-readable explanation
    pub explanation: String,
    /// Confidence this finding suggests stripping [0.0, 1.0] (max 0.5)
    pub confidence: Confidence,
}

/// Comparison result between two files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comparison {
    /// Fields only in A
    pub only_in_a: Vec<FieldDiff>,
    /// Fields only in B
    pub only_in_b: Vec<FieldDiff>,
    /// Fields with different values
    pub changed: Vec<FieldDiff>,
    /// Fields with identical values
    pub identical: Vec<FieldDiff>,
    /// Whether SHA-256 hashes match
    pub hash_match: bool,
    /// GPS distance in km (if both have coordinates)
    pub gps_distance_km: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDiff {
    pub name: String,
    pub label: String,
    pub category: MetadataCategory,
    pub value_a: Option<String>,
    pub value_b: Option<String>,
}

/// Duplicate group (files with identical SHA-256).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub files: Vec<PathBuf>,
    pub size: u64,
}

/// Duplicate detection report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateReport {
    pub groups: Vec<DuplicateGroup>,
    pub total_wasteful_bytes: u64,
    pub files_scanned: usize,
}

impl DuplicateReport {
    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    pub fn duplicate_file_count(&self) -> usize {
        self.groups
            .iter()
            .map(|g| g.files.len().saturating_sub(1))
            .sum()
    }
}

/// History entry for a previously analyzed file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub mime_type: String,
    pub sha256_prefix: String, // first 16 chars
    pub format: String,
    pub has_gps: bool,
    pub analyzed_at: DateTime<Utc>,
}

/// History storage (JSONL at XDG data dir).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct History {
    pub entries: Vec<HistoryEntry>,
    pub max_entries: usize,
}

impl History {
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries,
        }
    }

    pub fn record(&mut self, entry: HistoryEntry) {
        self.entries.insert(0, entry);
        if self.entries.len() > self.max_entries {
            self.entries.truncate(self.max_entries);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Metadata extraction input (pre-read header + filesystem info).
#[derive(Debug, Clone)]
pub struct FileInput {
    pub path: PathBuf,
    pub name: String,
    pub ext: Option<String>,
    pub mime: String,
    pub size: u64,
    pub header: Vec<u8>, // first HEADER_BYTES
    pub fs_created: Option<DateTime<Utc>>,
    pub fs_modified: Option<DateTime<Utc>>,
    pub fs_accessed: Option<DateTime<Utc>>,
    pub sha256: Option<String>, // provided if already known
}

/// Extraction result status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionStatus {
    Supported,   // Format fully supported, metadata extracted
    Recognized,  // Format recognized but limited extraction
    Unsupported, // Format known but no extractor
    Corrupt,     // Format detected but parse failed
}

/// Outcome of a single extractor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionOutcome {
    pub status: ExtractionStatus,
    pub document: MetadataDocument,
}

/// Bytes to read for header-based identification (256 KiB).
pub const HEADER_BYTES: usize = 256 * 1024;

/// Open a file and read the header + filesystem metadata.
pub async fn open_file_input(
    path: &std::path::Path,
    mime: &str,
    sha256: Option<String>,
) -> anyhow::Result<FileInput> {
    use tokio::fs;
    let meta = fs::metadata(path).await?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());

    // Read header (bounded)
    let mut file = fs::File::open(path).await?;
    let mut header = vec![0u8; HEADER_BYTES.min(meta.len() as usize)];
    use tokio::io::AsyncReadExt;
    let _ = file.read_exact(&mut header).await; // best effort; short read is fine

    let fs_created = meta.created().ok().map(chrono::DateTime::<Utc>::from);
    let fs_modified = meta.modified().ok().map(chrono::DateTime::<Utc>::from);
    let fs_accessed = meta.accessed().ok().map(chrono::DateTime::<Utc>::from);

    Ok(FileInput {
        path: path.to_path_buf(),
        name,
        ext,
        mime: mime.to_string(),
        size: meta.len(),
        header,
        fs_created,
        fs_modified,
        fs_accessed,
        sha256,
    })
}

/// Build a FileInput from already-available data (for testing/optimization).
// Pinned API: one parameter per FileInput field, so tests can build inputs
// without touching the filesystem.
#[allow(clippy::too_many_arguments)]
pub fn file_input_from_parts(
    path: PathBuf,
    mime: String,
    size: u64,
    header: Vec<u8>,
    fs_created: Option<DateTime<Utc>>,
    fs_modified: Option<DateTime<Utc>>,
    fs_accessed: Option<DateTime<Utc>>,
    sha256: Option<String>,
) -> FileInput {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());
    FileInput {
        path,
        name,
        ext,
        mime,
        size,
        header,
        fs_created,
        fs_modified,
        fs_accessed,
        sha256,
    }
}
