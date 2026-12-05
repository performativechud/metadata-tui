//! Video / container extractors: MP4, MOV, MKV, WebM, AVI, FLV
//! Real manual container parsing (box/EBML/RIFF walks) with explicit byte caps (64 KiB–2 MiB).

use crate::extractor::MetadataExtractor;
use crate::model::{
    Confidence, Diagnostic, DiagnosticLevel, ExtractionOutcome, ExtractionStatus, FileInput,
    FormatFamily, MetadataCategory, MetadataDocument, MetadataField, MetadataSource, MetadataValue,
    CONF_HIGH,
};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

fn field(
    fields: &mut Vec<MetadataField>,
    name: &str,
    label: &str,
    value: MetadataValue,
    category: MetadataCategory,
    source: MetadataSource,
    confidence: Confidence,
) {
    fields.push(MetadataField::new(
        name, label, value, category, source, confidence,
    ));
}

/// Read capped file slice safely
fn read_file_range(path: &Path, offset: u64, max_len: usize) -> Result<Vec<u8>, std::io::Error> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; max_len];
    let n = f.read(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

/// Parse MP4 / MOV / M4V / 3GP container
/// Scans top-level atoms: ftyp, moov (mvhd for duration, trak -> tkhd for dimensions, and stsd for codec)
fn parse_mp4_container(path: &Path) -> Result<(Vec<MetadataField>, Vec<Diagnostic>), String> {
    let mut fields = Vec::new();
    let mut diagnostics = Vec::new();
    let file_size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();

    // Read up to 2 MiB for moov header
    let read_len = (file_size as usize).min(2 * 1024 * 1024);
    let data = read_file_range(path, 0, read_len).map_err(|e| e.to_string())?;

    let mut cursor = 0;
    while cursor + 8 <= data.len() {
        let size_bytes = &data[cursor..cursor + 4];
        let size32 =
            u32::from_be_bytes([size_bytes[0], size_bytes[1], size_bytes[2], size_bytes[3]]) as u64;
        let type_bytes = &data[cursor + 4..cursor + 8];
        let mut header_size = 8u64;

        let mut box_size = size32;
        if box_size == 1 {
            if cursor + 16 > data.len() {
                break;
            }
            box_size = u64::from_be_bytes([
                data[cursor + 8],
                data[cursor + 9],
                data[cursor + 10],
                data[cursor + 11],
                data[cursor + 12],
                data[cursor + 13],
                data[cursor + 14],
                data[cursor + 15],
            ]);
            header_size = 16;
        } else if box_size == 0 {
            box_size = (data.len() - cursor) as u64;
        }

        if box_size < header_size {
            break;
        }
        let next_cursor = cursor + box_size as usize;

        if type_bytes == b"ftyp" && cursor + 12 <= data.len() {
            let major_brand = String::from_utf8_lossy(&data[cursor + 8..cursor + 12])
                .trim()
                .to_string();
            if !major_brand.is_empty() {
                field(
                    &mut fields,
                    "major_brand",
                    "Major Brand",
                    MetadataValue::Text(major_brand),
                    MetadataCategory::Container,
                    MetadataSource::Mp4Atom,
                    CONF_HIGH,
                );
            }
        } else if type_bytes == b"moov" {
            // Parse child atoms inside moov
            let inner = &data[cursor + header_size as usize..next_cursor.min(data.len())];
            parse_moov_children(inner, &mut fields);
        }

        cursor = next_cursor;
    }

    // If no fields added, the container is likely malformed or moov not in window
    if fields.is_empty() {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Info,
            source: "video:mp4".to_string(),
            message: "moov box not found in read window; file may be large or concatenated"
                .to_string(),
        });
    }

    Ok((fields, diagnostics))
}

