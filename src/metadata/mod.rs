//! Metadata extraction module
//!
//! Legacy v1 path, retained deliberately: `AnalysisResult.metadata` is part of
//! the public serialized schema and existing consumers still read it. The
//! unified `document` field supersedes it for new code. Remove only after a
//! schema break; `analyzer` already falls back gracefully when this fails.

use anyhow::Result;
use chrono::{DateTime, Utc};
use exif::{Exif, Field, In, Reader, Tag, Value};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use tokio::fs;

/// Extracted metadata from a file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedMetadata {
    /// Raw EXIF tags
    pub exif_tags: HashMap<String, ExifValue>,
    /// Camera manufacturer
    pub make: Option<String>,
    /// Camera model
    pub model: Option<String>,
    /// Lens information
    pub lens: Option<String>,
    /// Software used
    pub software: Option<String>,
    /// Original date/time
    pub datetime_original: Option<DateTime<Utc>>,
    /// Digitized date/time
    pub datetime_digitized: Option<DateTime<Utc>>,
    /// Modified date/time
    pub datetime_modified: Option<DateTime<Utc>>,
    /// Exposure time
    pub exposure_time: Option<String>,
    /// F-number
    pub f_number: Option<f64>,
    /// ISO speed
    pub iso: Option<u32>,
    /// Focal length
    pub focal_length: Option<String>,
    /// White balance
    pub white_balance: Option<String>,
    /// Flash mode
    pub flash: Option<String>,
    /// Metering mode
    pub metering_mode: Option<String>,
    /// Exposure program
    pub exposure_program: Option<String>,
    /// Orientation
    pub orientation: Option<u16>,
    /// X resolution
    pub x_resolution: Option<f64>,
    /// Y resolution
    pub y_resolution: Option<f64>,
    /// Resolution unit
    pub resolution_unit: Option<u16>,
    /// Color space
    pub color_space: Option<String>,
    /// Exif version
    pub exif_version: Option<String>,
    /// Components configuration
    pub components_configuration: Option<String>,
    /// Compressed bits per pixel
    pub compressed_bits_per_pixel: Option<f64>,
    /// Shutter speed value
    pub shutter_speed_value: Option<f64>,
    /// Aperture value
    pub aperture_value: Option<f64>,
    /// Brightness value
    pub brightness_value: Option<f64>,
    /// Exposure bias value
    pub exposure_bias_value: Option<f64>,
    /// Max aperture value
    pub max_aperture_value: Option<f64>,
    /// Subject distance
    pub subject_distance: Option<f64>,
    /// Light source
    pub light_source: Option<String>,
    /// Focal length in 35mm film
    pub focal_length_in_35mm_film: Option<u32>,
    /// Scene capture type
    pub scene_capture_type: Option<String>,
    /// Gain control
    pub gain_control: Option<String>,
    /// Contrast
    pub contrast: Option<String>,
    /// Saturation
    pub saturation: Option<String>,
    /// Sharpness
    pub sharpness: Option<String>,
    /// Subject distance range
    pub subject_distance_range: Option<String>,
    /// Image unique ID
    pub image_unique_id: Option<String>,
    /// Camera owner name
    pub camera_owner_name: Option<String>,
    /// Body serial number
    pub body_serial_number: Option<String>,
    /// Lens specification
    pub lens_specification: Option<String>,
    /// Lens make
    pub lens_make: Option<String>,
    /// Lens model
    pub lens_model: Option<String>,
    /// Lens serial number
    pub lens_serial_number: Option<String>,
    /// Artist
    pub artist: Option<String>,
    /// Copyright
    pub copyright: Option<String>,
    /// User comment
    pub user_comment: Option<String>,
    /// All raw tags for advanced use
    pub raw_tags: HashMap<u16, String>,
}

/// EXIF value wrapper for serialization
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExifValue {
    String(String),
    Integer(i64),
    Float(f64),
    Rational(f64),
    DateTime(DateTime<Utc>),
    Bytes(Vec<u8>),
    Array(Vec<ExifValue>),
}

