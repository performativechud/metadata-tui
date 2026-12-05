//! Archive extractors: ZIP, TAR, GZIP, BZIP2, XZ, 7Z, RAR
//! Entry listing ONLY — never extract to disk, never decompress beyond what listing requires.

use crate::extractor::MetadataExtractor;
use crate::model::{
    Diagnostic, DiagnosticLevel, ExtractionOutcome, ExtractionStatus, FileInput, FormatFamily,
    FormatInfo, MetadataCategory, MetadataDocument, MetadataField, MetadataSource, MetadataValue,
    CONF_HIGH, CONF_MED,
};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

const MAX_ZIP_ENTRIES: usize = 500;
const MAX_ZIP_UNCOMPRESSED_TOTAL: u128 = 2 * 1024 * 1024 * 1024; // 2 GiB
const MAX_TAR_ENTRIES: usize = 200;
const TAR_BLOCK: u64 = 512;

fn corrupt(id: &str, msg: &str) -> ExtractionOutcome {
    ExtractionOutcome {
        status: ExtractionStatus::Corrupt,
        document: MetadataDocument {
            format: Some(FormatInfo {
                name: id.replace("archive:", "").to_uppercase(),
                family: FormatFamily::Archive,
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
                name: id.replace("archive:", "").to_uppercase(),
                family: FormatFamily::Archive,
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
                name: id.replace("archive:", "").to_uppercase(),
                family: FormatFamily::Archive,
                confidence: CONF_HIGH,
                signature_match: None,
                extension_mismatch: None,
            }),
            fields,
            diagnostics,
        },
    }
}

fn mk_field(
    name: &str,
    label: &str,
    value: MetadataValue,
    source: MetadataSource,
    conf: crate::model::Confidence,
) -> MetadataField {
    MetadataField::new(name, label, value, MetadataCategory::Archive, source, conf)
}

fn mk_diag(id: &str, level: DiagnosticLevel, msg: &str) -> Diagnostic {
    Diagnostic {
        level,
        source: id.to_string(),
        message: msg.to_string(),
    }
}

/// ZIP extractor — entry listing with caps
pub struct ZipExtractor;
impl MetadataExtractor for ZipExtractor {
    fn id(&self) -> &str {
        "archive:zip"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Archive]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x50, 0x4B, 0x03, 0x04])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("zip")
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
        let mut total_uncompressed: u128 = 0;
        let mut entry_count = 0;
        let mut entries_arr = Vec::new();

        for i in 0..archive.len().min(MAX_ZIP_ENTRIES) {
            let file = match archive.by_index(i) {
                Ok(f) => f,
                Err(e) => {
                    diags.push(mk_diag(
                        self.id(),
                        DiagnosticLevel::Error,
                        &format!("entry {i} read error: {e}"),
                    ));
                    continue;
                }
            };
            let name = file.name().to_string();
            let size = file.size();
            let method = format!("{}", file.compression());
            let mtime = file
                .last_modified()
                .map(|dt| {
                    format!(
                        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                        dt.year(),
                        dt.month(),
                        dt.day(),
                        dt.hour(),
                        dt.minute(),
                        dt.second()
                    )
                })
                .unwrap_or_else(|| "-".to_string());

            entry_count += 1;
            total_uncompressed = total_uncompressed.saturating_add(size as u128);

            // Each entry as array: [name, size, method, mtime]
            let entry_val = MetadataValue::Array(vec![
                MetadataValue::Text(name),
                MetadataValue::Integer(size as i64),
                MetadataValue::Text(method),
                MetadataValue::Text(mtime),
            ]);
            entries_arr.push(entry_val);
        }

        if archive.len() > MAX_ZIP_ENTRIES {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Warning,
                &format!("Entry list truncated at {} entries", MAX_ZIP_ENTRIES),
            ));
        }

        // Zip bomb check
        if total_uncompressed > MAX_ZIP_UNCOMPRESSED_TOTAL {
            diags.push(mk_diag(
                self.id(),
                DiagnosticLevel::Warning,
                &format!(
                    "Potential zip bomb: uncompressed total {} bytes",
                    total_uncompressed
                ),
            ));
        }

        fields.push(mk_field(
            "archive:entry_count",
            "Entry Count",
            MetadataValue::Integer(entry_count as i64),
            MetadataSource::Zip,
            CONF_HIGH,
        ));
        fields.push(mk_field(
            "archive:uncompressed_total",
            "Uncompressed Total",
            MetadataValue::Integer(total_uncompressed.min(i64::MAX as u128) as i64),
            MetadataSource::Zip,
            CONF_HIGH,
        ));
        if !entries_arr.is_empty() {
            fields.push(mk_field(
                "archive:entries",
                "Entries",
                MetadataValue::Array(entries_arr),
                MetadataSource::Zip,
                CONF_MED,
            ));
        }

        if entry_count == 0 {
            recognized(self.id(), "Empty or unreadable ZIP")
        } else {
            supported(self.id(), fields, diags)
        }
    }
}

