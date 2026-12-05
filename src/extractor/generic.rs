//! Generic fallback extractor (always runs, provides baseline file info)

use crate::extractor::MetadataExtractor;
use crate::model::{
    ExtractionOutcome, ExtractionStatus, FileInput, FormatFamily, FormatInfo, MetadataCategory,
    MetadataDocument, MetadataField, MetadataSource, MetadataValue, CONF_HIGH, CONF_LOW, CONF_MED,
};

pub struct GenericExtractor;

impl MetadataExtractor for GenericExtractor {
    fn id(&self) -> &str {
        "generic:baseline"
    }

    fn families(&self) -> &'static [FormatFamily] {
        &[
            FormatFamily::Image,
            FormatFamily::Audio,
            FormatFamily::Video,
            FormatFamily::Document,
            FormatFamily::Archive,
            FormatFamily::Executable,
            FormatFamily::Font,
            FormatFamily::Database,
            FormatFamily::Text,
            FormatFamily::Data,
            FormatFamily::Unknown,
        ]
    }

    fn match_header(&self, _header: &[u8]) -> bool {
        true // always matches as fallback
    }

    fn extract(&self, input: &FileInput) -> ExtractionOutcome {
        // Format info from identify (already in input? we'll add basic)
        let mut doc = MetadataDocument {
            format: Some(FormatInfo {
                name: "Unknown".to_string(),
                family: FormatFamily::Unknown,
                confidence: CONF_LOW,
                signature_match: Some(hex::encode(&input.header[..input.header.len().min(16)])),
                extension_mismatch: None,
            }),
            ..Default::default()
        };

        // Filesystem metadata
        if let Some(c) = input.fs_created {
            doc.fields.push(MetadataField::new(
                "fs:created",
                "Filesystem Created",
                MetadataValue::DateTime(c),
                MetadataCategory::Filesystem,
                MetadataSource::Fs,
                CONF_HIGH,
            ));
        }
        if let Some(m) = input.fs_modified {
            doc.fields.push(MetadataField::new(
                "fs:modified",
                "Filesystem Modified",
                MetadataValue::DateTime(m),
                MetadataCategory::Filesystem,
                MetadataSource::Fs,
                CONF_HIGH,
            ));
        }
        if let Some(a) = input.fs_accessed {
            doc.fields.push(MetadataField::new(
                "fs:accessed",
                "Filesystem Accessed",
                MetadataValue::DateTime(a),
                MetadataCategory::Filesystem,
                MetadataSource::Fs,
                CONF_HIGH,
            ));
        }

        // File size
        doc.fields.push(MetadataField::new(
            "fs:size",
            "File Size",
            MetadataValue::Integer(input.size as i64),
            MetadataCategory::Filesystem,
            MetadataSource::Fs,
            CONF_HIGH,
        ));

        // MIME type
        doc.fields.push(MetadataField::new(
            "fs:mime",
            "MIME Type",
            MetadataValue::Text(input.mime.clone()),
            MetadataCategory::Filesystem,
            MetadataSource::Generic,
            CONF_MED,
        ));

        // Extension
        if let Some(ext) = &input.ext {
            doc.fields.push(MetadataField::new(
                "fs:extension",
                "File Extension",
                MetadataValue::Text(ext.clone()),
                MetadataCategory::Filesystem,
                MetadataSource::Generic,
                CONF_MED,
            ));
        }

        // Permissions (Unix)
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = std::fs::metadata(&input.path) {
                let mode = meta.mode();
                let perm_str = format!("{:o}", mode & 0o7777);
                doc.fields.push(MetadataField::new(
                    "fs:permissions",
                    "Permissions (octal)",
                    MetadataValue::Text(perm_str),
                    MetadataCategory::Filesystem,
                    MetadataSource::Fs,
                    CONF_HIGH,
                ));
                doc.fields.push(MetadataField::new(
                    "fs:uid",
                    "Owner UID",
                    MetadataValue::Integer(meta.uid() as i64),
                    MetadataCategory::Filesystem,
                    MetadataSource::Fs,
                    CONF_HIGH,
                ));
                doc.fields.push(MetadataField::new(
                    "fs:gid",
                    "Group GID",
                    MetadataValue::Integer(meta.gid() as i64),
                    MetadataCategory::Filesystem,
                    MetadataSource::Fs,
                    CONF_HIGH,
                ));
            }
        }

        // SHA-256 if provided
        if let Some(hash) = &input.sha256 {
            doc.fields.push(MetadataField::new(
                "hash:sha256",
                "SHA-256",
                MetadataValue::Text(hash.clone()),
                MetadataCategory::Hash,
                MetadataSource::Generic,
                CONF_HIGH,
            ));
        }

        // Signature preview
        if !input.header.is_empty() {
            doc.fields.push(MetadataField::new(
                "fs:signature",
                "File Signature (hex)",
                MetadataValue::Text(hex::encode(&input.header[..input.header.len().min(32)])),
                MetadataCategory::Filesystem,
                MetadataSource::Generic,
                CONF_MED,
            ));
        }

        ExtractionOutcome {
            status: ExtractionStatus::Unsupported,
            document: doc,
        }
    }
}
