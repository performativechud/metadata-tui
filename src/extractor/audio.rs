//! Audio extractors: MP3, FLAC, OGG, WAV, AIFF, M4A/AAC
//! Real implementations using lofty 0.22 for tags + audio properties.

use crate::extractor::MetadataExtractor;
use crate::model::{
    Confidence, Diagnostic, DiagnosticLevel, ExtractionOutcome, ExtractionStatus, FileInput,
    FormatFamily, MetadataCategory, MetadataDocument, MetadataField, MetadataSource, MetadataValue,
    CONF_HIGH,
};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::ItemKey;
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

/// Extract text tags from a lofty `Tag` into content fields.
fn extract_tags(
    tag: &lofty::tag::Tag,
    source: MetadataSource,
    category: MetadataCategory,
    fields: &mut Vec<MetadataField>,
) {
    // Use get_string for text fields
    let text_keys: &[(&str, &str, ItemKey)] = &[
        ("title", "Title", ItemKey::TrackTitle),
        ("artist", "Artist", ItemKey::TrackArtist),
        ("album", "Album", ItemKey::AlbumTitle),
        ("album_artist", "Album Artist", ItemKey::AlbumArtist),
        ("composer", "Composer", ItemKey::Composer),
        ("genre", "Genre", ItemKey::Genre),
        ("year", "Year", ItemKey::Year),
        ("comment", "Comment", ItemKey::Comment),
        ("lyrics", "Lyrics", ItemKey::Lyrics),
        ("copyright", "Copyright", ItemKey::CopyrightMessage),
    ];

    for (name, label, key) in text_keys {
        if let Some(txt) = tag.get_string(key) {
            if !txt.is_empty() {
                field(
                    fields,
                    name,
                    label,
                    MetadataValue::Text(txt.to_string()),
                    category,
                    source,
                    CONF_HIGH,
                );
            }
        }
    }

    // Track number / total
    if let Some(n) = tag.get_string(&ItemKey::TrackNumber) {
        if let Ok(num) = n.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "track",
                    "Track",
                    MetadataValue::Integer(num as i64),
                    category,
                    source,
                    CONF_HIGH,
                );
            }
        }
    }
    if let Some(t) = tag.get_string(&ItemKey::TrackTotal) {
        if let Ok(num) = t.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "track_total",
                    "Total Tracks",
                    MetadataValue::Integer(num as i64),
                    category,
                    source,
                    CONF_HIGH,
                );
            }
        }
    }

    // Disc number / total
    if let Some(n) = tag.get_string(&ItemKey::DiscNumber) {
        if let Ok(num) = n.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "disc",
                    "Disc",
                    MetadataValue::Integer(num as i64),
                    category,
                    source,
                    CONF_HIGH,
                );
            }
        }
    }
    if let Some(t) = tag.get_string(&ItemKey::DiscTotal) {
        if let Ok(num) = t.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "disc_total",
                    "Total Discs",
                    MetadataValue::Integer(num as i64),
                    category,
                    source,
                    CONF_HIGH,
                );
            }
        }
    }

    // Pictures
    let pics = tag.pictures();
    if !pics.is_empty() {
        field(
            fields,
            "picture_count",
            "Embedded Pictures",
            MetadataValue::Integer(pics.len() as i64),
            category,
            source,
            CONF_HIGH,
        );
    }
}

