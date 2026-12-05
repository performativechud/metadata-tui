//! File identification via magic bytes + extension cross-check
//!
//! Provides format detection with confidence scoring and extension/signature
//! mismatch reporting. Pure Rust, no external dependencies.

use crate::model::{Confidence, FormatFamily, FormatInfo, CONF_HIGH, CONF_LOW, CONF_MED};
use std::path::Path;

/// Signature entry for magic-byte identification.
struct Signature {
    name: &'static str,
    family: FormatFamily,
    offset: usize,
    bytes: &'static [u8],
    /// Confidence if matched at this offset (0.0-1.0)
    confidence: Confidence,
}

/// All known signatures, ordered by specificity (most specific first).
const SIGNATURES: &[Signature] = &[
    // Images
    Signature {
        name: "JPEG",
        family: FormatFamily::Image,
        offset: 0,
        bytes: &[0xFF, 0xD8, 0xFF],
        confidence: 0.98,
    },
    Signature {
        name: "PNG",
        family: FormatFamily::Image,
        offset: 0,
        bytes: &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A],
        confidence: 0.99,
    },
    Signature {
        name: "GIF",
        family: FormatFamily::Image,
        offset: 0,
        bytes: b"GIF87a",
        confidence: 0.99,
    },
    Signature {
        name: "GIF",
        family: FormatFamily::Image,
        offset: 0,
        bytes: b"GIF89a",
        confidence: 0.99,
    },
    Signature {
        name: "TIFF",
        family: FormatFamily::Image,
        offset: 0,
        bytes: &[0x49, 0x49, 0x2A, 0x00],
        confidence: 0.98,
    }, // little-endian
    Signature {
        name: "TIFF",
        family: FormatFamily::Image,
        offset: 0,
        bytes: &[0x4D, 0x4D, 0x00, 0x2A],
        confidence: 0.98,
    }, // big-endian
    Signature {
        name: "TIFF/BigTIFF",
        family: FormatFamily::Image,
        offset: 0,
        bytes: &[0x49, 0x49, 0x2B, 0x00],
        confidence: 0.95,
    }, // BigTIFF LE
    Signature {
        name: "TIFF/BigTIFF",
        family: FormatFamily::Image,
        offset: 0,
        bytes: &[0x4D, 0x4D, 0x00, 0x2B],
        confidence: 0.95,
    }, // BigTIFF BE
    Signature {
        name: "WebP",
        family: FormatFamily::Image,
        offset: 0,
        bytes: b"RIFF",
        confidence: 0.80,
    }, // RIFF + WEBP at offset 8
    Signature {
        name: "BMP",
        family: FormatFamily::Image,
        offset: 0,
        bytes: b"BM",
        confidence: 0.99,
    },
    Signature {
        name: "HEIC/HEIF",
        family: FormatFamily::Image,
        offset: 4,
        bytes: b"ftypheic",
        confidence: 0.95,
    },
    Signature {
        name: "HEIC/HEIF",
        family: FormatFamily::Image,
        offset: 4,
        bytes: b"ftypmif1",
        confidence: 0.95,
    },
    Signature {
        name: "AVIF",
        family: FormatFamily::Image,
        offset: 4,
        bytes: b"ftypavif",
        confidence: 0.95,
    },
    Signature {
        name: "ICO",
        family: FormatFamily::Image,
        offset: 0,
        bytes: &[0x00, 0x00, 0x01, 0x00],
        confidence: 0.90,
    },
    // Audio
    Signature {
        name: "MP3 (ID3)",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: b"ID3",
        confidence: 0.95,
    },
    Signature {
        name: "MP3 (no ID3)",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: &[0xFF, 0xFB],
        confidence: 0.70,
    }, // MPEG frame sync
    Signature {
        name: "MP3 (no ID3)",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: &[0xFF, 0xF3],
        confidence: 0.70,
    },
    Signature {
        name: "MP3 (no ID3)",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: &[0xFF, 0xF2],
        confidence: 0.70,
    },
    Signature {
        name: "FLAC",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: b"fLaC",
        confidence: 0.99,
    },
    Signature {
        name: "OGG",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: b"OggS",
        confidence: 0.99,
    },
    Signature {
        name: "WAV",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: b"RIFF",
        confidence: 0.80,
    }, // RIFF + WAVE at offset 8
    Signature {
        name: "AIFF",
        family: FormatFamily::Audio,
        offset: 0,
        bytes: b"FORM",
        confidence: 0.80,
    }, // FORM + AIFF at offset 8
    // Video / Containers
    Signature {
        name: "MP4/MOV",
        family: FormatFamily::Video,
        offset: 4,
        bytes: b"ftyp",
        confidence: 0.90,
    }, // ISO-BMFF family
    Signature {
        name: "MKV/WebM",
        family: FormatFamily::Video,
        offset: 0,
        bytes: &[0x1A, 0x45, 0xDF, 0xA3],
        confidence: 0.99,
    }, // EBML
    Signature {
        name: "AVI",
        family: FormatFamily::Video,
        offset: 0,
        bytes: b"RIFF",
        confidence: 0.80,
    }, // RIFF + AVI  at offset 8
    Signature {
        name: "3GP",
        family: FormatFamily::Video,
        offset: 4,
        bytes: b"ftyp3gp",
        confidence: 0.95,
    },
    Signature {
        name: "FLV",
        family: FormatFamily::Video,
        offset: 0,
        bytes: b"FLV",
        confidence: 0.95,
    },
    // Documents
    Signature {
        name: "PDF",
        family: FormatFamily::Document,
        offset: 0,
        bytes: b"%PDF-",
        confidence: 0.99,
    },
    Signature {
        name: "RTF",
        family: FormatFamily::Document,
        offset: 0,
        bytes: b"{\\rtf",
        confidence: 0.95,
    },
    // Archives
    Signature {
        name: "ZIP",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: &[0x50, 0x4B, 0x03, 0x04],
        confidence: 0.95,
    }, // local file header
    Signature {
        name: "ZIP (central dir)",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: &[0x50, 0x4B, 0x05, 0x06],
        confidence: 0.90,
    }, // end of central dir
    Signature {
        name: "ZIP (zip64)",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: &[0x50, 0x4B, 0x07, 0x08],
        confidence: 0.90,
    }, // zip64 end
    Signature {
        name: "GZIP",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: &[0x1F, 0x8B],
        confidence: 0.99,
    },
    Signature {
        name: "BZIP2",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: b"BZh",
        confidence: 0.99,
    },
    Signature {
        name: "XZ",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: &[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00],
        confidence: 0.99,
    },
    Signature {
        name: "7Z",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: &[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C],
        confidence: 0.99,
    },
    Signature {
        name: "RAR",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: b"Rar!\x1A\x07\x00",
        confidence: 0.99,
    }, // RAR 5.x
    Signature {
        name: "RAR (legacy)",
        family: FormatFamily::Archive,
        offset: 0,
        bytes: b"Rar!\x1A\x07",
        confidence: 0.95,
    }, // RAR 4.x
    // Executables
    Signature {
        name: "ELF",
        family: FormatFamily::Executable,
        offset: 0,
        bytes: &[0x7F, 0x45, 0x4C, 0x46],
        confidence: 0.99,
    },
    Signature {
        name: "PE (exe/dll)",
        family: FormatFamily::Executable,
        offset: 0,
        bytes: b"MZ",
        confidence: 0.90,
    }, // DOS header; PE sig at offset in header
    Signature {
        name: "Mach-O 64",
        family: FormatFamily::Executable,
        offset: 0,
        bytes: &[0xCF, 0xFA, 0xED, 0xFE],
        confidence: 0.99,
    }, // MH_MAGIC_64
    Signature {
        name: "Mach-O 32",
        family: FormatFamily::Executable,
        offset: 0,
        bytes: &[0xCE, 0xFA, 0xED, 0xFE],
        confidence: 0.99,
    }, // MH_MAGIC
    Signature {
        name: "Mach-O Fat",
        family: FormatFamily::Executable,
        offset: 0,
        bytes: &[0xCA, 0xFE, 0xBA, 0xBE],
        confidence: 0.99,
    }, // FAT_MAGIC
    // Fonts
    Signature {
        name: "TTF",
        family: FormatFamily::Font,
        offset: 0,
        bytes: &[0x00, 0x01, 0x00, 0x00],
        confidence: 0.90,
    }, // TrueType version 1.0
    Signature {
        name: "OTF",
        family: FormatFamily::Font,
        offset: 0,
        bytes: b"OTTO",
        confidence: 0.95,
    }, // CFF/OpenType
    Signature {
        name: "WOFF",
        family: FormatFamily::Font,
        offset: 0,
        bytes: b"wOFF",
        confidence: 0.99,
    },
    Signature {
        name: "WOFF2",
        family: FormatFamily::Font,
        offset: 0,
        bytes: b"wOF2",
        confidence: 0.99,
    },
    // Databases
    Signature {
        name: "SQLite",
        family: FormatFamily::Database,
        offset: 0,
        bytes: b"SQLite format 3\x00",
        confidence: 0.99,
    },
    // Text-based (no reliable magic; handled by extension)
];

