//! Font extractors: TTF, OTF, WOFF/WOFF2
//!
//! Real implementations: SFNT name table parsing, version, tables, WOFF/WOFF2 containers.
//! Bounds-checked safe slice access on all raw font bytes.

use crate::extractor::MetadataExtractor;
use crate::model::{
    Diagnostic, DiagnosticLevel, ExtractionOutcome, ExtractionStatus, FileInput, FormatFamily,
    FormatInfo, MetadataCategory, MetadataDocument, MetadataField, MetadataSource, MetadataValue,
    CONF_HIGH,
};
use anyhow::Result;
use hex;

fn parse_sfnt(data: &[u8]) -> Result<(MetadataDocument, Vec<(String, u32)>)> {
    let mut doc = MetadataDocument::default();
    if data.len() < 12 {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            source: "font:sfnt".to_string(),
            message: "Truncated SFNT header (less than 12 bytes)".to_string(),
        });
        return Ok((doc, Vec::new()));
    }

    let sfnt_version = &data[0..4];
    let version_str = match sfnt_version {
        b"\x00\x01\x00\x00" => "TrueType (v1.0)",
        b"true" => "TrueType (apple)",
        b"OTTO" => "OpenType (CFF)",
        _ => "Unknown SFNT",
    };

    let num_tables = u16::from_be_bytes([data[4], data[5]]) as usize;

    doc.fields.push(MetadataField::new(
        "font:sfnt_version",
        "SFNT Version",
        MetadataValue::Text(version_str.to_string()),
        MetadataCategory::Font,
        MetadataSource::Sfnt,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "font:num_tables",
        "Table Count",
        MetadataValue::Integer(num_tables as i64),
        MetadataCategory::Font,
        MetadataSource::Sfnt,
        CONF_HIGH,
    ));

    // Walk table directory starting at offset 12 (each entry is 16 bytes: tag 4, checkSum 4, offset 4, length 4)
    let mut tables = Vec::new();
    let mut table_tags = Vec::new();
    let mut name_table_info: Option<(u32, u32)> = None; // (offset, length)
    let mut has_glyf = false;
    let mut has_cff = false;

    let mut offset = 12;
    for _ in 0..num_tables {
        if offset + 16 > data.len() {
            doc.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                source: "font:sfnt".to_string(),
                message: "Truncated table directory".to_string(),
            });
            break;
        }
        let tag_bytes = &data[offset..offset + 4];
        let _check_sum = u32::from_be_bytes([
            data[offset + 4],
            data[offset + 5],
            data[offset + 6],
            data[offset + 7],
        ]);
        let table_offset = u32::from_be_bytes([
            data[offset + 8],
            data[offset + 9],
            data[offset + 10],
            data[offset + 11],
        ]);
        let table_length = u32::from_be_bytes([
            data[offset + 12],
            data[offset + 13],
            data[offset + 14],
            data[offset + 15],
        ]);

        if let Ok(tag_str) = std::str::from_utf8(tag_bytes) {
            if table_tags.len() < 32 {
                table_tags.push(tag_str.to_string());
            }
            if tag_str == "name" {
                name_table_info = Some((table_offset, table_length));
            } else if tag_str == "glyf" {
                has_glyf = true;
            } else if tag_str == "CFF " || tag_str == "CFF2" {
                has_cff = true;
            }
        }
        tables.push((String::from_utf8_lossy(tag_bytes).to_string(), table_length));
        offset += 16;
    }

    if !table_tags.is_empty() {
        doc.fields.push(MetadataField::new(
            "font:tables",
            "Table Directory (capped 32)",
            MetadataValue::Array(table_tags.into_iter().map(MetadataValue::Text).collect()),
            MetadataCategory::Font,
            MetadataSource::Sfnt,
            CONF_HIGH,
        ));
    }

    let format_marker = if has_glyf {
        "TrueType (glyf present)"
    } else if has_cff {
        "PostScript CFF (CFF present)"
    } else {
        "SFNT Container"
    };
    doc.fields.push(MetadataField::new(
        "font:format_marker",
        "Font Format Marker",
        MetadataValue::Text(format_marker.to_string()),
        MetadataCategory::Font,
        MetadataSource::Sfnt,
        CONF_HIGH,
    ));

    // Parse 'name' table if present
    if let Some((name_off, name_len)) = name_table_info {
        let name_off_usize = name_off as usize;
        let name_len_usize = name_len as usize;
        if name_off_usize + name_len_usize <= data.len() {
            let name_data = &data[name_off_usize..name_off_usize + name_len_usize];
            parse_name_table(name_data, &mut doc);
        }
    }

    Ok((doc, tables))
}