/// TAR extractor — walk 512-byte headers, seek past data
pub struct TarExtractor;
impl MetadataExtractor for TarExtractor {
    fn id(&self) -> &str {
        "archive:tar"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Archive]
    }
    fn match_header(&self, _h: &[u8]) -> bool {
        false
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["tar", "tgz"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        // Skip if gzip-compressed (tgz handled by GzipExtractor)
        if input.header.starts_with(&[0x1F, 0x8B]) {
            return ExtractionOutcome {
                status: ExtractionStatus::Unsupported,
                document: MetadataDocument::default(),
            };
        }

        let path = &input.path;
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(e) => return corrupt(self.id(), &format!("open failed: {e}")),
        };

        let mut fields = Vec::new();
        let mut diags = Vec::new();
        let mut entry_count = 0;
        let mut has_ustar = false;
        let mut entries_arr = Vec::new();

        let mut offset = 0u64;
        loop {
            if entry_count >= MAX_TAR_ENTRIES {
                diags.push(mk_diag(
                    self.id(),
                    DiagnosticLevel::Warning,
                    &format!("Entry list truncated at {} entries", MAX_TAR_ENTRIES),
                ));
                break;
            }

            // Read header block
            if let Err(e) = file.seek(SeekFrom::Start(offset)) {
                diags.push(mk_diag(
                    self.id(),
                    DiagnosticLevel::Error,
                    &format!("seek failed: {e}"),
                ));
                break;
            }
            let mut header = [0u8; 512];
            match file.read_exact(&mut header) {
                Ok(()) => {}
                Err(_) => break, // EOF
            }

            // Check for end-of-archive: two consecutive zero blocks
            if header.iter().all(|&b| b == 0) {
                // Check next block
                let mut next_block = [0u8; 512];
                if file.read_exact(&mut next_block).is_ok() && next_block.iter().all(|&b| b == 0) {
                    break;
                }
                // Single zero block — skip and continue
                offset += TAR_BLOCK;
                continue;
            }

            // Check for ustar magic at offset 257
            if &header[257..257 + 5] == b"ustar" {
                has_ustar = true;
            }

            // Name at offset 0 (100 bytes, NUL-terminated)
            let name_end = header[0..100].iter().position(|&b| b == 0).unwrap_or(100);
            let name = String::from_utf8_lossy(&header[0..name_end]).to_string();

            // Size at offset 124 (12 bytes, octal)
            let size_str = String::from_utf8_lossy(&header[124..136]);
            let size = u64::from_str_radix(size_str.trim().trim_end_matches('\0'), 8).unwrap_or(0);

            entry_count += 1;
            let entry_val = MetadataValue::Array(vec![
                MetadataValue::Text(name),
                MetadataValue::Integer(size as i64),
            ]);
            entries_arr.push(entry_val);

            // Seek past data blocks
            let data_blocks = size.div_ceil(TAR_BLOCK);
            offset += TAR_BLOCK + data_blocks * TAR_BLOCK;
        }

        fields.push(mk_field(
            "archive:entry_count",
            "Entry Count",
            MetadataValue::Integer(entry_count as i64),
            MetadataSource::Tar,
            CONF_HIGH,
        ));
        fields.push(mk_field(
            "archive:ustar",
            "UStar Format",
            MetadataValue::Bool(has_ustar),
            MetadataSource::Tar,
            CONF_MED,
        ));
        if !entries_arr.is_empty() {
            fields.push(mk_field(
                "archive:entries",
                "Entries",
                MetadataValue::Array(entries_arr),
                MetadataSource::Tar,
                CONF_MED,
            ));
        }

        if entry_count == 0 {
            recognized(self.id(), "Empty or unreadable TAR")
        } else {
            supported(self.id(), fields, diags)
        }
    }
}