/// Extension hints for formats without reliable magic bytes.
/// (extension, family, name, confidence)
const EXTENSION_HINTS: &[(&str, FormatFamily, &str, Confidence)] = &[
    ("tar", FormatFamily::Archive, "TAR", CONF_MED),
    ("gz", FormatFamily::Archive, "GZIP", CONF_HIGH),
    ("bz2", FormatFamily::Archive, "BZIP2", CONF_HIGH),
    ("xz", FormatFamily::Archive, "XZ", CONF_HIGH),
    ("lzma", FormatFamily::Archive, "LZMA", CONF_MED),
    ("7z", FormatFamily::Archive, "7Z", CONF_HIGH),
    ("rar", FormatFamily::Archive, "RAR", CONF_HIGH),
    ("docx", FormatFamily::Document, "DOCX", CONF_HIGH),
    ("xlsx", FormatFamily::Document, "XLSX", CONF_HIGH),
    ("pptx", FormatFamily::Document, "PPTX", CONF_HIGH),
    ("odt", FormatFamily::Document, "ODT", CONF_HIGH),
    ("ods", FormatFamily::Document, "ODS", CONF_HIGH),
    ("odp", FormatFamily::Document, "ODP", CONF_HIGH),
    ("rtf", FormatFamily::Document, "RTF", CONF_HIGH),
    ("ttf", FormatFamily::Font, "TTF", CONF_HIGH),
    ("otf", FormatFamily::Font, "OTF", CONF_HIGH),
    ("woff", FormatFamily::Font, "WOFF", CONF_HIGH),
    ("woff2", FormatFamily::Font, "WOFF2", CONF_HIGH),
    ("db", FormatFamily::Database, "SQLite", CONF_MED),
    ("sqlite", FormatFamily::Database, "SQLite", CONF_HIGH),
    ("sqlite3", FormatFamily::Database, "SQLite", CONF_HIGH),
    ("json", FormatFamily::Text, "JSON", CONF_MED),
    ("xml", FormatFamily::Text, "XML", CONF_MED),
    ("yaml", FormatFamily::Text, "YAML", CONF_MED),
    ("yml", FormatFamily::Text, "YAML", CONF_MED),
    ("toml", FormatFamily::Text, "TOML", CONF_MED),
    ("csv", FormatFamily::Text, "CSV", CONF_MED),
    ("md", FormatFamily::Text, "Markdown", CONF_MED),
    ("txt", FormatFamily::Text, "Text", CONF_LOW),
    ("log", FormatFamily::Text, "Log", CONF_LOW),
];

