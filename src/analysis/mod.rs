//! Advanced metadata analysis: comparison, timeline, duplicate detection,
//! stripping assessment. Pure functions, no I/O, no panics.
//!
//! Lead: wire into `lib.rs` with `pub mod analysis;`.

use crate::model::{
    Comparison, DuplicateGroup, FieldDiff, FormatFamily, MetadataCategory, MetadataDocument,
    MetadataField, MetadataSource, MetadataValue, StrippingFinding, Timeline, TimelineEvent,
    CONF_LOW, CONF_MED,
};
use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;

/// Assessment of potential metadata stripping with graded findings.
/// Defined here because `model` has `StrippingFinding` but no assessment
/// container; report to lead for optional move into `model`.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct StrippingAssessment {
    pub findings: Vec<StrippingFinding>,
    /// Overall confidence that stripping occurred (max of finding confidences).
    pub overall_confidence: f32,
}

impl StrippingAssessment {
    fn add(&mut self, indicator: &str, explanation: &str, confidence: f32) {
        self.findings.push(StrippingFinding {
            indicator: indicator.to_string(),
            explanation: explanation.to_string(),
            confidence,
        });
        self.overall_confidence = self.overall_confidence.max(confidence);
    }
}

/// Compare two metadata documents field-by-field, keyed by (category, name).
/// `hash_match` is true only when both documents carry an identical
/// `hash:sha256` field. `gps_distance_km` when both expose lat/lon values.
pub fn compare_documents(a: &MetadataDocument, b: &MetadataDocument) -> Comparison {
    let mut map_a: HashMap<(MetadataCategory, &str), &MetadataField> = a
        .fields
        .iter()
        .map(|f| ((f.category, f.name.as_str()), f))
        .collect();
    let map_b: HashMap<(MetadataCategory, &str), &MetadataField> = b
        .fields
        .iter()
        .map(|f| ((f.category, f.name.as_str()), f))
        .collect();

    let mut only_in_a = Vec::new();
    let mut only_in_b = Vec::new();
    let mut changed = Vec::new();
    let mut identical = Vec::new();

    // Walk B's keys; keys only in A go to only_in_a.
    for (&(cat, name), fb) in &map_b {
        match map_a.remove(&(cat, name)) {
            Some(fa) => {
                let diff = FieldDiff {
                    name: name.to_string(),
                    label: fa.label.clone(),
                    category: cat,
                    value_a: Some(fa.value.display()),
                    value_b: Some(fb.value.display()),
                };
                if diff.value_a == diff.value_b {
                    identical.push(diff);
                } else {
                    changed.push(diff);
                }
            }
            None => only_in_b.push(FieldDiff {
                name: name.to_string(),
                label: fb.label.clone(),
                category: cat,
                value_a: None,
                value_b: Some(fb.value.display()),
            }),
        }
    }
    for &(cat, name) in map_a.keys() {
        let fa = map_a[&(cat, name)];
        only_in_a.push(FieldDiff {
            name: name.to_string(),
            label: fa.label.clone(),
            category: cat,
            value_a: Some(fa.value.display()),
            value_b: None,
        });
    }

    Comparison {
        only_in_a,
        only_in_b,
        changed,
        identical,
        hash_match: match (a.field("hash:sha256"), b.field("hash:sha256")) {
            (Some(fa), Some(fb)) => fa.value.display() == fb.value.display(),
            _ => false,
        },
        gps_distance_km: gps_distance_km(a, b),
    }
}

