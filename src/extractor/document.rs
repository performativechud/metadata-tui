//! Document extractors: PDF, OOXML (DOCX/XLSX/PPTX), ODF (ODT/ODS/ODP), RTF, SQLite

use crate::extractor::MetadataExtractor;
use crate::model::{
    Confidence, Diagnostic, DiagnosticLevel, ExtractionOutcome, ExtractionStatus, FileInput,
    FormatFamily, FormatInfo, MetadataCategory, MetadataDocument, MetadataField, MetadataSource,
    MetadataValue, CONF_HIGH, CONF_MED,
};
use std::fs::File;
use std::io::Read;

const MAX_PART_SIZE: u64 = 512 * 1024; // 512 KiB per XML part
const MAX_RTF_SIZE: u64 = 512 * 1024;
const MAX_PDF_SIZE: u64 = 256 * 1024 * 1024; // 256 MiB cap

fn is_zip(h: &[u8]) -> bool {
    h.starts_with(&[0x50, 0x4B, 0x03, 0x04])
}

fn corrupt(id: &str, msg: &str) -> ExtractionOutcome {
    ExtractionOutcome {
        status: ExtractionStatus::Corrupt,
        document: MetadataDocument {
            format: Some(FormatInfo {
                name: id.replace("document:", "").to_uppercase(),
                family: FormatFamily::Document,
                confidence: CONF_HIGH,
                signature_match: None,
                extension_mismatch: None,
            }),
            fields: Vec::new(),
            diagnostics: vec![Diagnostic {
                level: DiagnosticLevel::Error,
                source: id.to_string(),
                message: msg.to_string(),
            }],
        },
    }
}

fn recognized(id: &str, msg: &str) -> ExtractionOutcome {
    ExtractionOutcome {
        status: ExtractionStatus::Recognized,
        document: MetadataDocument {
            format: Some(FormatInfo {
                name: id.replace("document:", "").to_uppercase(),
                family: FormatFamily::Document,
                confidence: CONF_MED,
                signature_match: None,
                extension_mismatch: None,
            }),
            fields: Vec::new(),
            diagnostics: vec![Diagnostic {
                level: DiagnosticLevel::Info,
                source: id.to_string(),
                message: msg.to_string(),
            }],
        },
    }
}

fn supported(
    id: &str,
    fields: Vec<MetadataField>,
    diagnostics: Vec<Diagnostic>,
) -> ExtractionOutcome {
    ExtractionOutcome {
        status: ExtractionStatus::Supported,
        document: MetadataDocument {
            format: Some(FormatInfo {
                name: id.replace("document:", "").to_uppercase(),
                family: FormatFamily::Document,
                confidence: CONF_HIGH,
                signature_match: None,
                extension_mismatch: None,
            }),
            fields,
            diagnostics,
        },
    }
}