/// Additional signature checks that need context (e.g., RIFF sub-types).
fn check_riff_subtype(header: &[u8]) -> Option<(&'static str, FormatFamily, Confidence)> {
    if header.len() < 12 || &header[0..4] != b"RIFF" {
        return None;
    }
    // RIFF type at offset 8
    let riff_type = &header[8..12];
    match riff_type {
        b"WEBP" => Some(("WebP", FormatFamily::Image, 0.98)),
        b"WAVE" => Some(("WAV", FormatFamily::Audio, 0.98)),
        b"AVI " => Some(("AVI", FormatFamily::Video, 0.95)),
        _ => None,
    }
}

fn check_form_subtype(header: &[u8]) -> Option<(&'static str, FormatFamily, Confidence)> {
    if header.len() < 12 || &header[0..4] != b"FORM" {
        return None;
    }
    let form_type = &header[8..12];
    if form_type == b"AIFF" {
        Some(("AIFF", FormatFamily::Audio, 0.98))
    } else {
        None
    }
}

fn check_iso_bmff(header: &[u8]) -> Option<(&'static str, FormatFamily, Confidence)> {
    // ISO Base Media File Format: 'ftyp' at offset 4
    if header.len() < 12 || &header[4..8] != b"ftyp" {
        return None;
    }
    let major_brand = &header[8..12];
    match major_brand {
        b"isom" | b"iso2" | b"avc1" | b"mp41" | b"mp42" => Some(("MP4", FormatFamily::Video, 0.95)),
        b"qt  " => Some(("MOV", FormatFamily::Video, 0.95)),
        b"3gp4" | b"3gp5" | b"3gp6" | b"3gp7" => Some(("3GP", FormatFamily::Video, 0.95)),
        b"heic" | b"heix" | b"mif1" | b"msf1" => Some(("HEIC/HEIF", FormatFamily::Image, 0.95)),
        b"avif" => Some(("AVIF", FormatFamily::Image, 0.95)),
        _ => Some(("ISO-BMFF", FormatFamily::Video, 0.70)),
    }
}