impl ExtractedMetadata {
    /// Create new empty metadata
    pub fn new() -> Self {
        Self {
            exif_tags: HashMap::new(),
            make: None,
            model: None,
            lens: None,
            software: None,
            datetime_original: None,
            datetime_digitized: None,
            datetime_modified: None,
            exposure_time: None,
            f_number: None,
            iso: None,
            focal_length: None,
            white_balance: None,
            flash: None,
            metering_mode: None,
            exposure_program: None,
            orientation: None,
            x_resolution: None,
            y_resolution: None,
            resolution_unit: None,
            color_space: None,
            exif_version: None,
            components_configuration: None,
            compressed_bits_per_pixel: None,
            shutter_speed_value: None,
            aperture_value: None,
            brightness_value: None,
            exposure_bias_value: None,
            max_aperture_value: None,
            subject_distance: None,
            light_source: None,
            focal_length_in_35mm_film: None,
            scene_capture_type: None,
            gain_control: None,
            contrast: None,
            saturation: None,
            sharpness: None,
            subject_distance_range: None,
            image_unique_id: None,
            camera_owner_name: None,
            body_serial_number: None,
            lens_specification: None,
            lens_make: None,
            lens_model: None,
            lens_serial_number: None,
            artist: None,
            copyright: None,
            user_comment: None,
            raw_tags: HashMap::new(),
        }
    }

    /// Extract metadata from EXIF data
    pub fn from_exif(exif: &Exif) -> Result<Self> {
        let mut meta = Self::new();
        meta.populate_from_exif(exif)?;
        Ok(meta)
    }