/// Merge filesystem times (created/modified/accessed) and content datetime
/// fields into one chronologically sorted timeline. Consecutive gaps are
/// appended to the later event's label. Content dates may predate fs times;
/// that is reported data, not an error.
///
/// Pinned signature said `crate::analyzer::FileInfo`; actual type is
/// `crate::FileInfo` (defined in `lib.rs`, not re-exported by analyzer).
pub fn build_timeline(doc: &MetadataDocument, file_info: &crate::FileInfo) -> Timeline {
    let mut events = Vec::with_capacity(8);

    let fs_events: &[(Option<DateTime<Utc>>, &str)] = &[
        (file_info.created, "File created (fs)"),
        (file_info.modified, "File modified (fs)"),
        (file_info.accessed, "File accessed (fs)"),
    ];
    for &(t, label) in fs_events {
        if let Some(t) = t {
            events.push(TimelineEvent {
                label: label.to_string(),
                source: "fs".to_string(),
                time: Some(t),
                raw: t.to_rfc3339(),
                tz_known: true,
            });
        }
    }

    // Content datetime fields: Timestamp category from embedded sources.
    // `MetadataSource` has no `Tags`/`Document` variants; the tag-bearing
    // sources are Id3/Vorbis/Mp4Atom/Matroska/Pdf/Ooxml/Odf plus Exif/Xmp/Iptc.
    const CONTENT_SOURCES: &[MetadataSource] = &[
        MetadataSource::Exif,
        MetadataSource::Xmp,
        MetadataSource::Iptc,
        MetadataSource::Id3,
        MetadataSource::Vorbis,
        MetadataSource::Mp4Atom,
        MetadataSource::Matroska,
        MetadataSource::Pdf,
        MetadataSource::Ooxml,
        MetadataSource::Odf,
    ];

    for f in &doc.fields {
        if f.category != MetadataCategory::Timestamp || !CONTENT_SOURCES.contains(&f.source) {
            continue;
        }
        let source = format!("{:?}", f.source).to_lowercase();
        match &f.value {
            MetadataValue::DateTime(dt) => events.push(TimelineEvent {
                label: f.label.clone(),
                source,
                time: Some(*dt),
                raw: dt.to_rfc3339(),
                tz_known: true,
            }),
            MetadataValue::RawDateTime(raw) => {
                // Try RFC3339, then the common naive EXIF shape; treat naive as UTC.
                let time = DateTime::parse_from_rfc3339(raw)
                    .map(|dt| dt.with_timezone(&Utc))
                    .ok()
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(raw, "%Y:%m:%d %H:%M:%S")
                            .ok()
                            .map(|ndt| DateTime::<Utc>::from_naive_utc_and_offset(ndt, Utc))
                    });
                events.push(TimelineEvent {
                    label: f.label.clone(),
                    source,
                    time,
                    raw: raw.clone(),
                    tz_known: time.is_some(),
                });
            }
            _ => {}
        }
    }

    events.sort_by(|ea, eb| match (ea.time, eb.time) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });

    // Gaps between consecutive timed events; unparseable events keep label.
    let mut prev: Option<DateTime<Utc>> = None;
    for e in &mut events {
        if let Some(t) = e.time {
            if let Some(p) = prev {
                e.label = format!("{} (+{})", e.label, format_duration(t - p));
            }
            prev = Some(t);
        }
    }

    Timeline { events }
}

/// Group files by `sha256` when a hash is present, else by
/// `(size, extension)` with a weaker marker in the group key.
/// Report-only: groups never recommend deletion.
pub fn find_duplicates(results: &[crate::AnalysisResult]) -> Vec<DuplicateGroup> {
    let mut hash_groups: HashMap<&str, Vec<&crate::AnalysisResult>> = HashMap::new();
    let mut no_hash: Vec<&crate::AnalysisResult> = Vec::new();

    for r in results {
        let hash = r.hashes.sha256.as_str();
        if hash.is_empty() {
            no_hash.push(r);
        } else {
            hash_groups.entry(hash).or_default().push(r);
        }
    }

    let mut groups: Vec<DuplicateGroup> = hash_groups
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(sha256, files)| DuplicateGroup {
            sha256: sha256.to_string(),
            files: files.iter().map(|r| r.file_info.path.clone()).collect(),
            size: files[0].file_info.size,
        })
        .collect();

    // Heuristic fallback: same size + extension. Key carries the marker so
    // consumers can grade this below hash-based groups.
    let mut heuristic: HashMap<(u64, Option<String>), Vec<&crate::AnalysisResult>> = HashMap::new();
    for r in no_hash {
        heuristic
            .entry((r.file_info.size, r.file_info.extension.clone()))
            .or_default()
            .push(r);
    }
    groups.extend(
        heuristic
            .into_iter()
            .filter(|(_, files)| files.len() > 1)
            .map(|((size, ext), files)| DuplicateGroup {
                sha256: format!("heuristic:{}:{}", size, ext.as_deref().unwrap_or("-")),
                files: files.iter().map(|r| r.file_info.path.clone()).collect(),
                size,
            }),
    );

    groups
}