/// GZIP extractor — 10-byte header + optional fields
pub struct GzipExtractor;
impl MetadataExtractor for GzipExtractor {
    fn id(&self) -> &str {
        "archive:gz"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Archive]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x1F, 0x8B])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("gz")
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let path = &input.path;
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(e) => return corrupt(self.id(), &format!("open failed: {e}")),
        };

        let mut header = [0u8; 10];
        if let Err(e) = file.read_exact(&mut header) {
            return corrupt(self.id(), &format!("read failed: {e}"));
        }

        if header[0..2] != [0x1F, 0x8B] || header[2] != 8 {
            return corrupt(self.id(), "Invalid GZIP header");
        }

        let mut fields = Vec::new();
        let mut diags = Vec::new();

        // Flags
        let flags = header[3];
        fields.push(mk_field(
            "gzip:flags",
            "Flags",
            MetadataValue::Integer(flags as i64),
            MetadataSource::Gzip,
            CONF_HIGH,
        ));

        // MTIME is always present at bytes 4..8 (LE)
        let mtime = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        fields.push(mk_field(
            "gzip:mtime",
            "Modification Time",
            MetadataValue::Integer(mtime as i64),
            MetadataSource::Gzip,
            CONF_HIGH,
        ));

        // Parse optional fields in order: FEXTRA, FNAME, FCOMMENT, FHCRC
        // FEXTRA (bit 2, 0x04)
        if flags & 0x04 != 0 {
            let mut extra_len = [0u8; 2];
            if file.read_exact(&mut extra_len).is_ok() {
                let len = u16::from_le_bytes(extra_len) as u64;
                if file.seek(SeekFrom::Current(len as i64)).is_err() {
                    diags.push(mk_diag(
                        self.id(),
                        DiagnosticLevel::Warning,
                        "Failed to skip FEXTRA",
                    ));
                }
            }
        }
        // FNAME
        let mut fname = String::new();
        if flags & 0x08 != 0 {
            let mut buf = [0u8; 1];
            loop {
                if file.read_exact(&mut buf).is_err() {
                    break;
                }
                if buf[0] == 0 {
                    break;
                }
                fname.push(buf[0] as char);
                if fname.len() > 1024 {
                    break;
                } // safety cap
            }
            if !fname.is_empty() {
                fields.push(mk_field(
                    "gzip:filename",
                    "Original Filename",
                    MetadataValue::Text(fname),
                    MetadataSource::Gzip,
                    CONF_HIGH,
                ));
            }
        }
        // FCOMMENT (skip)
        if flags & 0x10 != 0 {
            let mut buf = [0u8; 1];
            loop {
                if file.read_exact(&mut buf).is_err() {
                    break;
                }
                if buf[0] == 0 {
                    break;
                }
            }
        }
        // FHCRC (skip 2 bytes)
        if flags & 0x02 != 0 {
            let _ = file.seek(SeekFrom::Current(2));
        }

        supported(self.id(), fields, diags)
    }
}

/// BZIP2 extractor — "BZh" + block size digit
pub struct Bzip2Extractor;
impl MetadataExtractor for Bzip2Extractor {
    fn id(&self) -> &str {
        "archive:bz2"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Archive]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.len() >= 3 && &h[0..3] == b"BZh"
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("bz2")
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let header = &input.header;
        if header.len() < 4 || &header[0..3] != b"BZh" {
            return corrupt(self.id(), "Invalid BZIP2 header");
        }
        let block_digit = header[3];
        if !(b'1'..=b'9').contains(&block_digit) {
            return corrupt(self.id(), "Invalid BZIP2 block size");
        }
        let block_size_kb = (block_digit - b'0') as u32 * 100;