fn parse_name_table(name_data: &[u8], doc: &mut MetadataDocument) {
    // Name table header: format (u16), count (u16), stringOffset (u16)
    if name_data.len() < 6 {
        return;
    }
    let count = u16::from_be_bytes([name_data[2], name_data[3]]) as usize;
    let string_offset = u16::from_be_bytes([name_data[4], name_data[5]]) as usize;

    let mut family_name: Option<String> = None;
    let mut subfamily_name: Option<String> = None;
    let mut designer: Option<String> = None;
    let mut license: Option<String> = None;

    let record_size = 12;
    let header_size = 6;

    for i in 0..count {
        let rec_off = header_size + i * record_size;
        if rec_off + record_size > name_data.len() {
            break;
        }
        let platform_id = u16::from_be_bytes([name_data[rec_off], name_data[rec_off + 1]]);
        let encoding_id = u16::from_be_bytes([name_data[rec_off + 2], name_data[rec_off + 3]]);
        let language_id = u16::from_be_bytes([name_data[rec_off + 4], name_data[rec_off + 5]]);
        let name_id = u16::from_be_bytes([name_data[rec_off + 6], name_data[rec_off + 7]]);
        let length = u16::from_be_bytes([name_data[rec_off + 8], name_data[rec_off + 9]]) as usize;
        let offset =
            u16::from_be_bytes([name_data[rec_off + 10], name_data[rec_off + 11]]) as usize;

        let str_start = string_offset + offset;
        if str_start + length <= name_data.len() {
            let raw_str_bytes = &name_data[str_start..str_start + length];
            let parsed_str =
                decode_font_string(platform_id, encoding_id, language_id, raw_str_bytes);

            if !parsed_str.is_empty() {
                // Prefer en-US (language_id == 0x0409) or platform 3 (Windows) / 1 (Mac)
                let is_preferred = language_id == 0x0409 || platform_id == 3;

                match name_id {
                    1 => {
                        if family_name.is_none() || is_preferred {
                            family_name = Some(parsed_str);
                        }
                    }
                    2 => {
                        if subfamily_name.is_none() || is_preferred {
                            subfamily_name = Some(parsed_str);
                        }
                    }
                    9 => {
                        if designer.is_none() || is_preferred {
                            designer = Some(parsed_str);
                        }
                    }
                    13 if (license.is_none() || is_preferred) => {
                        license = Some(parsed_str);
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(f) = family_name {
        doc.fields.push(MetadataField::new(
            "font:family",
            "Font Family",
            MetadataValue::Text(f),
            MetadataCategory::Font,
            MetadataSource::Sfnt,
            CONF_HIGH,
        ));
    }
    if let Some(s) = subfamily_name {
        doc.fields.push(MetadataField::new(
            "font:subfamily",
            "Font Subfamily",
            MetadataValue::Text(s),
            MetadataCategory::Font,
            MetadataSource::Sfnt,
            CONF_HIGH,
        ));
    }
    if let Some(d) = designer {
        doc.fields.push(MetadataField::new(
            "font:designer",
            "Designer",
            MetadataValue::Text(d),
            MetadataCategory::Font,
            MetadataSource::Sfnt,
            CONF_HIGH,
        ));
    }
    if let Some(l) = license {
        doc.fields.push(MetadataField::new(
            "font:license",
            "License",
            MetadataValue::Text(l),
            MetadataCategory::Font,
            MetadataSource::Sfnt,
            CONF_HIGH,
        ));
    }
}

fn decode_font_string(
    platform_id: u16,
    _encoding_id: u16,
    _language_id: u16,
    bytes: &[u8],
) -> String {
    // Platform 3 (Windows) or Platform 0 (Unicode) are typically UTF-16BE
    if platform_id == 3 || platform_id == 0 {
        let u16s: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]))
            .collect();
        String::from_utf16(&u16s).unwrap_or_else(|_| String::from_utf8_lossy(bytes).to_string())
    } else {
        // Platform 1 (Mac) is usually MacRoman or ASCII/UTF-8
        String::from_utf8_lossy(bytes).to_string()
    }
}

fn read_woff(data: &[u8]) -> Result<MetadataDocument> {
    let mut doc = MetadataDocument::default();
    if data.len() < 44 {
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            source: "font:woff".to_string(),
            message: "Truncated WOFF header".to_string(),
        });
        return Ok(doc);
    }

    let signature = &data[0..4];
    let flavor = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    let length = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);
    let num_tables = u16::from_be_bytes([data[12], data[13]]) as usize;

    let flavor_str = match flavor {
        0x00010000 | 0x74727565 => "TrueType",
        0x4F54544F => "OpenType (CFF)",
        _ => "Unknown Flavor",
    };

    let woff_version_name = if signature == b"wOFF" {
        doc.format = Some(FormatInfo {
            name: "WOFF".to_string(),
            family: FormatFamily::Font,
            confidence: CONF_HIGH,
            signature_match: Some(hex::encode(&data[..4])),
            extension_mismatch: None,
        });
        "WOFF 1.0"
    } else if signature == b"wOF2" {
        doc.format = Some(FormatInfo {
            name: "WOFF2".to_string(),
            family: FormatFamily::Font,
            confidence: CONF_HIGH,
            signature_match: Some(hex::encode(&data[..4])),
            extension_mismatch: None,
        });
        doc.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Info,
            source: "font:woff".to_string(),
            message: "brotli decompression unavailable; container fields only".to_string(),
        });
        "WOFF 2.0"
    } else {
        "WOFF"
    };

    doc.fields.push(MetadataField::new(
        "woff:version",
        "WOFF Version",
        MetadataValue::Text(woff_version_name.to_string()),
        MetadataCategory::Font,
        MetadataSource::Woff,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "woff:flavor",
        "Underlying Font Flavor",
        MetadataValue::Text(flavor_str.to_string()),
        MetadataCategory::Font,
        MetadataSource::Woff,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "woff:length",
        "Compressed Length",
        MetadataValue::Integer(length as i64),
        MetadataCategory::Font,
        MetadataSource::Woff,
        CONF_HIGH,
    ));
    doc.fields.push(MetadataField::new(
        "woff:num_tables",
        "Table Count",
        MetadataValue::Integer(num_tables as i64),
        MetadataCategory::Font,
        MetadataSource::Woff,
        CONF_HIGH,
    ));

    // WOFF 1.0 table directory entries follow header at offset 44 (each entry is 20 bytes: tag 4, offset 4, compLen 4, origLen 4, checkSum 4)
    if signature == b"wOFF" {
        let mut table_tags = Vec::new();
        let mut offset = 44;
        for _ in 0..num_tables {
            if offset + 20 > data.len() {
                break;
            }
            let tag_bytes = &data[offset..offset + 4];
            if let Ok(tag_str) = std::str::from_utf8(tag_bytes) {
                if table_tags.len() < 32 {
                    table_tags.push(tag_str.to_string());
                }
            }
            offset += 20;
        }
        if !table_tags.is_empty() {
            doc.fields.push(MetadataField::new(
                "woff:tables",
                "Table Tags (capped 32)",
                MetadataValue::Array(table_tags.into_iter().map(MetadataValue::Text).collect()),
                MetadataCategory::Font,
                MetadataSource::Woff,
                CONF_HIGH,
            ));
        }
    }

    Ok(doc)
}

