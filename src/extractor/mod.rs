//! Extractor trait, registry, and baseline generic extractor

use crate::model::{
    Diagnostic, DiagnosticLevel, ExtractionOutcome, ExtractionStatus, FileInput, FormatFamily,
    MetadataDocument,
};
use std::sync::Arc;

/// Trait for format-specific metadata extractors.
///
/// All methods must be fast and non-blocking; expensive I/O should be done
/// via the FileInput.path if needed (bounded).
pub trait MetadataExtractor: Send + Sync {
    /// Unique identifier (e.g., "image:jpeg", "audio:mp3").
    fn id(&self) -> &str;

    /// Format families this extractor handles.
    fn families(&self) -> &'static [FormatFamily];

    /// Cheap signature check on header bytes (first N bytes).
    /// Return true if this extractor might apply.
    fn match_header(&self, header: &[u8]) -> bool;

    /// Optional extension hint (for text-like formats without magic bytes).
    fn match_extension(&self, _ext: &str) -> bool {
        false
    }

    /// Extract metadata from the file.
    /// Never returns Err; use ExtractionOutcome.status and diagnostics.
    fn extract(&self, input: &FileInput) -> ExtractionOutcome;
}

/// Static registry of all extractors.
/// Returns shared instances (Arc) for reuse.
pub fn registry() -> Vec<Arc<dyn MetadataExtractor>> {
    vec![
        // Image extractors (ordered by specificity)
        Arc::new(image::JpegExtractor),
        Arc::new(image::TiffExtractor),
        Arc::new(image::PngExtractor),
        Arc::new(image::WebPExtractor),
        Arc::new(image::GifExtractor),
        Arc::new(image::BmpExtractor),
        Arc::new(image::SvgExtractor),
        Arc::new(image::HeicExtractor),
        Arc::new(image::AvifExtractor),
        Arc::new(image::IcoExtractor),
        // Audio extractors
        Arc::new(audio::Mp3Extractor),
        Arc::new(audio::FlacExtractor),
        Arc::new(audio::OggExtractor),
        Arc::new(audio::WavExtractor),
        Arc::new(audio::AiffExtractor),
        Arc::new(audio::M4aExtractor),
        // Video / container extractors
        Arc::new(video::Mp4Extractor),
        Arc::new(video::MovExtractor),
        Arc::new(video::MkvExtractor),
        Arc::new(video::WebmExtractor),
        Arc::new(video::AviExtractor),
        Arc::new(video::FlvExtractor),
        // Document extractors
        Arc::new(document::PdfExtractor),
        Arc::new(document::OoxmlExtractor),
        Arc::new(document::OdfExtractor),
        Arc::new(document::RtfExtractor),
        // Archive extractors
        Arc::new(archive::ZipExtractor),
        Arc::new(archive::TarExtractor),
        Arc::new(archive::GzipExtractor),
        Arc::new(archive::Bzip2Extractor),
        Arc::new(archive::XzExtractor),
        Arc::new(archive::SevenZipExtractor),
        Arc::new(archive::RarExtractor),
        // Executable extractors
        Arc::new(binary::ElfExtractor),
        Arc::new(binary::PeExtractor),
        Arc::new(binary::MachoExtractor),
        // Font extractors
        Arc::new(font::TtfExtractor),
        Arc::new(font::OtfExtractor),
        Arc::new(font::WoffExtractor),
        // Generic fallback (always last)
        Arc::new(generic::GenericExtractor),
    ]
}

/// True when any registered extractor claims this extension.
/// Used by CLI directory scans to skip unrelated files.
pub fn is_known_extension(ext: &str) -> bool {
    registry().iter().any(|e| e.match_extension(ext))
}

/// Run all matching extractors and merge results into one document.
pub fn extract_all(input: &FileInput) -> MetadataDocument {
    let mut doc = MetadataDocument::default();
    let mut any_supported = false;
    let mut any_recognized = false;

    for extractor in registry() {
        // Quick filter by header
        if !extractor.match_header(&input.header) {
            // Try extension fallback
            if let Some(ext) = &input.ext {
                if !extractor.match_extension(ext) {
                    continue;
                }
            } else {
                continue;
            }
        }

        let outcome = extractor.extract(input);
        match outcome.status {
            ExtractionStatus::Supported => any_supported = true,
            ExtractionStatus::Recognized => any_recognized = true,
            ExtractionStatus::Corrupt => {
                doc.diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Error,
                    source: extractor.id().to_string(),
                    message: format!("Corrupt or unparseable {}", extractor.id()),
                });
            }
            ExtractionStatus::Unsupported => {}
        }
        doc.merge(outcome.document);
    }

    // Generic baseline always runs; report when nothing format-specific matched.
    if !any_supported && !any_recognized {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Info,
            source: "registry".to_string(),
            message: "No format-specific metadata; only generic file info available".to_string(),
        });
    }

    doc
}

// Re-export submodules
pub mod archive;
pub mod audio;
pub mod binary;
pub mod document;
pub mod font;
pub mod generic;
pub mod image;
pub mod video;