/// PDF extractor using pdf-extract (lopdf)
pub struct PdfExtractor;
impl MetadataExtractor for PdfExtractor {
    fn id(&self) -> &str {
        "document:pdf"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Document]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"%PDF-")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("pdf")
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        // Open file with size cap
        let path = &input.path;
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) => return corrupt(self.id(), &format!("open failed: {e}")),
        };
        let meta = match file.metadata() {
            Ok(m) => m,
            Err(e) => return corrupt(self.id(), &format!("stat failed: {e}")),
        };
        if meta.len() > MAX_PDF_SIZE {
            return corrupt(
                self.id(),
                &format!(
                    "PDF too large ({} bytes, cap {} bytes)",
                    meta.len(),
                    MAX_PDF_SIZE
                ),
            );
        }

        // Use pdf-extract which re-exports lopdf::Document
        let doc = match pdf_extract::Document::load_from(file) {
            Ok(d) => d,
            Err(e) => return corrupt(self.id(), &format!("parse failed: {e}")),
        };

        let mut fields = Vec::new();
        let mut diags = Vec::new();

        // PDF version
        if !doc.version.is_empty() {
            fields.push(MetadataField::new(
                "pdf:version",
                "PDF Version",
                MetadataValue::Text(doc.version.clone()),
                MetadataCategory::Document,
                MetadataSource::Pdf,
                CONF_HIGH,
            ));
        }

        // Info dictionary
        if let Ok(pdf_extract::Object::Dictionary(info)) = doc.trailer.get(b"Info") {
            // Helper to extract string from PDF string or name
            let get_str = |key: &[u8]| -> Option<String> {
                info.get(key).ok().and_then(|o| match o {
                    pdf_extract::Object::String(s, _) => {
                        Some(String::from_utf8_lossy(s).to_string())
                    }
                    pdf_extract::Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
                    _ => None,
                })
            };

            if let Some(v) = get_str(b"Title") {
                fields.push(mk_field("pdf:title", "Title", v, CONF_HIGH));
            }
            if let Some(v) = get_str(b"Author") {
                fields.push(mk_field("pdf:author", "Author", v, CONF_HIGH));
            }
            if let Some(v) = get_str(b"Subject") {
                fields.push(mk_field("pdf:subject", "Subject", v, CONF_MED));
            }
            if let Some(v) = get_str(b"Keywords") {
                fields.push(mk_field("pdf:keywords", "Keywords", v, CONF_MED));
            }
            if let Some(v) = get_str(b"Creator") {
                fields.push(mk_field("pdf:creator", "Creator", v, CONF_HIGH));
            }
            if let Some(v) = get_str(b"Producer") {
                fields.push(mk_field("pdf:producer", "Producer", v, CONF_HIGH));
            }
            if let Some(v) = get_str(b"CreationDate") {
                fields.push(mk_field("pdf:creation_date", "Creation Date", v, CONF_HIGH));
            }
            if let Some(v) = get_str(b"ModDate") {
                fields.push(mk_field("pdf:mod_date", "Modification Date", v, CONF_HIGH));
            }
        }

        // Page count
        if let Some(count) = pdf_page_count(&doc) {
            fields.push(MetadataField::new(
                "pdf:page_count",
                "Page Count",
                MetadataValue::Integer(count),
                MetadataCategory::Document,
                MetadataSource::Pdf,
                CONF_HIGH,
            ));
        }

        // Encryption check
        if doc.trailer.get(b"Encrypt").is_ok() {
            diags.push(Diagnostic {
                level: DiagnosticLevel::Info,
                source: self.id().to_string(),
                message: "PDF is encrypted; limited metadata extracted".to_string(),
            });
        }

        supported(self.id(), fields, diags)
    }
}