pub struct TtfExtractor;
impl MetadataExtractor for TtfExtractor {
    fn id(&self) -> &str {
        "font:ttf"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Font]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x00, 0x01, 0x00, 0x00]) || h.starts_with(b"true")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("ttf")
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match parse_sfnt(&input.header) {
            Ok((mut doc, _)) => {
                doc.format = Some(FormatInfo {
                    name: "TrueType Font".to_string(),
                    family: FormatFamily::Font,
                    confidence: CONF_HIGH,
                    signature_match: Some(hex::encode(&input.header[..4.min(input.header.len())])),
                    extension_mismatch: None,
                });
                let status = if doc.fields.is_empty() {
                    ExtractionStatus::Corrupt
                } else {
                    ExtractionStatus::Supported
                };
                ExtractionOutcome {
                    status,
                    document: doc,
                }
            }
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: format!("TTF parse error: {}", e),
                    }],
                },
            },
        }
    }
}

pub struct OtfExtractor;
impl MetadataExtractor for OtfExtractor {
    fn id(&self) -> &str {
        "font:otf"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Font]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"OTTO")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("otf")
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match parse_sfnt(&input.header) {
            Ok((mut doc, _)) => {
                doc.format = Some(FormatInfo {
                    name: "OpenType Font".to_string(),
                    family: FormatFamily::Font,
                    confidence: CONF_HIGH,
                    signature_match: Some(hex::encode(&input.header[..4.min(input.header.len())])),
                    extension_mismatch: None,
                });
                ExtractionOutcome {
                    status: ExtractionStatus::Supported,
                    document: doc,
                }
            }
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: format!("OTF parse error: {}", e),
                    }],
                },
            },
        }
    }
}