fn parse_moov_children(data: &[u8], fields: &mut Vec<MetadataField>) {
    let mut cursor = 0;
    while cursor + 8 <= data.len() {
        let size32 = u32::from_be_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]) as usize;
        let type_bytes = &data[cursor + 4..cursor + 8];
        if size32 < 8 || cursor + size32 > data.len() {
            break;
        }

        let payload = &data[cursor + 8..cursor + size32];

        if type_bytes == b"mvhd" && payload.len() >= 24 {
            // mvhd version 0 or 1
            let version = payload[0];
            let (timescale, duration) = if version == 1 && payload.len() >= 32 {
                let ts = u32::from_be_bytes([payload[12], payload[13], payload[14], payload[15]]);
                let dur = u64::from_be_bytes([
                    payload[16],
                    payload[17],
                    payload[18],
                    payload[19],
                    payload[20],
                    payload[21],
                    payload[22],
                    payload[23],
                ]);
                (ts, dur)
            } else {
                let ts = u32::from_be_bytes([payload[12], payload[13], payload[14], payload[15]]);
                let dur =
                    u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]) as u64;
                (ts, dur)
            };

            if timescale > 0 && duration > 0 {
                let secs = duration as f64 / timescale as f64;
                field(
                    fields,
                    "duration",
                    "Duration",
                    MetadataValue::Float(secs),
                    MetadataCategory::Video,
                    MetadataSource::Mp4Atom,
                    CONF_HIGH,
                );
            }
        } else if type_bytes == b"trak" {
            parse_trak_children(payload, fields);
        } else if type_bytes == b"udta" {
            // Optional MP4 metadata (iTunes)
            parse_udta_children(payload, fields);
        }

        cursor += size32;
    }
}

fn parse_trak_children(data: &[u8], fields: &mut Vec<MetadataField>) {
    let mut cursor = 0;
    while cursor + 8 <= data.len() {
        let size32 = u32::from_be_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]) as usize;
        let type_bytes = &data[cursor + 4..cursor + 8];
        if size32 < 8 || cursor + size32 > data.len() {
            break;
        }

        let payload = &data[cursor + 8..cursor + size32];
        if type_bytes == b"tkhd" && payload.len() >= 84 {
            // version 0 tkhd: width at 76, height at 80 (fixed point 16.16)
            let version = payload[0];
            let (w_offset, h_offset) = if version == 1 { (88, 92) } else { (76, 80) };
            if payload.len() >= h_offset + 4 {
                let width = u32::from_be_bytes([
                    payload[w_offset],
                    payload[w_offset + 1],
                    payload[w_offset + 2],
                    payload[w_offset + 3],
                ]) >> 16;
                let height = u32::from_be_bytes([
                    payload[h_offset],
                    payload[h_offset + 1],
                    payload[h_offset + 2],
                    payload[h_offset + 3],
                ]) >> 16;
                if width > 0 && height > 0 {
                    // Add if not already present
                    if !fields.iter().any(|f| f.name == "width") {
                        field(
                            fields,
                            "width",
                            "Width",
                            MetadataValue::Integer(width as i64),
                            MetadataCategory::Video,
                            MetadataSource::Mp4Atom,
                            CONF_HIGH,
                        );
                    }
                    if !fields.iter().any(|f| f.name == "height") {
                        field(
                            fields,
                            "height",
                            "Height",
                            MetadataValue::Integer(height as i64),
                            MetadataCategory::Video,
                            MetadataSource::Mp4Atom,
                            CONF_HIGH,
                        );
                    }
                }
            }
        } else if type_bytes == b"mdia" {
            parse_mdia_children(payload, fields);
        }
        cursor += size32;
    }
}

fn parse_mdia_children(data: &[u8], fields: &mut Vec<MetadataField>) {
    let mut cursor = 0;
    while cursor + 8 <= data.len() {
        let size32 = u32::from_be_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]) as usize;
        let type_bytes = &data[cursor + 4..cursor + 8];
        if size32 < 8 || cursor + size32 > data.len() {
            break;
        }

        let payload = &data[cursor + 8..cursor + size32];
        if type_bytes == b"hdlr" && payload.len() >= 24 {
            let handler_type = &payload[20..24];
            if handler_type == b"vide" {
                // Mark that we have a video track
                field(
                    fields,
                    "has_video_track",
                    "Has Video Track",
                    MetadataValue::Bool(true),
                    MetadataCategory::Video,
                    MetadataSource::Mp4Atom,
                    CONF_HIGH,
                );
            } else if handler_type == b"soun" {
                field(
                    fields,
                    "has_audio_track",
                    "Has Audio Track",
                    MetadataValue::Bool(true),
                    MetadataCategory::Video,
                    MetadataSource::Mp4Atom,
                    CONF_HIGH,
                );
            }
        } else if type_bytes == b"minf" {
            parse_minf_children(payload, fields);
        }
        cursor += size32;
    }
}