/// Heuristic stripping assessment per format family. Report-only:
/// findings are graded, nothing is modified.
///
/// - Image: no Exif-sourced fields but an embedded content datetime exists
///   -> EXIF stripped suspected (Med). Camera make/model present with no
///   Gps-category fields -> GPS stripped suspected (Low).
/// - Document: zero content-category fields on a large file -> Info note (Low).
pub fn assess_stripping(doc: &MetadataDocument, family: &FormatFamily) -> StrippingAssessment {
    let mut out = StrippingAssessment::default();

    let has_exif = doc.fields.iter().any(|f| f.source == MetadataSource::Exif);
    let has_embedded_datetime = doc.fields.iter().any(|f| {
        f.category == MetadataCategory::Timestamp
            && !matches!(f.source, MetadataSource::Fs | MetadataSource::Generic)
    });

    match family {
        FormatFamily::Image if !has_exif && has_embedded_datetime => out.add(
            "no_exif",
            "No EXIF fields but an embedded content datetime exists: EXIF stripped suspected",
            CONF_MED,
        ),
        FormatFamily::Image => {
            let has_camera = doc.fields.iter().any(|f| {
                matches!(f.category, MetadataCategory::Camera)
                    && (f.name.contains("make") || f.name.contains("model"))
            });
            let has_gps = doc.has_category(MetadataCategory::Gps);
            if has_camera && !has_gps {
                out.add(
                    "no_gps",
                    "Camera make/model present but no GPS fields: GPS stripped suspected",
                    CONF_LOW,
                );
            }
        }
        FormatFamily::Document => {
            let has_content = doc.fields.iter().any(|f| {
                matches!(
                    f.category,
                    MetadataCategory::Document
                        | MetadataCategory::Timestamp
                        | MetadataCategory::Encoding
                )
            });
            let large = doc
                .field("fs:size")
                .and_then(|f| f.value.as_f64())
                .is_some_and(|s| s > 1_000_000.0);
            if !has_content && large {
                out.add(
                    "no_content",
                    "Document with no content metadata and size > 1 MiB: stripped or binary-only content",
                    CONF_LOW,
                );
            }
        }
        _ => {}
    }

    out
}

/// Haversine great-circle distance between two (lat, lon) degree pairs.
fn gps_distance_km(a: &MetadataDocument, b: &MetadataDocument) -> Option<f64> {
    let coord = |doc: &MetadataDocument| -> Option<(f64, f64)> {
        let get = |names: &[&str]| -> Option<f64> {
            doc.fields
                .iter()
                .filter(|f| f.category == MetadataCategory::Gps)
                .find(|f| names.iter().any(|n| f.name.contains(n)))
                .and_then(|f| f.value.as_f64())
        };
        Some((
            get(&["latitude", "gps_latitude", "lat"])?,
            get(&["longitude", "gps_longitude", "lon"])?,
        ))
    };

    let (a_lat, a_lon) = coord(a)?;
    let (b_lat, b_lon) = coord(b)?;

    const R: f64 = 6_371.0; // Earth radius, km
    let (d_lat, d_lon) = ((b_lat - a_lat).to_radians(), (b_lon - a_lon).to_radians());
    let h = d_lat.sin().powi(2) + a_lat.cos() * b_lat.cos() * d_lon.sin().powi(2);
    Some(2.0 * R * h.sqrt().asin())
}

/// Human-readable duration, e.g. "3h15m". Bounded, no allocation beyond the
/// returned String.
fn format_duration(d: Duration) -> String {
    let secs = d.num_seconds().abs();
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3_600 {
        format!("{}m{}s", secs / 60, secs % 60)
    } else if secs < 86_400 {
        format!("{}h{}m", secs / 3_600, (secs % 3_600) / 60)
    } else {
        format!("{}d{}h", secs / 86_400, (secs % 86_400) / 3_600)
    }
}