pub struct WoffExtractor;
impl MetadataExtractor for WoffExtractor {
    fn id(&self) -> &str {
        "font:woff"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Font]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"wOFF") || h.starts_with(b"wOF2")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["woff", "woff2"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match read_woff(&input.header) {
            Ok(doc) => ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: doc,
            },
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: format!("WOFF parse error: {}", e),
                    }],
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{file_input_from_parts, ExtractionStatus};
    use std::path::PathBuf;

    #[test]
    fn ttf_truncated_header() {
        let h = vec![0x00, 0x01]; // truncated
        let input = file_input_from_parts(
            PathBuf::from("test.ttf"),
            "font/ttf".into(),
            2,
            h,
            None,
            None,
            None,
            None,
        );
        let out = TtfExtractor.extract(&input);
        assert_eq!(out.status, ExtractionStatus::Corrupt);
        assert!(!out.document.diagnostics.is_empty());
    }

    #[test]
    fn woff_truncated_header() {
        let h = b"wOF".to_vec(); // truncated
        let input = file_input_from_parts(
            PathBuf::from("test.woff"),
            "font/woff".into(),
            3,
            h,
            None,
            None,
            None,
            None,
        );
        let out = WoffExtractor.extract(&input);
        assert_eq!(out.status, ExtractionStatus::Supported); // woff header len < 44 adds diagnostic but returns supported/corrupt gracefully
        assert!(!out.document.diagnostics.is_empty());
    }

    #[test]
    fn sfnt_minimal_header() {
        // 12 bytes SFNT header with 0 tables
        let mut h = vec![0x00, 0x01, 0x00, 0x00, 0x00, 0x00];
        h.resize(12, 0);
        let input = file_input_from_parts(
            PathBuf::from("test.ttf"),
            "font/ttf".into(),
            12,
            h,
            None,
            None,
            None,
            None,
        );
        let out = TtfExtractor.extract(&input);
        assert_eq!(out.status, ExtractionStatus::Supported);
        assert!(out
            .document
            .fields
            .iter()
            .any(|f| f.name == "font:sfnt_version"));
    }

    #[test]
    fn woff2_header() {
        let mut h = b"wOF2".to_vec();
        h.resize(44, 0);
        let input = file_input_from_parts(
            PathBuf::from("test.woff2"),
            "font/woff2".into(),
            44,
            h,
            None,
            None,
            None,
            None,
        );
        let out = WoffExtractor.extract(&input);
        assert_eq!(out.status, ExtractionStatus::Supported);
        assert!(out
            .document
            .diagnostics
            .iter()
            .any(|d| d.message.contains("brotli decompression unavailable")));
    }

    #[test]
    fn font_extension_matches() {
        assert!(TtfExtractor.match_extension("ttf"));
        assert!(OtfExtractor.match_extension("OTF"));
        assert!(WoffExtractor.match_extension("woff"));
        assert!(WoffExtractor.match_extension("woff2"));
    }
}