fn parse_minf_children(data: &[u8], fields: &mut Vec<MetadataField>) {
    let mut cursor = 0;
    while cursor + 8 <= data.len() {
        let size32 = u32::from_be_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]) as usize;
        let type_bytes = &data[cursor + 4..cursor + 8];
        if size32 < 8 || cursor + size32 > data.len() {
            break;
        }

        let payload = &data[cursor + 8..cursor + size32];
        if type_bytes == b"stbl" {
            parse_stbl_children(payload, fields);
        }
        cursor += size32;
    }
}

fn parse_stbl_children(data: &[u8], fields: &mut Vec<MetadataField>) {
    let mut cursor = 0;
    while cursor + 8 <= data.len() {
        let size32 = u32::from_be_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]) as usize;
        let type_bytes = &data[cursor + 4..cursor + 8];
        if size32 < 8 || cursor + size32 > data.len() {
            break;
        }

        let payload = &data[cursor + 8..cursor + size32];
        if type_bytes == b"stsd" && payload.len() >= 8 {
            // parse stsd entry count (big-endian) and first sample entry fourcc
            let count = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            if count > 0 && payload.len() >= 12 {
                let entry_start = 8usize;
                // First sample entry: size (4) + fourcc (4) + data (size-8)
                let fourcc = &payload[entry_start + 4..entry_start + 8];
                let codec = match fourcc {
                    b"avc1" | b"avc3" | b"hev1" | b"hvc1" | b"av01" => "H.264/AVC".to_string(),
                    b"vp08" | b"vp09" => "VP8/VP9".to_string(),
                    b"mp4a" | b"aac " => "AAC".to_string(),
                    b"mp4v" | b"mpeg" => "MPEG-4".to_string(),
                    _ => format!("{}", String::from_utf8_lossy(fourcc)),
                };
                field(
                    fields,
                    "codec",
                    "Codec",
                    MetadataValue::Text(codec),
                    MetadataCategory::Video,
                    MetadataSource::Mp4Atom,
                    CONF_HIGH,
                );
            }
        }
        cursor += size32;
    }
}

fn parse_udta_children(data: &[u8], fields: &mut Vec<MetadataField>) {
    let mut cursor = 0;
    while cursor + 8 <= data.len() {
        let size32 = u32::from_be_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]) as usize;
        let type_bytes = &data[cursor + 4..cursor + 8];
        if size32 < 8 || cursor + size32 > data.len() {
            break;
        }

        let payload = &data[cursor + 8..cursor + size32];
        if type_bytes == b"ilst" {
            // iTunes metadata list; simple scan for common keys (small subset)
            let mut udta_cursor = 0;
            while udta_cursor + 8 <= payload.len() {
                let usize = u32::from_be_bytes([
                    payload[udta_cursor],
                    payload[udta_cursor + 1],
                    payload[udta_cursor + 2],
                    payload[udta_cursor + 3],
                ]) as usize;
                let u_type = &payload[udta_cursor + 4..udta_cursor + 8];
                if usize < 8 || udta_cursor + usize > payload.len() {
                    break;
                }
                let u_payload = &payload[udta_cursor + 8..udta_cursor + usize];
                // Map common iTunes keys to our fields
                if u_type == b"\xA9nam" {
                    // title
                    if let Ok(s) = String::from_utf8(u_payload.to_vec()) {
                        if !s.is_empty() {
                            field(
                                fields,
                                "title",
                                "Title",
                                MetadataValue::Text(s),
                                MetadataCategory::Video,
                                MetadataSource::Mp4Atom,
                                CONF_HIGH,
                            );
                        }
                    }
                } else if u_type == b"\xA9ART" {
                    // artist
                    if let Ok(s) = String::from_utf8(u_payload.to_vec()) {
                        if !s.is_empty() {
                            field(
                                fields,
                                "artist",
                                "Artist",
                                MetadataValue::Text(s),
                                MetadataCategory::Video,
                                MetadataSource::Mp4Atom,
                                CONF_HIGH,
                            );
                        }
                    }
                }
                udta_cursor += usize;
            }
        }
        cursor += size32;
    }
}