/// OOXML extractor (DOCX, XLSX, PPTX)
pub struct OoxmlExtractor;
impl MetadataExtractor for OoxmlExtractor {
    fn id(&self) -> &str {
        "document:ooxml"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Document]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        is_zip(h)
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["docx", "xlsx", "pptx"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let path = &input.path;
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) => return corrupt(self.id(), &format!("open failed: {e}")),
        };
        let mut archive = match zip::ZipArchive::new(file) {
            Ok(a) => a,
            Err(e) => return corrupt(self.id(), &format!("zip open failed: {e}")),
        };

        // Determine subtype from [Content_Types].xml
        let mut subtype = "OOXML";
        if let Ok(mut part) = archive.by_name("[Content_Types].xml") {
            let mut buf = String::new();
            if part.read_to_string(&mut buf).is_ok() {
                if buf.contains("wordprocessingml") {
                    subtype = "DOCX";
                } else if buf.contains("spreadsheetml") {
                    subtype = "XLSX";
                } else if buf.contains("presentationml") {
                    subtype = "PPTX";
                }
            }
        }

        let mut fields = Vec::new();
        let mut diags = Vec::new();

        // Read docProps/core.xml
        if let Ok(part) = archive.by_name("docProps/core.xml") {
            let mut reader =
                quick_xml::Reader::from_reader(std::io::BufReader::new(part.take(MAX_PART_SIZE)));
            reader.config_mut().trim_text(true);
            let mut buf = Vec::new();
            let mut current_elem: Option<String> = None;
            loop {
                match reader.read_event_into(&mut buf) {
                    Ok(quick_xml::events::Event::Start(e)) => {
                        let name_bytes = e.local_name();
                        current_elem =
                            Some(String::from_utf8_lossy(name_bytes.as_ref()).to_string());
                    }
                    Ok(quick_xml::events::Event::End(_)) => {
                        current_elem = None;
                    }
                    Ok(quick_xml::events::Event::Text(e)) => {
                        if let Some(ref elem) = current_elem {
                            let text = e.unescape().unwrap_or_default();
                            if !text.trim().is_empty() {
                                match elem.as_str() {
                                    "title" => fields.push(mk_field(
                                        "ooxml:title",
                                        "Title",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    "creator" | "dc:creator" => fields.push(mk_field(
                                        "ooxml:creator",
                                        "Creator",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    "lastModifiedBy" => fields.push(mk_field(
                                        "ooxml:last_modified_by",
                                        "Last Modified By",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    "created" => fields.push(mk_field(
                                        "ooxml:created",
                                        "Created",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    "modified" => fields.push(mk_field(
                                        "ooxml:modified",
                                        "Modified",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    _ => {}
                                }
                            }
                        }
                    }
                    Ok(quick_xml::events::Event::Eof) => break,
                    Err(e) => {
                        diags.push(mk_diag(
                            self.id(),
                            DiagnosticLevel::Error,
                            &format!("core.xml parse error: {e}"),
                        ));
                        break;
                    }
                    _ => {}
                }
                buf.clear();
            }
        } else {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Info,
                "docProps/core.xml not found",
            ));
        }

        // Read docProps/app.xml
        if let Ok(part) = archive.by_name("docProps/app.xml") {
            let mut reader =
                quick_xml::Reader::from_reader(std::io::BufReader::new(part.take(MAX_PART_SIZE)));
            reader.config_mut().trim_text(true);
            let mut buf = Vec::new();
            let mut current_elem: Option<String> = None;
            loop {
                match reader.read_event_into(&mut buf) {
                    Ok(quick_xml::events::Event::Start(e)) => {
                        let name_bytes = e.local_name();
                        current_elem =
                            Some(String::from_utf8_lossy(name_bytes.as_ref()).to_string());
                    }
                    Ok(quick_xml::events::Event::End(_)) => {
                        current_elem = None;
                    }
                    Ok(quick_xml::events::Event::Text(e)) => {
                        if let Some(ref elem) = current_elem {
                            let text = e.unescape().unwrap_or_default();
                            if !text.trim().is_empty() {
                                match elem.as_str() {
                                    "Application" => fields.push(mk_field(
                                        "ooxml:application",
                                        "Application",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    "Pages" => fields.push(mk_field(
                                        "ooxml:pages",
                                        "Pages",
                                        text.to_string(),
                                        CONF_MED,
                                    )),
                                    "Slides" => fields.push(mk_field(
                                        "ooxml:slides",
                                        "Slides",
                                        text.to_string(),
                                        CONF_MED,
                                    )),
                                    "Lines" | "Words" | "Characters" => {} // optional
                                    _ => {}
                                }
                            }
                        }
                    }
                    Ok(quick_xml::events::Event::Eof) => break,
                    Err(e) => {
                        diags.push(mk_diag(
                            self.id(),
                            DiagnosticLevel::Error,
                            &format!("app.xml parse error: {e}"),
                        ));
                        break;
                    }
                    _ => {}
                }
                buf.clear();
            }
        } else {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Info,
                "docProps/app.xml not found",
            ));
        }

        if fields.is_empty() {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Info,
                "No core/app properties found",
            ));
            recognized(self.id(), "Partial OOXML metadata")
        } else {
            fields.insert(
                0,
                MetadataField::new(
                    "ooxml:subtype",
                    "OOXML Subtype",
                    MetadataValue::Text(subtype.to_string()),
                    MetadataCategory::Document,
                    MetadataSource::Ooxml,
                    CONF_HIGH,
                ),
            );
            supported(self.id(), fields, diags)
        }
    }
}

/// ODF extractor (ODT, ODS, ODP)
pub struct OdfExtractor;
impl MetadataExtractor for OdfExtractor {
    fn id(&self) -> &str {
        "document:odf"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Document]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        is_zip(h)
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["odt", "ods", "odp"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let path = &input.path;
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) => return corrupt(self.id(), &format!("open failed: {e}")),
        };
        let mut archive = match zip::ZipArchive::new(file) {
            Ok(a) => a,
            Err(e) => return corrupt(self.id(), &format!("zip open failed: {e}")),
        };

        let mut fields = Vec::new();
        let mut diags = Vec::new();

        // content.xml - generator, office:version
        if let Ok(part) = archive.by_name("content.xml") {
            let mut reader =
                quick_xml::Reader::from_reader(std::io::BufReader::new(part.take(MAX_PART_SIZE)));
            reader.config_mut().trim_text(true);
            let mut buf = Vec::new();
            loop {
                match reader.read_event_into(&mut buf) {
                    Ok(quick_xml::events::Event::Start(e)) => {
                        let name = e.local_name();
                        if name.as_ref() == b"office:document-content" {
                            for attr in e.attributes().flatten() {
                                let key = attr.key.as_ref();
                                if key == b"generator" {
                                    if let Ok(v) = attr.unescape_value() {
                                        fields.push(mk_field(
                                            "odf:generator",
                                            "Generator",
                                            v.to_string(),
                                            CONF_HIGH,
                                        ));
                                    }
                                } else if key == b"office:version" {
                                    if let Ok(v) = attr.unescape_value() {
                                        fields.push(mk_field(
                                            "odf:version",
                                            "Office Version",
                                            v.to_string(),
                                            CONF_MED,
                                        ));
                                    }
                                }
                            }
                            break; // only need root attrs
                        }
                    }
                    Ok(quick_xml::events::Event::Eof) => break,
                    Err(e) => {
                        diags.push(mk_diag(
                            self.id(),
                            DiagnosticLevel::Error,
                            &format!("content.xml parse error: {e}"),
                        ));
                        break;
                    }
                    _ => {}
                }
                buf.clear();
            }
        } else {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Info,
                "content.xml not found",
            ));
        }

        // meta.xml - generator, creation-date, dc:title, meta:initial-creator
        if let Ok(part) = archive.by_name("meta.xml") {
            let mut reader =
                quick_xml::Reader::from_reader(std::io::BufReader::new(part.take(MAX_PART_SIZE)));
            reader.config_mut().trim_text(true);
            let mut buf = Vec::new();
            let mut current_elem: Option<String> = None;
            loop {
                match reader.read_event_into(&mut buf) {
                    Ok(quick_xml::events::Event::Start(e)) => {
                        let name_bytes = e.local_name();
                        if name_bytes.as_ref() == b"meta:generator" {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"meta:name" {
                                    if let Ok(v) = attr.unescape_value() {
                                        fields.push(mk_field(
                                            "odf:meta_generator",
                                            "Meta Generator",
                                            v.to_string(),
                                            CONF_HIGH,
                                        ));
                                    }
                                }
                            }
                        }
                        current_elem =
                            Some(String::from_utf8_lossy(name_bytes.as_ref()).to_string());
                    }
                    Ok(quick_xml::events::Event::End(_)) => {
                        current_elem = None;
                    }
                    Ok(quick_xml::events::Event::Text(e)) => {
                        if let Some(ref elem) = current_elem {
                            let text = e.unescape().unwrap_or_default();
                            if !text.trim().is_empty() {
                                match elem.as_str() {
                                    "dc:title" => fields.push(mk_field(
                                        "odf:title",
                                        "Title",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    "meta:initial-creator" => fields.push(mk_field(
                                        "odf:initial_creator",
                                        "Initial Creator",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    "meta:creation-date" => fields.push(mk_field(
                                        "odf:creation_date",
                                        "Creation Date",
                                        text.to_string(),
                                        CONF_HIGH,
                                    )),
                                    _ => {}
                                }
                            }
                        }
                    }
                    Ok(quick_xml::events::Event::Eof) => break,
                    Err(e) => {
                        diags.push(mk_diag(
                            self.id(),
                            DiagnosticLevel::Error,
                            &format!("meta.xml parse error: {e}"),
                        ));
                        break;
                    }
                    _ => {}
                }
                buf.clear();
            }
        } else {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Info,
                "meta.xml not found",
            ));
        }

        if fields.is_empty() {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Info,
                "No ODF metadata found",
            ));
            recognized(self.id(), "Partial ODF metadata")
        } else {
            supported(self.id(), fields, diags)
        }
    }
}