fn check_macho_fat(header: &[u8]) -> Option<(&'static str, FormatFamily, Confidence)> {
    if header.len() >= 4 && header[0..4] == [0xCA, 0xFE, 0xBA, 0xBE] {
        Some(("Mach-O Fat/Universal", FormatFamily::Executable, 0.99))
    } else {
        None
    }
}

fn check_pe(header: &[u8]) -> Option<(&'static str, FormatFamily, Confidence)> {
    if header.len() < 0x40 || &header[0..2] != b"MZ" {
        return None;
    }
    // PE signature offset at 0x3C
    let pe_offset =
        u32::from_le_bytes([header[0x3C], header[0x3D], header[0x3E], header[0x3F]]) as usize;
    if header.len() >= pe_offset + 4 && &header[pe_offset..pe_offset + 4] == b"PE\x00\x00" {
        Some(("PE (exe/dll)", FormatFamily::Executable, 0.98))
    } else {
        Some(("MZ (DOS exe)", FormatFamily::Executable, 0.60))
    }
}

/// Identify file format from header bytes and extension.
/// Returns FormatInfo with confidence and any extension mismatch.
pub fn identify(header: &[u8], ext: Option<&str>) -> FormatInfo {
    // First, check contextual signatures that need more structure
    if let Some((name, family, conf)) = check_riff_subtype(header) {
        return finish(name, family, conf, header, 12, ext);
    }
    if let Some((name, family, conf)) = check_form_subtype(header) {
        return finish(name, family, conf, header, 12, ext);
    }
    if let Some((name, family, conf)) = check_iso_bmff(header) {
        return finish(name, family, conf, header, 12, ext);
    }
    if let Some((name, family, conf)) = check_macho_fat(header) {
        return finish(name, family, conf, header, 4, ext);
    }
    if let Some((name, family, conf)) = check_pe(header) {
        let hex_len = pe_sig_offset(header).unwrap_or(0x40).min(header.len());
        return finish(name, family, conf, header, hex_len, ext);
    }

    // Check static signatures
    for sig in SIGNATURES {
        if header.len() >= sig.offset + sig.bytes.len()
            && &header[sig.offset..sig.offset + sig.bytes.len()] == sig.bytes
        {
            return finish(
                sig.name,
                sig.family,
                sig.confidence,
                header,
                (sig.offset + sig.bytes.len()).min(header.len()),
                ext,
            );
        }
    }

    // Fallback to extension hint (boost confidence when content confirms text)
    if let Some(ext_str) = ext {
        for (hint_ext, family, name, conf) in EXTENSION_HINTS {
            if ext_str.eq_ignore_ascii_case(hint_ext) {
                let mut confidence = *conf;
                if *family == FormatFamily::Text && is_likely_text(header) {
                    confidence = confidence.max(0.80);
                }
                return FormatInfo {
                    name: name.to_string(),
                    family: *family,
                    confidence,
                    signature_match: None,
                    extension_mismatch: None,
                };
            }
        }
    }

    // Unknown - try to detect if text
    let family = if is_likely_text(header) {
        FormatFamily::Text
    } else {
        FormatFamily::Unknown
    };
    FormatInfo {
        name: "Unknown".to_string(),
        family,
        confidence: 0.10,
        signature_match: Some(hex_bytes(header, header.len().min(16))),
        extension_mismatch: None,
    }
}