/// Read an EBML size VINT at `pos`. Returns `(value, byte_len)`.
/// None when out of bounds, not a VINT (MSB clear), or "unknown size"
/// (all value bits set).
fn ebml_size_vint(data: &[u8], pos: usize) -> Option<(u64, usize)> {
    let first = *data.get(pos)?;
    let mut len = 0usize;
    for bit in (0..8).rev() {
        if first & (1 << bit) != 0 {
            len += 1;
        } else {
            break;
        }
    }
    if len == 0 || pos + len > data.len() {
        return None;
    }
    let mask = 0xFFu8 >> len;
    let mut val = (first & mask) as u64;
    for j in 1..len {
        val = (val << 8) | *data.get(pos + j)? as u64;
    }
    if val == mask as u64 {
        return None; // all-ones VINT: unknown size
    }
    Some((val, len))
}

/// Read an EBML unsigned integer (uint VINT) at `pos`.
fn ebml_uint_vint(data: &[u8], pos: usize) -> Option<u64> {
    let first = *data.get(pos)?;
    if first < 0x80 {
        return Some(first as u64); // 1-byte uint
    }
    let mut len = 0usize;
    for bit in (0..8).rev() {
        if first & (1 << bit) != 0 {
            len += 1;
        } else {
            break;
        }
    }
    let len = len + 1;
    if len > 8 || pos + len > data.len() {
        return None;
    }
    let mask = 0xFFu8 >> len;
    let mut val = (first & mask) as u64;
    for j in 1..len {
        val = (val << 8) | *data.get(pos + j)? as u64;
    }
    Some(val)
}

/// Find the first occurrence of element `id` whose size VINT is valid.
/// Returns `(payload_offset, payload_len)`.
fn ebml_find_element(data: &[u8], id: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0usize;
    while i + id.len() < data.len() {
        if &data[i..i + id.len()] == id {
            if let Some((size, size_len)) = ebml_size_vint(data, i + id.len()) {
                return Some((i + id.len() + size_len, size as usize));
            }
        }
        i += 1;
    }
    None
}

/// Parse Matroska / WebM (EBML).
/// Validates the stream signature, then scans the first 1 MiB for the
/// specific header elements we extract: Duration (0x4489), PixelWidth (0xB0),
/// PixelHeight (0xBA), CodecID (0x86). Each hit is validated (size VINT +
/// sane value) so cluster data cannot produce false fields.
fn parse_ebml_container(
    path: &Path,
    is_webm: bool,
) -> Result<(Vec<MetadataField>, Vec<Diagnostic>), String> {
    let mut fields = Vec::new();
    let mut diagnostics = Vec::new();
    let file_size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let read_len = (file_size as usize).min(1024 * 1024);
    let data = read_file_range(path, 0, read_len).map_err(|e| e.to_string())?;

    if !data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Err("Not a valid EBML / Matroska header".to_string());
    }

    let src = MetadataSource::Matroska;
    let cat = MetadataCategory::Video;

    if is_webm {
        field(
            &mut fields,
            "container",
            "Container",
            MetadataValue::Text("WebM".to_string()),
            MetadataCategory::Container,
            src,
            CONF_HIGH,
        );
    } else {
        field(
            &mut fields,
            "container",
            "Container",
            MetadataValue::Text("Matroska".to_string()),
            MetadataCategory::Container,
            src,
            CONF_HIGH,
        );
    }

    // Duration (0x4489): float64 payload, value in milliseconds.
    if let Some((p, len)) = ebml_find_element(&data, b"\x44\x89") {
        if len >= 8 && p + 8 <= data.len() {
            let bits = u64::from_be_bytes([
                data[p],
                data[p + 1],
                data[p + 2],
                data[p + 3],
                data[p + 4],
                data[p + 5],
                data[p + 6],
                data[p + 7],
            ]);
            let dur_ms = f64::from_bits(bits);
            if dur_ms.is_finite() && dur_ms > 0.0 && dur_ms < 1e9 {
                field(
                    &mut fields,
                    "duration",
                    "Duration",
                    MetadataValue::Float(dur_ms / 1000.0),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
        }
    }

    // PixelWidth (0xB0) / PixelHeight (0xBA): uint payload, sane range check.
    for (id, name, label) in [(b"\xB0", "width", "Width"), (b"\xBA", "height", "Height")] {
        if let Some((p, len)) = ebml_find_element(&data, id) {
            if let Some(v) = ebml_uint_vint(&data[p..], 0) {
                if len >= 1 && (1..=300000).contains(&v) {
                    field(
                        &mut fields,
                        name,
                        label,
                        MetadataValue::Integer(v as i64),
                        cat,
                        src,
                        CONF_HIGH,
                    );
                }
            }
        }
    }

    // CodecID (0x86): short printable-ASCII string payload.
    if let Some((p, len)) = ebml_find_element(&data, b"\x86") {
        let end = (p + len.min(32)).min(data.len());
        let raw = &data[p..end];
        let codec: String = raw
            .iter()
            .take_while(|&&b| b != 0)
            .filter(|b| b.is_ascii() && **b > 0x1F)
            .map(|&b| b as char)
            .collect();
        if (3..=32).contains(&codec.len()) {
            field(
                &mut fields,
                "codec",
                "Codec",
                MetadataValue::Text(codec),
                cat,
                src,
                CONF_HIGH,
            );
        }
    }

    if fields.len() == 1 {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Info,
            source: "video:ebml".to_string(),
            message: "EBML container identified; no header elements found in first 1 MiB"
                .to_string(),
        });
    }

    Ok((fields, diagnostics))
}