/// Extract audio properties (bitrate, sample rate, etc.)
fn extract_properties(props: &lofty::properties::FileProperties, fields: &mut Vec<MetadataField>) {
    let duration = props.duration();
    if duration.as_secs_f64() > 0.0 {
        field(
            fields,
            "duration",
            "Duration",
            MetadataValue::Float(duration.as_secs_f64()),
            MetadataCategory::Audio,
            MetadataSource::Generic,
            CONF_HIGH,
        );
    }

    if let Some(bitrate) = props.overall_bitrate() {
        if bitrate > 0 {
            field(
                fields,
                "bitrate",
                "Overall Bitrate",
                MetadataValue::Integer(bitrate as i64),
                MetadataCategory::Audio,
                MetadataSource::Generic,
                CONF_HIGH,
            );
        }
    }

    if let Some(audio_bitrate) = props.audio_bitrate() {
        if audio_bitrate > 0 {
            field(
                fields,
                "audio_bitrate",
                "Audio Bitrate",
                MetadataValue::Integer(audio_bitrate as i64),
                MetadataCategory::Audio,
                MetadataSource::Generic,
                CONF_HIGH,
            );
        }
    }

    if let Some(sample_rate) = props.sample_rate() {
        if sample_rate > 0 {
            field(
                fields,
                "sample_rate",
                "Sample Rate",
                MetadataValue::Integer(sample_rate as i64),
                MetadataCategory::Audio,
                MetadataSource::Generic,
                CONF_HIGH,
            );
        }
    }

    if let Some(channels) = props.channels() {
        if channels > 0 {
            field(
                fields,
                "channels",
                "Channels",
                MetadataValue::Integer(channels as i64),
                MetadataCategory::Audio,
                MetadataSource::Generic,
                CONF_HIGH,
            );
        }
    }

    if let Some(bit_depth) = props.bit_depth() {
        if bit_depth > 0 {
            field(
                fields,
                "bit_depth",
                "Bit Depth",
                MetadataValue::Integer(bit_depth as i64),
                MetadataCategory::Audio,
                MetadataSource::Generic,
                CONF_HIGH,
            );
        }
    }
}

fn probe_file(path: &Path) -> Result<lofty::file::TaggedFile, lofty::error::LoftyError> {
    Probe::open(path)?.read()
}

fn run_extract(id: &str, input: &FileInput, source: MetadataSource) -> ExtractionOutcome {
    let mut fields = Vec::new();
    let mut diagnostics = Vec::new();

    match probe_file(&input.path) {
        Ok(tagged) => {
            let cat = if id.starts_with("audio") {
                MetadataCategory::Audio
            } else {
                MetadataCategory::Video
            };
            let tag_source = if id == "audio:m4a" {
                MetadataSource::Mp4Atom
            } else {
                source
            };

            if id == "audio:m4a" {
                for tag in tagged.tags() {
                    extract_mp4_tags(tag, &mut fields);
                }
            } else {
                for tag in tagged.tags() {
                    extract_tags(tag, tag_source, cat, &mut fields);
                }
            }

            extract_properties(tagged.properties(), &mut fields);

            ExtractionOutcome {
                status: ExtractionStatus::Supported,
                document: MetadataDocument {
                    format: None,
                    fields,
                    diagnostics,
                },
            }
        }
        Err(e) => {
            diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Error,
                source: id.to_string(),
                message: format!("parse failed: {e}"),
            });
            ExtractionOutcome {
                status: ExtractionStatus::Corrupt,
                document: MetadataDocument {
                    format: None,
                    fields,
                    diagnostics,
                },
            }
        }
    }
}

pub struct Mp3Extractor;
impl MetadataExtractor for Mp3Extractor {
    fn id(&self) -> &str {
        "audio:mp3"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Audio]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"ID3") || (h.len() >= 2 && h[0] == 0xFF && (h[1] & 0xE0) == 0xE0)
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["mp3", "mp2", "mpa"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        run_extract(self.id(), input, MetadataSource::Id3)
    }
}

pub struct FlacExtractor;
impl MetadataExtractor for FlacExtractor {
    fn id(&self) -> &str {
        "audio:flac"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Audio]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"fLaC")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ext.eq_ignore_ascii_case("flac")
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        run_extract(self.id(), input, MetadataSource::Vorbis)
    }
}