/// RTF extractor - control word scan
pub struct RtfExtractor;
impl MetadataExtractor for RtfExtractor {
    fn id(&self) -> &str {
        "document:rtf"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Document]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"{\\rtf")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("rtf")
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let path = &input.path;
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) => return corrupt(self.id(), &format!("open failed: {e}")),
        };
        let mut buf = Vec::new();
        let mut take = file.take(MAX_RTF_SIZE);
        if let Err(e) = take.read_to_end(&mut buf) {
            return corrupt(self.id(), &format!("read failed: {e}"));
        }

        let text = String::from_utf8_lossy(&buf);
        let mut fields = Vec::new();
        let mut diags = Vec::new();

        // Parse control words: \title, \author, \destdoc, \creationtime
        // Simple state machine: backslash -> control word -> optional argument (braced or plain)
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '\\' {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                let mut cw = String::new();
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    cw.push(chars[i]);
                    i += 1;
                }
                // Optional digits after control word (e.g., \creationtime1234567890)
                let mut cw_digits = String::new();
                while i < chars.len() && chars[i].is_ascii_digit() {
                    cw_digits.push(chars[i]);
                    i += 1;
                }
                // Skip whitespace
                while i < chars.len() && chars[i].is_ascii_whitespace() {
                    i += 1;
                }
                // Value: either braced group or plain token
                let mut val = String::new();
                if i < chars.len() && chars[i] == '{' {
                    // Braced group with nesting and escapes
                    let mut depth = 1;
                    i += 1;
                    while i < chars.len() && depth > 0 {
                        if chars[i] == '\\' && i + 1 < chars.len() {
                            // Escape sequence: include both chars
                            val.push(chars[i]);
                            val.push(chars[i + 1]);
                            i += 2;
                        } else if chars[i] == '{' {
                            depth += 1;
                            val.push(chars[i]);
                            i += 1;
                        } else if chars[i] == '}' {
                            depth -= 1;
                            if depth > 0 {
                                val.push(chars[i]);
                            }
                            i += 1;
                        } else {
                            val.push(chars[i]);
                            i += 1;
                        }
                    }
                } else {
                    // Plain token until space or control word
                    while i < chars.len() && !chars[i].is_ascii_whitespace() && chars[i] != '\\' {
                        val.push(chars[i]);
                        i += 1;
                    }
                }

                let field_name = match cw.as_str() {
                    "title" => Some("rtf:title"),
                    "author" => Some("rtf:author"),
                    "destdoc" => Some("rtf:destdoc"),
                    "creationtime" => Some("rtf:creation_time"),
                    _ => None,
                };
                if let Some(fname) = field_name {
                    // `\creationtime` stores its value as digits, not a braced group.
                    let value = if cw == "creationtime" && !cw_digits.is_empty() {
                        cw_digits.clone()
                    } else {
                        val.trim().to_string()
                    };
                    if !value.is_empty() {
                        let confidence = if cw == "creationtime" && !cw_digits.is_empty() {
                            CONF_MED
                        } else {
                            CONF_HIGH
                        };
                        fields.push(MetadataField::new(
                            fname,
                            fname.replace("rtf:", "").replace('_', " ").to_string(),
                            MetadataValue::Text(value),
                            MetadataCategory::Document,
                            MetadataSource::Rtf,
                            confidence,
                        ));
                    }
                }
            } else {
                i += 1;
            }
        }

        if fields.is_empty() {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Info,
                "No RTF control words found",
            ));
            recognized(self.id(), "Partial RTF metadata")
        } else {
            supported(self.id(), fields, diags)
        }
    }
}