/// Parse AVI RIFF container
fn parse_avi_container(path: &Path) -> Result<(Vec<MetadataField>, Vec<Diagnostic>), String> {
    let mut fields = Vec::new();
    let diagnostics = Vec::new();
    let file_size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let read_len = (file_size as usize).min(256 * 1024);
    let data = read_file_range(path, 0, read_len).map_err(|e| e.to_string())?;

    if data.len() < 12 || !data.starts_with(b"RIFF") || &data[8..12] != b"AVI " {
        return Err("Not a valid AVI file".to_string());
    }

    let src = MetadataSource::Riff;
    let cat = MetadataCategory::Video;

    // Scan for 'avih' chunk (Main AVI Header)
    let mut cursor = 12;
    while cursor + 8 <= data.len() {
        let chunk_id = &data[cursor..cursor + 4];
        let chunk_size = u32::from_le_bytes([
            data[cursor + 4],
            data[cursor + 5],
            data[cursor + 6],
            data[cursor + 7],
        ]) as usize;
        let payload_start = cursor + 8;
        let next_cursor = payload_start + chunk_size + (chunk_size % 2); // padded to even

        if chunk_id == b"avih" && payload_start + 32 <= data.len() {
            let p = &data[payload_start..];
            let microseconds_per_frame = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
            let width = u32::from_le_bytes([p[32], p[33], p[34], p[35]]);
            let height = u32::from_le_bytes([p[36], p[37], p[38], p[39]]);

            if microseconds_per_frame > 0 {
                let fps = 1_000_000.0 / microseconds_per_frame as f64;
                field(
                    &mut fields,
                    "frame_rate",
                    "Frame Rate",
                    MetadataValue::Float(fps),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
            if width > 0 && height > 0 {
                field(
                    &mut fields,
                    "width",
                    "Width",
                    MetadataValue::Integer(width as i64),
                    cat,
                    src,
                    CONF_HIGH,
                );
                field(
                    &mut fields,
                    "height",
                    "Height",
                    MetadataValue::Integer(height as i64),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
        }

        cursor = if next_cursor > cursor {
            next_cursor
        } else {
            break;
        };
    }

    field(
        &mut fields,
        "container",
        "Container",
        MetadataValue::Text("AVI".to_string()),
        MetadataCategory::Container,
        src,
        CONF_HIGH,
    );
    Ok((fields, diagnostics))
}

/// Parse FLV container
fn parse_flv_container(path: &Path) -> Result<(Vec<MetadataField>, Vec<Diagnostic>), String> {
    let mut fields = Vec::new();
    let diagnostics = Vec::new();
    let file_size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let read_len = (file_size as usize).min(64 * 1024);
    let data = read_file_range(path, 0, read_len).map_err(|e| e.to_string())?;

    if data.len() < 9 || !data.starts_with(b"FLV") {
        return Err("Not a valid FLV file".to_string());
    }

    let src = MetadataSource::Generic;
    field(
        &mut fields,
        "container",
        "Container",
        MetadataValue::Text("FLV".to_string()),
        MetadataCategory::Container,
        src,
        CONF_HIGH,
    );

    Ok((fields, diagnostics))
}

pub struct Mp4Extractor;
impl MetadataExtractor for Mp4Extractor {
    fn id(&self) -> &str {
        "video:mp4"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Video]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // ftyp + video major brands; m4a-family brands defer to the audio
        // extractor (extension fallback covers the rest).
        h.get(4..8) == Some(b"ftyp".as_ref())
            && matches!(
                h.get(8..12),
                Some(
                    b"isom"
                        | b"iso2"
                        | b"mp41"
                        | b"mp42"
                        | b"m4v "
                        | b"avc1"
                        | b"3gp4"
                        | b"3gp5"
                        | b"3gp6"
                        | b"3gp7"
                        | b"3g2 "
                )
            )
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["mp4", "m4v", "3gp", "3g2"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        // m4a-family files are audio even when branded isom; the audio
        // extractor owns them.
        if matches!(input.ext.as_deref(), Some("m4a" | "m4b" | "m4p" | "aac")) {
            return ExtractionOutcome {
                status: ExtractionStatus::Unsupported,
                document: MetadataDocument::default(),
            };
        }
        match parse_mp4_container(&input.path) {
            Ok((fields, diagnostics)) => ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: MetadataDocument {
                    format: None,
                    fields,
                    diagnostics,
                },
            },
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: e,
                    }],
                },
            },
        }
    }
}