        let fields = vec![mk_field(
            "bzip2:block_size",
            "Block Size (KB)",
            MetadataValue::Integer(block_size_kb as i64),
            MetadataSource::Bzip2,
            CONF_HIGH,
        )];
        supported(self.id(), fields, Vec::new())
    }
}

/// XZ extractor — 6-byte magic + stream flags
pub struct XzExtractor;
impl MetadataExtractor for XzExtractor {
    fn id(&self) -> &str {
        "archive:xz"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Archive]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["xz", "lzma"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let header = &input.header;
        if header.len() < 10 || header[0..6] != [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00] {
            return corrupt(self.id(), "Invalid XZ header");
        }
        // Stream flags at bytes 6-9
        let flags_hex = hex::encode(&header[6..10]);

        let fields = vec![mk_field(
            "xz:stream_flags",
            "Stream Flags",
            MetadataValue::Text(flags_hex),
            MetadataSource::Xz,
            CONF_HIGH,
        )];
        supported(self.id(), fields, Vec::new())
    }
}

/// 7-Zip extractor — "7zXZ" signature + version + start header offset
pub struct SevenZipExtractor;
impl MetadataExtractor for SevenZipExtractor {
    fn id(&self) -> &str {
        "archive:7z"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Archive]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C])
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("7z")
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let header = &input.header;
        if header.len() < 32 || header[0..6] != [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C] {
            return corrupt(self.id(), "Invalid 7z header");
        }
        let major = header[6];
        let minor = header[7];
        // Start header size (8 bytes LE) at offset 12
        let start_header_size = if header.len() >= 20 {
            u64::from_le_bytes([
                header[12], header[13], header[14], header[15], header[16], header[17], header[18],
                header[19],
            ])
        } else {
            0
        };

        let mut fields = Vec::new();
        fields.push(mk_field(
            "7z:version",
            "Version",
            MetadataValue::Text(format!("{major}.{minor}")),
            MetadataSource::SevenZip,
            CONF_HIGH,
        ));
        fields.push(mk_field(
            "7z:start_header_size",
            "Start Header Size",
            MetadataValue::Integer(start_header_size as i64),
            MetadataSource::SevenZip,
            CONF_HIGH,
        ));
        supported(self.id(), fields, Vec::new())
    }
}