// --- value helpers on MetadataValue (not in model; local, read-only) ---
trait ValueExt {
    fn as_f64(&self) -> Option<f64>;
}
impl ValueExt for MetadataValue {
    fn as_f64(&self) -> Option<f64> {
        match self {
            MetadataValue::Float(f) => Some(*f),
            MetadataValue::Integer(i) => Some(*i as f64),
            MetadataValue::Text(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::FileHashes;
    use crate::model::{
        FormatInfo, MetadataDocument, MetadataField, MetadataSource, MetadataValue, CONF_HIGH,
    };
    use crate::{AnalysisResult, FileInfo};
    use chrono::TimeZone;
    use std::path::PathBuf;

    fn ts(day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2024, 1, day, 10, 0, 0).unwrap()
    }

    fn f(
        name: &str,
        value: MetadataValue,
        cat: MetadataCategory,
        src: MetadataSource,
    ) -> MetadataField {
        MetadataField::new(name, name, value, cat, src, CONF_HIGH)
    }

    fn result(path: &str, size: u64, ext: &str, sha256: &str) -> AnalysisResult {
        AnalysisResult {
            file_info: FileInfo {
                path: PathBuf::from(path),
                name: path.rsplit('/').next().unwrap().to_string(),
                extension: Some(ext.to_string()),
                mime_type: String::new(),
                size,
                created: None,
                modified: Some(ts(1)),
                accessed: None,
                dimensions: None,
                format: None,
            },
            metadata: None,
            gps: None,
            hashes: FileHashes {
                sha256: sha256.to_string(),
                size,
            },
            analysis_notes: Vec::new(),
            document: MetadataDocument::default(),
        }
    }

    #[test]
    fn compare_diff_counts() {
        let a = MetadataDocument {
            fields: vec![
                f(
                    "exif:make",
                    MetadataValue::Text("Canon".into()),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
                f(
                    "exif:model",
                    MetadataValue::Text("R5".into()),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
                f(
                    "fs:size",
                    MetadataValue::Integer(1000),
                    MetadataCategory::Filesystem,
                    MetadataSource::Fs,
                ),
            ],
            ..Default::default()
        };
        let b = MetadataDocument {
            fields: vec![
                f(
                    "exif:make",
                    MetadataValue::Text("Canon".into()),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
                f(
                    "exif:model",
                    MetadataValue::Text("R6".into()),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
                f(
                    "exif:iso",
                    MetadataValue::Integer(200),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
                f(
                    "fs:size",
                    MetadataValue::Integer(2000),
                    MetadataCategory::Filesystem,
                    MetadataSource::Fs,
                ),
            ],
            ..Default::default()
        };
        let c = compare_documents(&a, &b);
        assert_eq!(c.identical.len(), 1, "make identical");
        assert_eq!(c.changed.len(), 2, "model + size changed");
        assert_eq!(c.only_in_a.len(), 0);
        assert_eq!(c.only_in_b.len(), 1, "iso only in b");
        assert!(!c.hash_match);
    }

    #[test]
    fn compare_hash_match_and_gps_distance() {
        let a = MetadataDocument {
            fields: vec![
                f(
                    "hash:sha256",
                    MetadataValue::Text("ab".into()),
                    MetadataCategory::Hash,
                    MetadataSource::Generic,
                ),
                f(
                    "gps:latitude",
                    MetadataValue::Float(48.8566),
                    MetadataCategory::Gps,
                    MetadataSource::Exif,
                ),
                f(
                    "gps:longitude",
                    MetadataValue::Float(2.3522),
                    MetadataCategory::Gps,
                    MetadataSource::Exif,
                ),
            ],
            ..Default::default()
        };
        let b = MetadataDocument {
            fields: vec![
                f(
                    "hash:sha256",
                    MetadataValue::Text("ab".into()),
                    MetadataCategory::Hash,
                    MetadataSource::Generic,
                ),
                f(
                    "gps:latitude",
                    MetadataValue::Float(48.8566 + 0.001),
                    MetadataCategory::Gps,
                    MetadataSource::Exif,
                ),
                f(
                    "gps:longitude",
                    MetadataValue::Float(2.3522),
                    MetadataCategory::Gps,
                    MetadataSource::Exif,
                ),
            ],
            ..Default::default()
        };
        let c = compare_documents(&a, &b);
        assert!(c.hash_match);
        assert!(c.gps_distance_km.is_some(), "both have lat+lon -> distance");
        assert!(c.gps_distance_km.unwrap() < 0.5, "0.001 deg lat < 0.5 km");
    }

    #[test]
    fn timeline_sorted_with_gaps() {
        let doc = MetadataDocument {
            fields: vec![
                f(
                    "exif:created",
                    MetadataValue::DateTime(ts(1)),
                    MetadataCategory::Timestamp,
                    MetadataSource::Exif,
                ),
                f(
                    "id3:modified",
                    MetadataValue::RawDateTime("2024-01-02T00:00:00Z".into()),
                    MetadataCategory::Timestamp,
                    MetadataSource::Id3,
                ),
                f(
                    "fs:size",
                    MetadataValue::Integer(1),
                    MetadataCategory::Filesystem,
                    MetadataSource::Fs,
                ),
            ],
            ..Default::default()
        };
        let file_info = FileInfo {
            path: PathBuf::from("/tmp/a.jpg"),
            name: "a.jpg".into(),
            extension: Some("jpg".into()),
            mime_type: "image/jpeg".into(),
            size: 100,
            created: Some(ts(2)), // fs times between the content dates
            modified: Some(ts(3)),
            accessed: None,
            dimensions: None,
            format: None,
        };
        let tl = build_timeline(&doc, &file_info);
        assert_eq!(tl.events.len(), 4);
        let times: Vec<DateTime<Utc>> = tl.events.iter().map(|e| e.time.unwrap()).collect();
        let sorted = times.windows(2).all(|w| w[0] <= w[1]);
        assert!(
            sorted,
            "timeline sorted; content dates may predate fs times"
        );
        // Sorted: exif 01-01T10, id3 01-02T00, fs created 01-02T10, fs modified 01-03T10.
        let id3_time = DateTime::parse_from_rfc3339("2024-01-02T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(times, vec![ts(1), id3_time, ts(2), ts(3)]);
        // Gap math: id3 is +14h after exif; fs modified is +1d after fs created.
        assert!(
            tl.events[1].label.contains("+14h"),
            "gap annotated: {}",
            tl.events[1].label
        );
        assert!(
            tl.events[3].label.contains("+1d"),
            "gap annotated: {}",
            tl.events[3].label
        );
    }

    #[test]
    fn duplicates_group_by_hash() {
        let r1 = result("/a.jpg", 100, "jpg", "aaaa");
        let r2 = result("/b.jpg", 100, "jpg", "aaaa");
        let r3 = result("/c.jpg", 999, "jpg", "bbbb");
        let groups = find_duplicates(&[r1, r2, r3]);
        assert_eq!(
            groups.len(),
            1,
            "only the aaaa group; single bbbb is no group"
        );
        assert_eq!(groups[0].files.len(), 2);
        assert_eq!(groups[0].sha256, "aaaa");
        assert!(!groups[0].sha256.starts_with("heuristic:"));
    }

    #[test]
    fn duplicates_fall_back_to_size_ext() {
        let r1 = result("/a.jpg", 100, "jpg", ""); // empty sha -> heuristic
        let r2 = result("/b.jpg", 100, "jpg", "");
        let r3 = result("/c.png", 100, "png", "");
        let groups = find_duplicates(&[r1, r2, r3]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].files.len(), 2);
        assert_eq!(
            groups[0].sha256, "heuristic:100:jpg",
            "weaker key marks heuristic group"
        );
    }

    #[test]
    fn stripping_no_exif_image() {
        let doc = MetadataDocument {
            fields: vec![f(
                "xmp:created",
                MetadataValue::DateTime(ts(1)),
                MetadataCategory::Timestamp,
                MetadataSource::Xmp,
            )],
            format: Some(FormatInfo {
                name: "JPEG".into(),
                family: FormatFamily::Image,
                confidence: CONF_HIGH,
                signature_match: None,
                extension_mismatch: None,
            }),
            ..Default::default()
        };
        let a = assess_stripping(&doc, &FormatFamily::Image);
        assert_eq!(a.findings.len(), 1);
        assert_eq!(a.findings[0].indicator, "no_exif");
        assert!((a.overall_confidence - CONF_MED).abs() < 1e-6);
    }

    #[test]
    fn stripping_no_gps_image() {
        let doc = MetadataDocument {
            fields: vec![
                f(
                    "exif:make",
                    MetadataValue::Text("Canon".into()),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
                f(
                    "exif:model",
                    MetadataValue::Text("R5".into()),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
            ],
            ..Default::default()
        };
        let a = assess_stripping(&doc, &FormatFamily::Image);
        let no_gps = a.findings.iter().find(|f| f.indicator == "no_gps");
        assert!(no_gps.is_some(), "findings: {:?}", a.findings);
        assert!((no_gps.unwrap().confidence - CONF_LOW).abs() < 1e-6);
    }

    #[test]
    fn stripping_no_content_document() {
        let doc = MetadataDocument {
            fields: vec![f(
                "fs:size",
                MetadataValue::Integer(5_000_000),
                MetadataCategory::Filesystem,
                MetadataSource::Fs,
            )],
            ..Default::default()
        };
        let a = assess_stripping(&doc, &FormatFamily::Document);
        assert_eq!(a.findings.len(), 1);
        assert_eq!(a.findings[0].indicator, "no_content");
    }

    #[test]
    fn stripping_clean_image_no_findings() {
        let doc = MetadataDocument {
            fields: vec![
                f(
                    "exif:make",
                    MetadataValue::Text("Canon".into()),
                    MetadataCategory::Camera,
                    MetadataSource::Exif,
                ),
                f(
                    "gps:latitude",
                    MetadataValue::Float(1.0),
                    MetadataCategory::Gps,
                    MetadataSource::Exif,
                ),
            ],
            ..Default::default()
        };
        let a = assess_stripping(&doc, &FormatFamily::Image);
        assert!(
            a.findings.is_empty(),
            "exif+gps present: no suspicion, got {:?}",
            a.findings
        );
        assert_eq!(a.overall_confidence, 0.0);
    }

    #[test]
    fn stripping_unrelated_family_no_findings() {
        let doc = MetadataDocument::default();
        let a = assess_stripping(&doc, &FormatFamily::Audio);
        assert!(a.findings.is_empty());
    }
}
