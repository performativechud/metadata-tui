//! Image extractors: JPEG, TIFF, PNG, WebP, GIF, BMP, SVG, HEIC, AVIF, ICO
#![allow(clippy::field_reassign_with_default)]

use crate::extractor::MetadataExtractor;
use crate::model::{
    ExtractionOutcome, ExtractionStatus, FileInput, FormatFamily, FormatInfo, MetadataCategory,
    MetadataDocument, MetadataField, MetadataSource, MetadataValue, CONF_HIGH,
};
use exif::{Exif, Reader};
use std::io::Cursor;

fn add_exif_fields(doc: &mut MetadataDocument, exif: &Exif, source: MetadataSource) {
    for field in exif.fields() {
        let name = format!(
            "exif:{}",
            field.tag.to_string().to_lowercase().replace(' ', "_")
        );
        let value = match field.display_value().to_string() {
            s if s.chars().all(|c| c.is_ascii_digit()) => {
                if let Ok(i) = s.parse::<i64>() {
                    MetadataValue::Integer(i)
                } else {
                    MetadataValue::Text(s)
                }
            }
            s => MetadataValue::Text(s),
        };
        doc.fields.push(MetadataField::new(
            name,
            field.tag.to_string(),
            value,
            MetadataCategory::Camera,
            source,
            CONF_HIGH,
        ));
    }
}

pub struct JpegExtractor;
impl MetadataExtractor for JpegExtractor {
    fn id(&self) -> &str {
        "image:jpeg"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0xFF, 0xD8, 0xFF])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["jpg", "jpeg", "jpe", "jfif"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "JPEG".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        if let Ok(exif) = Reader::new().read_from_container(&mut Cursor::new(&_i.header)) {
            add_exif_fields(&mut doc, &exif, MetadataSource::Exif);
        }
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct TiffExtractor;
impl MetadataExtractor for TiffExtractor {
    fn id(&self) -> &str {
        "image:tiff"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x49, 0x49, 0x2A]) || h.starts_with(&[0x4D, 0x4D, 0x00, 0x2A])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["tiff", "tif"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "TIFF".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        if let Ok(exif) = Reader::new().read_from_container(&mut Cursor::new(&_i.header)) {
            add_exif_fields(&mut doc, &exif, MetadataSource::Exif);
        }
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct PngExtractor;
impl MetadataExtractor for PngExtractor {
    fn id(&self) -> &str {
        "image:png"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("png")
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "PNG".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct WebPExtractor;
impl MetadataExtractor for WebPExtractor {
    fn id(&self) -> &str {
        "image:webp"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.len() >= 12 && h.starts_with(b"RIFF") && &h[8..12] == b"WEBP"
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("webp")
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "WebP".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct GifExtractor;
impl MetadataExtractor for GifExtractor {
    fn id(&self) -> &str {
        "image:gif"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"GIF87a") || h.starts_with(b"GIF89a")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("gif")
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "GIF".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct BmpExtractor;
impl MetadataExtractor for BmpExtractor {
    fn id(&self) -> &str {
        "image:bmp"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"BM")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("bmp")
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "BMP".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct SvgExtractor;
impl MetadataExtractor for SvgExtractor {
    fn id(&self) -> &str {
        "image:svg"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        let s = String::from_utf8_lossy(&h[..h.len().min(1024)]);
        s.contains("<svg")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("svg")
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "SVG".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct HeicExtractor;
impl MetadataExtractor for HeicExtractor {
    fn id(&self) -> &str {
        "image:heic"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // ftyp + HEIF major brand; video/audio brands must not claim HEIC.
        h.get(4..8) == Some(b"ftyp".as_ref())
            && matches!(h.get(8..12), Some(b"heic" | b"heix" | b"mif1" | b"msf1"))
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["heic", "heif"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "HEIC".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct AvifExtractor;
impl MetadataExtractor for AvifExtractor {
    fn id(&self) -> &str {
        "image:avif"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // ftyp + AVIF major brand.
        h.get(4..8) == Some(b"ftyp".as_ref()) && matches!(h.get(8..12), Some(b"avif" | b"avis"))
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("avif")
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "AVIF".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

pub struct IcoExtractor;
impl MetadataExtractor for IcoExtractor {
    fn id(&self) -> &str {
        "image:ico"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Image]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x00, 0x00, 0x01, 0x00])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["ico", "icns"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, _i: &FileInput) -> ExtractionOutcome {
        let mut doc = MetadataDocument::default();
        doc.format = Some(FormatInfo {
            name: "ICO".into(),
            family: FormatFamily::Image,
            confidence: CONF_HIGH,
            signature_match: None,
            extension_mismatch: None,
        });
        ExtractionOutcome {
            status: ExtractionStatus::Supported,
            document: doc,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::file_input_from_parts;
    use std::path::PathBuf;

    #[test]
    fn test_extractors_basics() {
        let jpeg_header = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46];
        let input = file_input_from_parts(
            PathBuf::from("test.jpg"),
            "image/jpeg".into(),
            1024,
            jpeg_header,
            None,
            None,
            None,
            None,
        );
        let extractor = JpegExtractor;
        assert!(extractor.match_header(&input.header));
        let outcome = extractor.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        assert_eq!(outcome.document.format.unwrap().name, "JPEG");
    }

    #[test]
    fn test_png_basics() {
        let png_header = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        let input = file_input_from_parts(
            PathBuf::from("test.png"),
            "image/png".into(),
            1024,
            png_header,
            None,
            None,
            None,
            None,
        );
        let extractor = PngExtractor;
        assert!(extractor.match_header(&input.header));
        let outcome = extractor.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        assert_eq!(outcome.document.format.unwrap().name, "PNG");
    }
}