/// SQLite extractor
pub struct SqliteExtractor;
impl MetadataExtractor for SqliteExtractor {
    fn id(&self) -> &str {
        "document:sqlite"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Database]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.len() >= 16 && &h[0..16] == b"SQLite format 3\0"
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["sqlite", "sqlite3", "db", "db3"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let path = &input.path;
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(e) => return corrupt(self.id(), &format!("open failed: {e}")),
        };
        // Read first 100 bytes (enough for header)
        let mut header = [0u8; 100];
        if let Err(e) = file.read_exact(&mut header) {
            return corrupt(self.id(), &format!("read failed: {e}"));
        }

        if &header[0..16] != b"SQLite format 3\0" {
            return corrupt(self.id(), "Invalid SQLite header");
        }

        let mut fields = Vec::new();

        // Page size: u32 LE @16, with 1=65536 rule
        let page_size = u32::from_le_bytes([header[16], header[17], header[18], header[19]]);
        let page_size = if page_size == 1 { 65536 } else { page_size };
        fields.push(MetadataField::new(
            "sqlite:page_size",
            "Page Size",
            MetadataValue::Integer(page_size as i64),
            MetadataCategory::Other,
            MetadataSource::Generic,
            CONF_HIGH,
        ));

        // Change counter: u32 BE @24
        let change_counter = u32::from_be_bytes([header[24], header[25], header[26], header[27]]);
        fields.push(MetadataField::new(
            "sqlite:change_counter",
            "Change Counter",
            MetadataValue::Integer(change_counter as i64),
            MetadataCategory::Other,
            MetadataSource::Generic,
            CONF_HIGH,
        ));