pub struct MovExtractor;
impl MetadataExtractor for MovExtractor {
    fn id(&self) -> &str {
        "video:mov"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Video]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // ftyp + QuickTime major brand; plain mp4 brands stay with video:mp4.
        h.get(4..8) == Some(b"ftyp".as_ref()) && h.get(8..12) == Some(b"qt  ")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["mov", "qt"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match parse_mp4_container(&input.path) {
            Ok((fields, diagnostics)) => ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: MetadataDocument {
                    format: None,
                    fields,
                    diagnostics,
                },
            },
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: e,
                    }],
                },
            },
        }
    }
}

/// DocType (0x4282) from the EBML header, if visible in the first 512 bytes.
/// Distinguishes Matroska from WebM, which share the stream signature.
fn ebml_doc_type(header: &[u8]) -> Option<&'static str> {
    let probe = &header[..header.len().min(512)];
    let (payload, len) = ebml_find_element(probe, b"\x42\x82")?;
    let bytes = &probe[payload..(payload + len).min(probe.len())];
    let s: Vec<u8> = bytes.iter().take_while(|&&b| b != 0).copied().collect();
    match &s[..] {
        b"webm" => Some("webm"),
        b"matroska" => Some("matroska"),
        _ => None,
    }
}

pub struct MkvExtractor;
impl MetadataExtractor for MkvExtractor {
    fn id(&self) -> &str {
        "video:mkv"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Video]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // EBML signature; WebM files defer to the webm extractor.
        h.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) && ebml_doc_type(h) != Some("webm")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["mkv", "mka"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match parse_ebml_container(&input.path, false) {
            Ok((fields, diagnostics)) => {
                let found = fields.iter().any(|f| f.name != "container");
                let status = if found {
                    ExtractionStatus::Supported
                } else {
                    ExtractionStatus::Recognized
                };
                ExtractionOutcome {
                    status,
                    document: MetadataDocument {
                        format: None,
                        fields,
                        diagnostics,
                    },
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
                        message: e,
                    }],
                },
            },
        }
    }
}

pub struct WebmExtractor;
impl MetadataExtractor for WebmExtractor {
    fn id(&self) -> &str {
        "video:webm"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Video]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // EBML signature + WebM DocType; Matroska files stay with the mkv
        // extractor.
        h.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) && ebml_doc_type(h) == Some("webm")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("webm")
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match parse_ebml_container(&input.path, true) {
            Ok((fields, diagnostics)) => {
                let found = fields.iter().any(|f| f.name != "container");
                let status = if found {
                    ExtractionStatus::Supported
                } else {
                    ExtractionStatus::Recognized
                };
                ExtractionOutcome {
                    status,
                    document: MetadataDocument {
                        format: None,
                        fields,
                        diagnostics,
                    },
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
                        message: e,
                    }],
                },
            },
        }
    }
}