fn finish(
    name: &str,
    family: FormatFamily,
    confidence: Confidence,
    header: &[u8],
    hex_len: usize,
    ext: Option<&str>,
) -> FormatInfo {
    let info = FormatInfo {
        name: name.to_string(),
        family,
        confidence,
        signature_match: Some(hex_bytes(header, hex_len)),
        extension_mismatch: None,
    };
    FormatInfo {
        extension_mismatch: check_mismatch(ext, &info),
        ..info
    }
}

fn pe_sig_offset(header: &[u8]) -> Option<usize> {
    if header.len() >= 0x40 {
        let off =
            u32::from_le_bytes([header[0x3C], header[0x3D], header[0x3E], header[0x3F]]) as usize;
        if off + 4 <= header.len() && &header[off..off + 4] == b"PE\x00\x00" {
            return Some(off + 4);
        }
    }
    None
}

fn hex_bytes(bytes: &[u8], n: usize) -> String {
    let n = n.min(bytes.len());
    hex::encode(&bytes[..n])
}

fn check_mismatch(ext: Option<&str>, detected: &FormatInfo) -> Option<String> {
    let ext = ext?.to_lowercase();
    // Family-level mismatch (highest value)
    if let Some(expected_family) = expected_family_for_extension(&ext) {
        if expected_family != detected.family {
            return Some(format!(
                "Extension '{}' suggests {:?} but signature indicates {:?}",
                ext, expected_family, detected.family
            ));
        }
    }
    // Within the same family, name-level mismatch
    if let (Some(expected_name), Some(detected_name)) =
        (ext_canon_name(&ext), canon_detected(&detected.name))
    {
        if expected_name != detected_name {
            return Some(format!(
                "Extension '{}' suggests {} but signature indicates {}",
                ext, expected_name, detected_name
            ));
        }
    }
    None
}

/// Canonical key for an extension-suggested format (None when not specific).
fn ext_canon_name(ext: &str) -> Option<&'static str> {
    for (hint_ext, _, name, _) in EXTENSION_HINTS {
        if ext == *hint_ext {
            return canon_detected(name);
        }
    }
    match ext {
        "jpg" | "jpeg" | "jpe" | "jfif" => Some("JPEG"),
        "png" => Some("PNG"),
        "webp" => Some("WEBP"),
        "gif" => Some("GIF"),
        "bmp" => Some("BMP"),
        "heic" | "heif" => Some("HEIC"),
        "avif" => Some("AVIF"),
        "ico" | "icns" => Some("ICO"),
        "mp3" | "mp2" | "mpa" => Some("MP3"),
        "flac" => Some("FLAC"),
        "ogg" | "oga" | "opus" | "spx" => Some("OGG"),
        "wav" | "wave" => Some("WAV"),
        "aiff" | "aif" => Some("AIFF"),
        "mp4" | "m4v" | "mov" | "qt" | "m4a" | "aac" | "3gp" | "3g2" => Some("BMFF"),
        "mkv" | "mka" | "webm" => Some("EBML"),
        "avi" => Some("AVI"),
        "flv" => Some("FLV"),
        "pdf" => Some("PDF"),
        "zip" => Some("ZIP"),
        "tar" | "tgz" => Some("TAR"),
        "gz" => Some("GZIP"),
        "bz2" => Some("BZIP2"),
        "xz" | "lzma" => Some("XZ"),
        "7z" => Some("7Z"),
        "rar" => Some("RAR"),
        "exe" | "dll" | "sys" => Some("PE"),
        "so" | "elf" => Some("ELF"),
        "dylib" | "bundle" => Some("MACHO"),
        "ttf" => Some("TTF"),
        "otf" => Some("OTF"),
        "woff" | "woff2" => Some("WOFF"),
        _ => None,
    }
}