        // File format version: u32 BE @96 (per task spec)
        let file_format_version =
            u32::from_be_bytes([header[96], header[97], header[98], header[99]]);
        fields.push(MetadataField::new(
            "sqlite:file_format_version",
            "File Format Version",
            MetadataValue::Integer(file_format_version as i64),
            MetadataCategory::Other,
            MetadataSource::Generic,
            CONF_HIGH,
        ));

        supported(self.id(), fields, Vec::new())
    }
}

// Helpers
fn mk_field(name: &str, label: &str, value: String, conf: Confidence) -> MetadataField {
    MetadataField::new(
        name,
        label,
        MetadataValue::Text(value),
        MetadataCategory::Document,
        MetadataSource::Generic,
        conf,
    )
}

fn mk_diag(id: &str, level: DiagnosticLevel, msg: &str) -> Diagnostic {
    Diagnostic {
        level,
        source: id.to_string(),
        message: msg.to_string(),
    }
}

/// Count PDF pages by traversing the Pages tree
fn pdf_page_count(doc: &pdf_extract::Document) -> Option<i64> {
    // Get root -> Pages
    let root = doc.trailer.get(b"Root").ok()?.as_dict().ok()?;
    let pages_ref = root.get(b"Pages").ok()?;
    count_pages(doc, pages_ref, 0).map(|c| c as i64)
}