    fn populate_from_exif(&mut self, exif: &Exif) -> Result<()> {
        // Store all raw tags (child IFDs are addressed through their parent In)
        for field in exif.fields() {
            self.raw_tags
                .insert(field.tag.number(), field.display_value().to_string());
        }

        // String-ish tags (display_value decodes enum values for us)
        self.make = field_str(exif.get_field(Tag::Make, In::PRIMARY));
        self.model = field_str(exif.get_field(Tag::Model, In::PRIMARY));
        self.lens = field_str(exif.get_field(Tag::LensModel, In::PRIMARY));
        self.software = field_str(exif.get_field(Tag::Software, In::PRIMARY));

        // Date/Time
        if let Some(s) = field_str(exif.get_field(Tag::DateTimeOriginal, In::PRIMARY)) {
            self.datetime_original = parse_exif_datetime(&s).ok();
        }
        if let Some(s) = field_str(exif.get_field(Tag::DateTimeDigitized, In::PRIMARY)) {
            self.datetime_digitized = parse_exif_datetime(&s).ok();
        }
        if let Some(s) = field_str(exif.get_field(Tag::DateTime, In::PRIMARY)) {
            self.datetime_modified = parse_exif_datetime(&s).ok();
        }

        // Exposure
        self.exposure_time = field_str(exif.get_field(Tag::ExposureTime, In::PRIMARY));
        self.f_number = field_f64(exif.get_field(Tag::FNumber, In::PRIMARY));
        self.iso = field_u32(exif.get_field(Tag::ISOSpeed, In::PRIMARY));
        self.focal_length = field_str(exif.get_field(Tag::FocalLength, In::PRIMARY));

        // Camera settings
        self.white_balance = field_str(exif.get_field(Tag::WhiteBalance, In::PRIMARY));
        self.flash = field_str(exif.get_field(Tag::Flash, In::PRIMARY));
        self.metering_mode = field_str(exif.get_field(Tag::MeteringMode, In::PRIMARY));
        self.exposure_program = field_str(exif.get_field(Tag::ExposureProgram, In::PRIMARY));
        self.orientation = field_u16(exif.get_field(Tag::Orientation, In::PRIMARY));
        self.x_resolution = field_f64(exif.get_field(Tag::XResolution, In::PRIMARY));
        self.y_resolution = field_f64(exif.get_field(Tag::YResolution, In::PRIMARY));
        self.resolution_unit = field_u16(exif.get_field(Tag::ResolutionUnit, In::PRIMARY));
        self.color_space = field_str(exif.get_field(Tag::ColorSpace, In::PRIMARY));
        self.exif_version = field_str(exif.get_field(Tag::ExifVersion, In::PRIMARY));
        self.components_configuration =
            field_str(exif.get_field(Tag::ComponentsConfiguration, In::PRIMARY));
        self.compressed_bits_per_pixel =
            field_f64(exif.get_field(Tag::CompressedBitsPerPixel, In::PRIMARY));
        self.shutter_speed_value = field_f64(exif.get_field(Tag::ShutterSpeedValue, In::PRIMARY));
        self.aperture_value = field_f64(exif.get_field(Tag::ApertureValue, In::PRIMARY));
        self.brightness_value = field_f64(exif.get_field(Tag::BrightnessValue, In::PRIMARY));
        self.exposure_bias_value = field_f64(exif.get_field(Tag::ExposureBiasValue, In::PRIMARY));
        self.max_aperture_value = field_f64(exif.get_field(Tag::MaxApertureValue, In::PRIMARY));
        self.subject_distance = field_f64(exif.get_field(Tag::SubjectDistance, In::PRIMARY));
        self.light_source = field_str(exif.get_field(Tag::LightSource, In::PRIMARY));
        self.focal_length_in_35mm_film =
            field_u32(exif.get_field(Tag::FocalLengthIn35mmFilm, In::PRIMARY));
        self.scene_capture_type = field_str(exif.get_field(Tag::SceneCaptureType, In::PRIMARY));
        self.gain_control = field_str(exif.get_field(Tag::GainControl, In::PRIMARY));
        self.contrast = field_str(exif.get_field(Tag::Contrast, In::PRIMARY));
        self.saturation = field_str(exif.get_field(Tag::Saturation, In::PRIMARY));
        self.sharpness = field_str(exif.get_field(Tag::Sharpness, In::PRIMARY));
        self.subject_distance_range =
            field_str(exif.get_field(Tag::SubjectDistanceRange, In::PRIMARY));
        self.image_unique_id = field_str(exif.get_field(Tag::ImageUniqueID, In::PRIMARY));
        self.camera_owner_name = field_str(exif.get_field(Tag::CameraOwnerName, In::PRIMARY));
        self.body_serial_number = field_str(exif.get_field(Tag::BodySerialNumber, In::PRIMARY));
        self.lens_specification = field_str(exif.get_field(Tag::LensSpecification, In::PRIMARY));
        self.lens_make = field_str(exif.get_field(Tag::LensMake, In::PRIMARY));
        self.lens_model = field_str(exif.get_field(Tag::LensModel, In::PRIMARY));
        self.lens_serial_number = field_str(exif.get_field(Tag::LensSerialNumber, In::PRIMARY));
        self.artist = field_str(exif.get_field(Tag::Artist, In::PRIMARY));
        self.copyright = field_str(exif.get_field(Tag::Copyright, In::PRIMARY));
        self.user_comment = field_str(exif.get_field(Tag::UserComment, In::PRIMARY));

        Ok(())
    }