/// Canonical key for a detected format name (None when not specific enough).
fn canon_detected(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_uppercase();
    if n.contains("JPEG") {
        Some("JPEG")
    } else if n.contains("PNG") {
        Some("PNG")
    } else if n.contains("WEBP") {
        Some("WEBP")
    } else if n.contains("GIF") {
        Some("GIF")
    } else if n.contains("BMP") {
        Some("BMP")
    } else if n.contains("HEIC") || n.contains("HEIF") {
        Some("HEIC")
    } else if n.contains("AVIF") {
        Some("AVIF")
    } else if n.contains("ICO") {
        Some("ICO")
    } else if n.contains("MP3") {
        Some("MP3")
    } else if n.contains("FLAC") {
        Some("FLAC")
    } else if n.contains("OGG") {
        Some("OGG")
    } else if n.contains("WAV") {
        Some("WAV")
    } else if n.contains("AIFF") {
        Some("AIFF")
    } else if n.contains("MP4") || n.contains("MOV") || n.contains("3GP") || n.contains("BMFF") {
        Some("BMFF")
    } else if n.contains("MKV") || n.contains("WEBM") {
        Some("EBML")
    } else if n.contains("AVI") {
        Some("AVI")
    } else if n.contains("FLV") {
        Some("FLV")
    } else if n.contains("PDF") {
        Some("PDF")
    } else if n.contains("ZIP") {
        Some("ZIP")
    } else if n.contains("TAR") {
        Some("TAR")
    } else if n.contains("GZIP") {
        Some("GZIP")
    } else if n.contains("BZIP") {
        Some("BZIP2")
    } else if n.contains("XZ") || n.contains("LZMA") {
        Some("XZ")
    } else if n.contains("7Z") {
        Some("7Z")
    } else if n.contains("RAR") {
        Some("RAR")
    } else if n.contains("PE") || n.contains("MZ") {
        Some("PE")
    } else if n.contains("ELF") {
        Some("ELF")
    } else if n.contains("MACH") {
        Some("MACHO")
    } else if n.contains("TTF") || n.contains("TRUETYPE") {
        Some("TTF")
    } else if n.contains("OTF") {
        Some("OTF")
    } else if n.contains("WOFF") {
        Some("WOFF")
    } else if n.contains("DOCX") {
        Some("DOCX")
    } else if n.contains("XLSX") {
        Some("XLSX")
    } else if n.contains("PPTX") {
        Some("PPTX")
    } else if n.contains("RTF") {
        Some("RTF")
    } else if n.contains("SQLITE") {
        Some("SQLITE")
    } else {
        None
    }
}

fn expected_family_for_extension(ext: &str) -> Option<FormatFamily> {
    for (hint_ext, family, _, _) in EXTENSION_HINTS {
        if ext == *hint_ext {
            return Some(*family);
        }
    }
    match ext {
        "jpg" | "jpeg" | "jpe" | "jfif" | "tiff" | "tif" | "png" | "webp" | "gif" | "bmp"
        | "heic" | "heif" | "avif" | "ico" => Some(FormatFamily::Image),
        "mp3" | "flac" | "ogg" | "oga" | "opus" | "wav" | "aiff" | "aif" | "m4a" | "aac" => {
            Some(FormatFamily::Audio)
        }
        "mp4" | "mov" | "m4v" | "mkv" | "webm" | "avi" | "flv" | "3gp" | "3g2" => {
            Some(FormatFamily::Video)
        }
        "pdf" => Some(FormatFamily::Document),
        "zip" => Some(FormatFamily::Archive),
        "exe" | "dll" | "so" => Some(FormatFamily::Executable),
        _ => None,
    }
}