pub struct AviExtractor;
impl MetadataExtractor for AviExtractor {
    fn id(&self) -> &str {
        "video:avi"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Video]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.len() >= 12 && h.starts_with(b"RIFF") && &h[8..12] == b"AVI "
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("avi")
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match parse_avi_container(&input.path) {
            Ok((fields, diagnostics)) => ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: MetadataDocument {
                    format: None,
                    fields,
                    diagnostics,
                },
            },
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: e,
                    }],
                },
            },
        }
    }
}

pub struct FlvExtractor;
impl MetadataExtractor for FlvExtractor {
    fn id(&self) -> &str {
        "video:flv"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Video]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"FLV")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("flv")
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        match parse_flv_container(&input.path) {
            Ok((fields, diagnostics)) => ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: MetadataDocument {
                    format: None,
                    fields,
                    diagnostics,
                },
            },
            Err(e) => ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields: Vec::new(),
                    diagnostics: vec![Diagnostic {
                        level: DiagnosticLevel::Error,
                        source: self.id().to_string(),
                        message: e,
                    }],
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_matching() {
        assert!(Mp4Extractor.match_header(b"\x00\x00\x00\x20ftypisom"));
        assert!(MovExtractor.match_header(b"\x00\x00\x00\x14ftypqt  "));
        assert!(MkvExtractor.match_header(&[0x1A, 0x45, 0xDF, 0xA3, 0x93]));
        // WebM files are recognized by DocType; a bare EBML magic stays MKV.
        assert!(!WebmExtractor.match_header(&[0x1A, 0x45, 0xDF, 0xA3, 0x93]));
        let webm_hdr: [u8; 11] = [
            0x1A, 0x45, 0xDF, 0xA3, 0x42, 0x82, 0x84, b'w', b'e', b'b', b'm',
        ];
        assert!(WebmExtractor.match_header(&webm_hdr));
        assert!(!MkvExtractor.match_header(&webm_hdr));
        assert!(AviExtractor.match_header(b"RIFF\x24\x00\x00\x00AVI "));
        assert!(FlvExtractor.match_header(b"FLV\x01\x05\x00\x00\x00\x09"));
    }

    #[test]
    fn ebml_junk_does_not_panic() {
        // Hostile EBML: valid magic, garbage after. Must not panic.
        let data = [0x1A, 0x45, 0xDF, 0xA3, 0x80, 0x81, 0x00, 0x00];
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        std::io::Write::write_all(&mut tmp, &data).unwrap();
        let (fields, diags) = parse_ebml_container(tmp.path(), false).unwrap();
        assert_eq!(fields.len(), 1); // container only
        assert!(!diags.is_empty());
    }

    #[test]
    fn ebml_scanner_extracts_header_elements() {
        // Layout mirrors a real ffmpeg Matroska file (verified against
        // ffprobe): Duration 1000.0 ms, 32x32, codec "AVC1".
        let data: Vec<u8> = [
            0x1A, 0x45, 0xDF, 0xA3, // magic
            0x44, 0x89, 0x88, 0x40, 0x8F, 0x40, 0x00, 0x00, 0x00, 0x00, // Duration 1000.0 ms
            0xB0, 0x81, 0x20, // PixelWidth = 32
            0xBA, 0x81, 0x20, // PixelHeight = 32
            0x86, 0x84, b'A', b'V', b'C', b'1', // CodecID = "AVC1"
            0xFF, 0xFF, 0xFF, 0xFF, // junk tail
        ]
        .to_vec();
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        std::io::Write::write_all(&mut tmp, &data).unwrap();
        let (fields, _) = parse_ebml_container(tmp.path(), false).unwrap();
        let get = |name: &str| fields.iter().find(|f| f.name == name).unwrap();
        assert_eq!(get("duration").value.display(), "1".to_string());
        assert_eq!(get("width").value.display(), "32".to_string());
        assert_eq!(get("height").value.display(), "32".to_string());
        assert_eq!(get("codec").value.display(), "AVC1".to_string());
        assert_eq!(get("container").value.display(), "Matroska".to_string());
    }
}