    /// Format a summary for display
    pub fn format_summary(&self) -> String {
        let mut out = String::new();

        if let Some(ref make) = self.make {
            out.push_str(&format!("Make: {}\n", make));
        }
        if let Some(ref model) = self.model {
            out.push_str(&format!("Model: {}\n", model));
        }
        if let Some(ref lens) = self.lens {
            out.push_str(&format!("Lens: {}\n", lens));
        }
        if let Some(ref software) = self.software {
            out.push_str(&format!("Software: {}\n", software));
        }
        if let Some(dt) = self.datetime_original {
            out.push_str(&format!("Date Taken: {}\n", dt.format("%Y-%m-%d %H:%M:%S")));
        }
        if let Some(ref exposure) = self.exposure_time {
            out.push_str(&format!("Exposure: {}s\n", exposure));
        }
        if let Some(f) = self.f_number {
            out.push_str(&format!("Aperture: f/{:.1}\n", f));
        }
        if let Some(iso) = self.iso {
            out.push_str(&format!("ISO: {}\n", iso));
        }
        if let Some(ref fl) = self.focal_length {
            out.push_str(&format!("Focal Length: {}\n", fl));
        }
        if let Some(ref wb) = self.white_balance {
            out.push_str(&format!("White Balance: {}\n", wb));
        }
        if let Some(ref flash) = self.flash {
            out.push_str(&format!("Flash: {}\n", flash));
        }
        if let Some(ref artist) = self.artist {
            out.push_str(&format!("Artist: {}\n", artist));
        }
        if let Some(ref copyright) = self.copyright {
            out.push_str(&format!("Copyright: {}\n", copyright));
        }

        out
    }
}

impl Default for ExtractedMetadata {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse EXIF datetime string ("YYYY:MM:DD HH:MM:SS")
fn parse_exif_datetime(s: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
    let naive = chrono::NaiveDateTime::parse_from_str(s.trim(), "%Y:%m:%d %H:%M:%S")?;
    Ok(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc))
}

// --- Field value helpers -------------------------------------------------

/// Tag value as display string (enum tags come back already decoded)
fn field_str(field: Option<&Field>) -> Option<String> {
    field.map(|f| f.display_value().to_string())
}

/// First element as u16
fn field_u16(field: Option<&Field>) -> Option<u16> {
    field.and_then(|f| f.value.get_uint(0).map(|v| v as u16))
}

/// First element as u32
fn field_u32(field: Option<&Field>) -> Option<u32> {
    field.and_then(|f| f.value.get_uint(0))
}

/// First element as f64 (rationals, floats, ints)
fn field_f64(field: Option<&Field>) -> Option<f64> {
    let f = field?;
    match &f.value {
        Value::Rational(r) => r.first().map(|x| x.to_f64()),
        Value::SRational(r) => r.first().map(|x| x.to_f64()),
        Value::Float(v) => v.first().map(|x| *x as f64),
        Value::Double(v) => v.first().copied(),
        _ => f.value.get_uint(0).map(|x| x as f64),
    }
}

// --- Container extraction ------------------------------------------------

/// Read EXIF from raw container bytes (JPEG, TIFF, PNG, WebP, HEIF)
fn read_exif_from_bytes(data: &[u8]) -> Result<Exif> {
    let exif = Reader::new().read_from_container(&mut std::io::Cursor::new(data))?;
    Ok(exif)
}

/// Extract metadata from a file based on its format
pub async fn extract_metadata(path: &Path) -> Result<Option<ExtractedMetadata>> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match extension.as_str() {
        "jpg" | "jpeg" | "tiff" | "tif" | "png" | "webp" => extract_container_metadata(path).await,
        "pdf" => extract_pdf_metadata(path).await,
        _ => Ok(None),
    }
}

/// EXIF-embedded metadata for JPEG/TIFF/PNG/WebP containers
async fn extract_container_metadata(path: &Path) -> Result<Option<ExtractedMetadata>> {
    let data = fs::read(path).await?;
    match read_exif_from_bytes(&data) {
        Ok(exif) => Ok(Some(ExtractedMetadata::from_exif(&exif)?)),
        // No EXIF block (or unparseable) is not a per-file error
        Err(_) => Ok(None),
    }
}

/// Extract basic PDF info via text extraction
async fn extract_pdf_metadata(path: &Path) -> Result<Option<ExtractedMetadata>> {
    use pdf_extract::extract_text_from_mem;

    let data = fs::read(path).await?;
    let text = extract_text_from_mem(&data)?;
    let mut meta = ExtractedMetadata::new();
    let mut tags = HashMap::new();

    tags.insert(
        "pdf_text_preview".to_string(),
        ExifValue::String(text.chars().take(500).collect()),
    );
    meta.exif_tags = tags;

    Ok(Some(meta))
}