fn is_likely_text(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    // Check first 512 bytes for valid UTF-8 and printable ratio
    let sample = &bytes[..bytes.len().min(512)];
    let valid_utf8 = std::str::from_utf8(sample).is_ok();
    if !valid_utf8 {
        return false;
    }
    let printable = sample
        .iter()
        .filter(|&&b| b.is_ascii_graphic() || b == b'\n' || b == b'\r' || b == b'\t' || b == b' ')
        .count();
    (printable as f32 / sample.len() as f32) > 0.85
}

/// Convenience: identify from path (reads header + extension).
pub async fn identify_path(path: &Path) -> anyhow::Result<FormatInfo> {
    use tokio::fs;
    let mut file = fs::File::open(path).await?;
    let mut header = vec![0u8; super::model::HEADER_BYTES];
    use tokio::io::AsyncReadExt;
    let _ = file.read_exact(&mut header).await;
    let ext = path.extension().and_then(|e| e.to_str());
    Ok(identify(&header, ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jpeg() {
        let header = [0xFF, 0xD8, 0xFF, 0xE0];
        let info = identify(&header, Some("jpg"));
        assert_eq!(info.name, "JPEG");
        assert_eq!(info.family, FormatFamily::Image);
        assert!(info.confidence > 0.9);
        assert!(info.extension_mismatch.is_none());
    }

    #[test]
    fn test_jpeg_wrong_ext() {
        let header = [0xFF, 0xD8, 0xFF, 0xE0];
        let info = identify(&header, Some("png"));
        assert!(info.extension_mismatch.is_some());
    }

    #[test]
    fn test_png() {
        let header = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        let info = identify(&header, Some("png"));
        assert_eq!(info.name, "PNG");
        assert_eq!(info.family, FormatFamily::Image);
    }

    #[test]
    fn test_mp4() {
        let mut header = vec![0u8; 12];
        header[4..8].copy_from_slice(b"ftyp");
        header[8..12].copy_from_slice(b"isom");
        let info = identify(&header, Some("mp4"));
        assert_eq!(info.name, "MP4");
        assert_eq!(info.family, FormatFamily::Video);
    }

    #[test]
    fn test_pdf() {
        let header = b"%PDF-1.7";
        let info = identify(header, Some("pdf"));
        assert_eq!(info.name, "PDF");
        assert_eq!(info.family, FormatFamily::Document);
    }

    #[test]
    fn test_zip_vs_docx() {
        let header = [0x50, 0x4B, 0x03, 0x04];
        let info = identify(&header, Some("docx"));
        assert_eq!(info.name, "ZIP"); // signature says ZIP; docx is ZIP-based
        assert_eq!(info.family, FormatFamily::Archive); // generic ZIP
                                                        // mismatch should be noted since ext suggests Document
        assert!(info.extension_mismatch.is_some());
    }

    #[test]
    fn test_text_detection() {
        let header = b"Hello, world!\nThis is a text file.\n";
        let info = identify(header, Some("txt"));
        assert_eq!(info.family, FormatFamily::Text);
        assert!(info.confidence > 0.5);
    }

    #[test]
    fn test_elf() {
        let header = [0x7F, 0x45, 0x4C, 0x46];
        let info = identify(&header, Some("so"));
        assert_eq!(info.name, "ELF");
        assert_eq!(info.family, FormatFamily::Executable);
    }

    #[test]
    fn test_gzip() {
        let header = [0x1F, 0x8B];
        let info = identify(&header, Some("gz"));
        assert_eq!(info.name, "GZIP");
    }

    #[test]
    fn test_riff_webp() {
        let mut h = vec![0u8; 12];
        h[0..4].copy_from_slice(b"RIFF");
        h[8..12].copy_from_slice(b"WEBP");
        let info = identify(&h, Some("webp"));
        assert_eq!(info.name, "WebP");
    }
}