/// RAR extractor — "Rar!" v4/v5 magic
pub struct RarExtractor;
impl MetadataExtractor for RarExtractor {
    fn id(&self) -> &str {
        "archive:rar"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Archive]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"Rar!")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["rar", "rar5"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        let header = &input.header;
        if header.len() < 7 || &header[0..4] != b"Rar!" {
            return corrupt(self.id(), "Invalid RAR header");
        }

        let mut fields = Vec::new();
        // Check for RAR5 signature: "Rar!" + 0x1F 0x07 0x00
        if header.len() >= 7 && header[4..7] == [0x1F, 0x07, 0x00] {
            fields.push(mk_field(
                "rar:version",
                "Version",
                MetadataValue::Text("5.0".to_string()),
                MetadataSource::Rar,
                CONF_HIGH,
            ));
        } else if header.len() >= 6 {
            // RAR4: bytes 4-5 are major/minor (e.g., 0x27 0x01 = 39.1)
            let major = header[4];
            let minor = header[5];
            fields.push(mk_field(
                "rar:version",
                "Version",
                MetadataValue::Text(format!("{major}.{minor}")),
                MetadataSource::Rar,
                CONF_MED,
            ));
        }
        supported(self.id(), fields, Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::file_input_from_parts;
    use std::io::Write;
    use std::path::PathBuf;
    use tempfile::NamedTempFile;

    #[test]
    fn test_zip_extractor_match() {
        let e = ZipExtractor;
        assert!(e.match_header(&[0x50, 0x4B, 0x03, 0x04]));
        assert!(e.match_extension("zip"));
        assert!(!e.match_extension("tar"));
    }

    #[test]
    fn test_tar_extractor_match() {
        let e = TarExtractor;
        assert!(!e.match_header(b"anything"));
        assert!(e.match_extension("tar"));
        assert!(e.match_extension("tgz"));
        assert!(!e.match_extension("zip"));
    }

    #[test]
    fn test_gzip_extractor_match() {
        let e = GzipExtractor;
        assert!(e.match_header(&[0x1F, 0x8B]));
        assert!(e.match_extension("gz"));
        assert!(!e.match_extension("bz2"));
    }

    #[test]
    fn test_bzip2_extractor_match() {
        let e = Bzip2Extractor;
        assert!(e.match_header(b"BZh9"));
        assert!(e.match_extension("bz2"));
        assert!(!e.match_extension("gz"));
    }

    #[test]
    fn test_xz_extractor_match() {
        let e = XzExtractor;
        assert!(e.match_header(&[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00]));
        assert!(e.match_extension("xz"));
        assert!(e.match_extension("lzma"));
    }

    #[test]
    fn test_7z_extractor_match() {
        let e = SevenZipExtractor;
        assert!(e.match_header(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]));
        assert!(e.match_extension("7z"));
    }

    #[test]
    fn test_rar_extractor_match() {
        let e = RarExtractor;
        assert!(e.match_header(b"Rar!"));
        assert!(e.match_extension("rar"));
        assert!(e.match_extension("rar5"));
    }

    // GZIP header test with inline bytes
    #[test]
    fn test_gzip_header_parsing() {
        // Min header + FNAME: magic, CM=8, FLG=0x08 (FNAME), mtime, xfl, os.
        let mut header = vec![
            0x1F, 0x8B, 0x08, 0x08, // magic + cm + flg (FNAME)
            0x5D, 0x5C, 0x5B, 0x5A, // mtime LE = 0x5A5B5C5D
            0x00, 0x03, // xfl, os
        ];
        header.extend(b"test.txt\0");

        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(&header).unwrap();
        let input = file_input_from_parts(
            tmp.path().to_path_buf(),
            "application/gzip".to_string(),
            header.len() as u64,
            header.clone(),
            None,
            None,
            None,
            None,
        );
        let e = GzipExtractor;
        let outcome = e.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        assert_eq!(
            outcome
                .document
                .field("gzip:flags")
                .unwrap()
                .value
                .display(),
            "8"
        );
        assert_eq!(
            outcome
                .document
                .field("gzip:mtime")
                .unwrap()
                .value
                .display(),
            "1515936861"
        ); // 0x5A5B5C5D
        assert_eq!(
            outcome
                .document
                .field("gzip:filename")
                .unwrap()
                .value
                .display(),
            "test.txt"
        );
    }

    // TAR skeleton test with inline bytes (minimal ustar header)
    #[test]
    fn test_tar_header_parsing() {
        // Build a minimal ustar header for one file "hello.txt" size 12
        let mut block = vec![0u8; 512];
        // name
        block[0..9].copy_from_slice(b"hello.txt");
        // mode (octal)
        block[100..107].copy_from_slice(b"000644 ");
        // uid/gid
        block[108..115].copy_from_slice(b"000000 ");
        block[116..123].copy_from_slice(b"000000 ");
        // size (octal 12 = 14)
        block[124..135].copy_from_slice(b"00000000014");
        // mtime (0)
        block[136..147].copy_from_slice(b"00000000000");
        // chksum (placeholder 8 spaces)
        block[148..156].copy_from_slice(b"        ");
        // typeflag
        block[156] = b'0';
        // ustar magic
        block[257..262].copy_from_slice(b"ustar");
        // version
        block[263..265].copy_from_slice(b"00");
        // uname/gname (each field is 32 bytes, NUL padded)
        let mut uname = [0u8; 32];
        uname[..4].copy_from_slice(b"user");
        block[265..297].copy_from_slice(&uname);
        let mut gname = [0u8; 32];
        gname[..5].copy_from_slice(b"group");
        block[297..329].copy_from_slice(&gname);

        // One data block (12 bytes of content, zero padded) + two zero blocks.
        let mut data = block;
        data.extend(vec![0u8; 512]);
        data.extend(vec![0u8; 512]);
        data.extend(vec![0u8; 512]);

        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(&data).unwrap();
        let input = file_input_from_parts(
            tmp.path().to_path_buf(),
            "application/x-tar".to_string(),
            data.len() as u64,
            data[..256].to_vec(),
            None,
            None,
            None,
            None,
        );
        let e = TarExtractor;
        let outcome = e.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        assert_eq!(
            outcome
                .document
                .field("archive:entry_count")
                .unwrap()
                .value
                .display(),
            "1"
        );
        assert_eq!(
            outcome
                .document
                .field("archive:ustar")
                .unwrap()
                .value
                .display(),
            "true"
        );
    }

    // 7z magic test with inline bytes
    #[test]
    fn test_7z_magic_parsing() {
        let mut header = vec![
            0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, // signature
            0x00, 0x04, // major=0, minor=4
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // next header offset (0)
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // next header size (0)
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // next header crc (0)
        ];
        // Add start header at offset 32: size 4 (LE)
        header[12..20].copy_from_slice(&4u64.to_le_bytes());

        let input = file_input_from_parts(
            PathBuf::from("test.7z"),
            "application/x-7z-compressed".to_string(),
            header.len() as u64,
            header,
            None,
            None,
            None,
            None,
        );
        let e = SevenZipExtractor;
        let outcome = e.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        assert_eq!(
            outcome
                .document
                .field("7z:version")
                .unwrap()
                .value
                .display(),
            "0.4"
        );
        assert_eq!(
            outcome
                .document
                .field("7z:start_header_size")
                .unwrap()
                .value
                .display(),
            "4"
        );
    }

    // Integration test: create a real ZIP with tempfile
    #[test]
    fn test_zip_real_archive() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path().to_path_buf();
        {
            let file = File::create(&path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::FileOptions::<()>::default();
            zip.start_file("a.txt", options).unwrap();
            zip.write_all(b"hello").unwrap();
            zip.start_file("b.txt", options).unwrap();
            zip.write_all(b"world").unwrap();
            zip.finish().unwrap();
        }

        let header = std::fs::read(&path).unwrap();
        let input = file_input_from_parts(
            path,
            "application/zip".to_string(),
            header.len() as u64,
            header[..256.min(header.len())].to_vec(),
            None,
            None,
            None,
            None,
        );
        let e = ZipExtractor;
        let outcome = e.extract(&input);
        assert_eq!(outcome.status, ExtractionStatus::Supported);
        assert_eq!(
            outcome
                .document
                .field("archive:entry_count")
                .unwrap()
                .value
                .display(),
            "2"
        );
        let entries = outcome.document.field("archive:entries").unwrap();
        if let MetadataValue::Array(arr) = &entries.value {
            assert_eq!(arr.len(), 2);
            if let MetadataValue::Array(e1) = &arr[0] {
                assert_eq!(e1[0].display(), "a.txt");
                assert_eq!(e1[1].display(), "5");
            }
        }
    }

    #[test]
    fn zip_entry_cap_truncates_and_warns() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path().to_path_buf();
        {
            let file = File::create(&path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::FileOptions::<()>::default();
            for i in 0..(MAX_ZIP_ENTRIES + 5) {
                zip.start_file(format!("f{i}.txt"), options).unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.finish().unwrap();
        }

        let header = std::fs::read(&path).unwrap();
        let input = file_input_from_parts(
            path,
            "application/zip".to_string(),
            header.len() as u64,
            header[..256.min(header.len())].to_vec(),
            None,
            None,
            None,
            None,
        );
        let outcome = ZipExtractor.extract(&input);
        assert_eq!(
            outcome
                .document
                .field("archive:entry_count")
                .unwrap()
                .value
                .display(),
            MAX_ZIP_ENTRIES.to_string()
        );
        assert!(outcome
            .document
            .diagnostics
            .iter()
            .any(|d| d.message.contains("truncated")));
    }
}