fn count_pages(
    doc: &pdf_extract::Document,
    obj: &pdf_extract::Object,
    depth: usize,
) -> Option<u32> {
    use pdf_extract::Object;
    if depth > 512 {
        return Some(0);
    } // prevent infinite recursion
    match obj {
        Object::Reference(id) => {
            if let Some(ref_obj) = doc.objects.get(id) {
                count_pages(doc, ref_obj, depth + 1)
            } else {
                None
            }
        }
        Object::Dictionary(dict) => {
            // Look for Count key
            if let Some(count) = dict.get(b"Count").ok().and_then(|o| {
                if let pdf_extract::Object::Integer(i) = o {
                    Some(*i as u32)
                } else {
                    None
                }
            }) {
                return Some(count);
            }
            // Otherwise sum Kids
            if let Some(kids) = dict.get(b"Kids").ok().and_then(|o| {
                if let pdf_extract::Object::Array(arr) = o {
                    Some(arr)
                } else {
                    None
                }
            }) {
                let mut total = 0u32;
                for kid in kids {
                    if let Some(c) = count_pages(doc, kid, depth + 1) {
                        total = total.saturating_add(c);
                    }
                }
                return Some(total);
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::file_input_from_parts;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_pdf_extractor_match() {
        let e = PdfExtractor;
        assert!(e.match_header(b"%PDF-1.7"));
        assert!(e.match_extension("pdf"));
        assert!(!e.match_extension("doc"));
    }

    #[test]
    fn test_ooxml_extractor_match() {
        let e = OoxmlExtractor;
        assert!(e.match_header(&[0x50, 0x4B, 0x03, 0x04]));
        assert!(e.match_extension("docx"));
        assert!(e.match_extension("XLSX"));
        assert!(!e.match_extension("pdf"));
    }

    #[test]
    fn test_odf_extractor_match() {
        let e = OdfExtractor;
        assert!(e.match_header(&[0x50, 0x4B, 0x03, 0x04]));
        assert!(e.match_extension("odt"));
        assert!(e.match_extension("ODP"));
        assert!(!e.match_extension("docx"));
    }

    #[test]
    fn test_rtf_extractor_match() {
        let e = RtfExtractor;
        assert!(e.match_header(b"{\\rtf1"));
        assert!(e.match_extension("rtf"));
        assert!(!e.match_extension("txt"));
    }

    #[test]
    fn test_sqlite_extractor_match() {
        let e = SqliteExtractor;
        assert!(e.match_header(b"SQLite format 3\0"));
        assert!(e.match_extension("sqlite"));
        assert!(e.match_extension("db"));
        assert!(!e.match_extension("pdf"));
    }

    // Build a minimal PDF in-memory for testing (requires lopdf)
    // Note: Building a valid PDF programmatically is complex; we skip full integration test here.

    #[test]
    fn test_rtf_control_word_parsing() {
        // Minimal RTF with title and author
        let rtf = r"{\rtf1\ansi\title{Test Title}\author{John Doe}\creationtime1234567890}";
        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(rtf.as_bytes()).unwrap();
        let input = file_input_from_parts(
            tmp.path().to_path_buf(),
            "application/rtf".to_string(),
            rtf.len() as u64,
            rtf.as_bytes().to_vec(),
            None,
            None,
            None,
            None,
        );
        let e = RtfExtractor;
        let outcome = e.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        let fields: Vec<_> = outcome
            .document
            .fields
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert!(fields.contains(&"rtf:title"));
        assert!(fields.contains(&"rtf:author"));
        assert!(fields.contains(&"rtf:creation_time"));
        // Check values
        let title = outcome.document.field("rtf:title").unwrap();
        assert_eq!(title.value.display(), "Test Title");
        let author = outcome.document.field("rtf:author").unwrap();
        assert_eq!(author.value.display(), "John Doe");
    }

    #[test]
    fn test_sqlite_header_parsing() {
        // Build a fake SQLite header
        let mut header = vec![0u8; 100];
        header[0..16].copy_from_slice(b"SQLite format 3\0");
        // page size @16 = 4096 (LE)
        header[16..20].copy_from_slice(&4096u32.to_le_bytes());
        // change counter @24 = 42 (BE)
        header[24..28].copy_from_slice(&42u32.to_be_bytes());
        // file format version @96 = 1 (BE)
        header[96..100].copy_from_slice(&1u32.to_be_bytes());

        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(&header).unwrap();
        let input = file_input_from_parts(
            tmp.path().to_path_buf(),
            "application/x-sqlite3".to_string(),
            100,
            header,
            None,
            None,
            None,
            None,
        );
        let e = SqliteExtractor;
        let outcome = e.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        assert_eq!(
            outcome
                .document
                .field("sqlite:page_size")
                .unwrap()
                .value
                .display(),
            "4096"
        );
        assert_eq!(
            outcome
                .document
                .field("sqlite:change_counter")
                .unwrap()
                .value
                .display(),
            "42"
        );
        assert_eq!(
            outcome
                .document
                .field("sqlite:file_format_version")
                .unwrap()
                .value
                .display(),
            "1"
        );
    }
}