pub struct OggExtractor;
impl MetadataExtractor for OggExtractor {
    fn id(&self) -> &str {
        "audio:ogg"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Audio]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.starts_with(b"OggS")
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["ogg", "oga", "opus", "spx"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        run_extract(self.id(), input, MetadataSource::Vorbis)
    }
}

pub struct WavExtractor;
impl MetadataExtractor for WavExtractor {
    fn id(&self) -> &str {
        "audio:wav"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Audio]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.len() >= 12 && h.starts_with(b"RIFF") && &h[8..12] == b"WAVE"
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["wav", "wave"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        run_extract(self.id(), input, MetadataSource::Riff)
    }
}

pub struct AiffExtractor;
impl MetadataExtractor for AiffExtractor {
    fn id(&self) -> &str {
        "audio:aiff"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Audio]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        h.len() >= 12 && h.starts_with(b"FORM") && &h[8..12] == b"AIFF"
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["aiff", "aif"].iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        run_extract(self.id(), input, MetadataSource::Riff)
    }
}

pub struct M4aExtractor;
impl MetadataExtractor for M4aExtractor {
    fn id(&self) -> &str {
        "audio:m4a"
    }
    fn families(&self) -> &'static [FormatFamily] {
        &[FormatFamily::Audio]
    }
    fn match_header(&self, h: &[u8]) -> bool {
        // ftyp + M4A major brand; isom-branded files fall back to extension.
        h.get(4..8) == Some(b"ftyp".as_ref()) && matches!(h.get(8..12), Some(b"M4A " | b"msau"))
    }
    fn match_extension(&self, ext: &str) -> bool {
        ["m4a", "m4b", "m4p", "aac"]
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
    }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        run_extract(self.id(), input, MetadataSource::Mp4Atom)
    }
}

fn extract_mp4_tags(tag: &lofty::tag::Tag, fields: &mut Vec<MetadataField>) {
    use lofty::tag::ItemKey;

    let src = MetadataSource::Mp4Atom;
    let cat = MetadataCategory::Audio;

    let text_mappings: &[(&str, &str, ItemKey)] = &[
        ("title", "Title", ItemKey::TrackTitle),
        ("artist", "Artist", ItemKey::TrackArtist),
        ("album_artist", "Album Artist", ItemKey::AlbumArtist),
        ("album", "Album", ItemKey::AlbumTitle),
        ("composer", "Composer", ItemKey::Composer),
        ("genre", "Genre", ItemKey::Genre),
        ("year", "Year", ItemKey::Year),
        ("comment", "Comment", ItemKey::Comment),
        ("lyrics", "Lyrics", ItemKey::Lyrics),
        ("copyright", "Copyright", ItemKey::CopyrightMessage),
    ];

    for (name, label, key) in text_mappings {
        if let Some(txt) = tag.get_string(key) {
            if !txt.is_empty() {
                field(
                    fields,
                    name,
                    label,
                    MetadataValue::Text(txt.to_string()),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
        }
    }

    // trkn / disk are (num, total)
    if let Some(n) = tag.get_string(&ItemKey::TrackNumber) {
        if let Ok(num) = n.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "track",
                    "Track",
                    MetadataValue::Integer(num as i64),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
        }
    }
    if let Some(t) = tag.get_string(&ItemKey::TrackTotal) {
        if let Ok(num) = t.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "track_total",
                    "Total Tracks",
                    MetadataValue::Integer(num as i64),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
        }
    }
    if let Some(n) = tag.get_string(&ItemKey::DiscNumber) {
        if let Ok(num) = n.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "disc",
                    "Disc",
                    MetadataValue::Integer(num as i64),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
        }
    }
    if let Some(t) = tag.get_string(&ItemKey::DiscTotal) {
        if let Ok(num) = t.parse::<u32>() {
            if num > 0 {
                field(
                    fields,
                    "disc_total",
                    "Total Discs",
                    MetadataValue::Integer(num as i64),
                    cat,
                    src,
                    CONF_HIGH,
                );
            }
        }
    }
}
