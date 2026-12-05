//! GPS extraction and coordinate handling

use anyhow::Result;
use chrono::{DateTime, Utc};
use exif::{Exif, Field, In, Reader, Tag, Value};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::fs;

/// GPS data extracted from EXIF
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpsData {
    /// Latitude in decimal degrees
    pub latitude: Option<f64>,
    /// Longitude in decimal degrees
    pub longitude: Option<f64>,
    /// Altitude in meters
    pub altitude: Option<f64>,
    /// GPS timestamp
    pub timestamp: Option<DateTime<Utc>>,
    /// GPS date stamp
    pub date_stamp: Option<String>,
    /// Latitude reference (N/S)
    pub lat_ref: Option<char>,
    /// Longitude reference (E/W)
    pub lon_ref: Option<char>,
    /// Altitude reference (0=above sea level, 1=below)
    pub alt_ref: Option<u8>,
    /// GPS version ID
    pub version_id: Option<String>,
    /// Speed in km/h
    pub speed: Option<f64>,
    /// Track/heading in degrees
    pub track: Option<f64>,
    /// Image direction
    pub img_direction: Option<f64>,
    /// Map datum
    pub map_datum: Option<String>,
    /// Destination latitude
    pub dest_latitude: Option<f64>,
    /// Destination longitude
    pub dest_longitude: Option<f64>,
    /// Destination bearing
    pub dest_bearing: Option<f64>,
    /// Destination distance
    pub dest_distance: Option<f64>,
    /// Processing method
    pub processing_method: Option<String>,
    /// Area information
    pub area_information: Option<String>,
    /// Satellites used
    pub satellites: Option<String>,
    /// Differential correction
    pub differential: Option<u16>,
    /// Horizontal position error
    pub h_positioning_error: Option<f64>,
    /// Reverse geocoded address (if enabled)
    pub address: Option<String>,
    /// Raw DMS values for display
    pub latitude_dms: Option<DmsCoordinate>,
    pub longitude_dms: Option<DmsCoordinate>,
}

/// Degrees-Minutes-Seconds coordinate
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DmsCoordinate {
    pub degrees: u32,
    pub minutes: u32,
    pub seconds: f64,
    pub hemisphere: char,
}

impl GpsData {
    /// Create new empty GPS data
    pub fn new() -> Self {
        Self {
            latitude: None,
            longitude: None,
            altitude: None,
            timestamp: None,
            date_stamp: None,
            lat_ref: None,
            lon_ref: None,
            alt_ref: None,
            version_id: None,
            speed: None,
            track: None,
            img_direction: None,
            map_datum: None,
            dest_latitude: None,
            dest_longitude: None,
            dest_bearing: None,
            dest_distance: None,
            processing_method: None,
            area_information: None,
            satellites: None,
            differential: None,
            h_positioning_error: None,
            address: None,
            latitude_dms: None,
            longitude_dms: None,
        }
    }

    /// Extract GPS data from EXIF
    pub fn from_exif(exif: &Exif) -> Result<Self> {
        let mut gps = Self::new();
        gps.populate_from_exif(exif);
        Ok(gps)
    }

    fn populate_from_exif(&mut self, exif: &Exif) {
        // GPS Version ID
        self.version_id = field_str(exif.get_field(Tag::GPSVersionID, In::PRIMARY));

        // Date stamp first (timestamp needs it)
        self.date_stamp = field_str(exif.get_field(Tag::GPSDateStamp, In::PRIMARY));

        // Latitude
        if let Some(rational) = field_rational_array(exif.get_field(Tag::GPSLatitude, In::PRIMARY))
        {
            if rational.len() >= 3 {
                self.latitude = Some(dms_to_decimal(rational[0], rational[1], rational[2]));
                self.latitude_dms = Some(DmsCoordinate {
                    degrees: rational[0] as u32,
                    minutes: rational[1] as u32,
                    seconds: rational[2],
                    hemisphere: 'N',
                });
            }
        }

        // Latitude Reference
        if let Some(s) = field_str(exif.get_field(Tag::GPSLatitudeRef, In::PRIMARY)) {
            self.lat_ref = s.chars().next();
            if let Some(ref mut dms) = self.latitude_dms {
                dms.hemisphere = s.chars().next().unwrap_or('N');
            }
        }

        // Longitude
        if let Some(rational) = field_rational_array(exif.get_field(Tag::GPSLongitude, In::PRIMARY))
        {
            if rational.len() >= 3 {
                self.longitude = Some(dms_to_decimal(rational[0], rational[1], rational[2]));
                self.longitude_dms = Some(DmsCoordinate {
                    degrees: rational[0] as u32,
                    minutes: rational[1] as u32,
                    seconds: rational[2],
                    hemisphere: 'E',
                });
            }
        }

        // Longitude Reference
        if let Some(s) = field_str(exif.get_field(Tag::GPSLongitudeRef, In::PRIMARY)) {
            self.lon_ref = s.chars().next();
            if let Some(ref mut dms) = self.longitude_dms {
                dms.hemisphere = s.chars().next().unwrap_or('E');
            }
        }

        // Apply hemisphere corrections
        if self.lat_ref == Some('S') {
            if let Some(lat) = self.latitude {
                self.latitude = Some(-lat);
            }
        }
        if self.lon_ref == Some('W') {
            if let Some(lon) = self.longitude {
                self.longitude = Some(-lon);
            }
        }

        // Altitude
        self.altitude = field_f64(exif.get_field(Tag::GPSAltitude, In::PRIMARY));
        if let Some(alt_ref) = field_u16(exif.get_field(Tag::GPSAltitudeRef, In::PRIMARY)) {
            self.alt_ref = Some(alt_ref as u8);
            if self.alt_ref == Some(1) {
                if let Some(alt) = self.altitude {
                    self.altitude = Some(-alt);
                }
            }
        }

        // Timestamp = GPSTimeStamp (array of 3 rationals) + GPSDateStamp
        if let Some(time) = field_rational_array(exif.get_field(Tag::GPSTimeStamp, In::PRIMARY)) {
            if time.len() >= 3 {
                let hours = time[0] as u32;
                let minutes = time[1] as u32;
                let seconds = time[2];
                self.timestamp = self
                    .date_stamp
                    .as_ref()
                    .and_then(|date| parse_gps_datetime(date, hours, minutes, seconds));
            }
        }

        // Speed: stored unit is given by GPSSpeedRef; normalize to km/h
        if let Some(mut v) = field_f64(exif.get_field(Tag::GPSSpeed, In::PRIMARY)) {
            if let Some(s) = field_str(exif.get_field(Tag::GPSSpeedRef, In::PRIMARY)) {
                match s.chars().next() {
                    Some('K') => {}             // already km/h
                    Some('M') => v *= 1.609344, // mph
                    Some('N') => v *= 1.852,    // knots
                    _ => v *= 3.6,              // m/s (default ref)
                }
            }
            self.speed = Some(v);
        }

        // Track
        self.track = field_f64(exif.get_field(Tag::GPSTrack, In::PRIMARY));

        // Image direction
        self.img_direction = field_f64(exif.get_field(Tag::GPSImgDirection, In::PRIMARY));

        // Map datum
        self.map_datum = field_str(exif.get_field(Tag::GPSMapDatum, In::PRIMARY));

        // Destination
        if let Some(rational) =
            field_rational_array(exif.get_field(Tag::GPSDestLatitude, In::PRIMARY))
        {
            if rational.len() >= 3 {
                self.dest_latitude = Some(dms_to_decimal(rational[0], rational[1], rational[2]));
                if let Some(s) = field_str(exif.get_field(Tag::GPSDestLatitudeRef, In::PRIMARY)) {
                    if s.starts_with('S') {
                        if let Some(lat) = self.dest_latitude {
                            self.dest_latitude = Some(-lat);
                        }
                    }
                }
            }
        }
        if let Some(rational) =
            field_rational_array(exif.get_field(Tag::GPSDestLongitude, In::PRIMARY))
        {
            if rational.len() >= 3 {
                self.dest_longitude = Some(dms_to_decimal(rational[0], rational[1], rational[2]));
                if let Some(s) = field_str(exif.get_field(Tag::GPSDestLongitudeRef, In::PRIMARY)) {
                    if s.starts_with('W') {
                        if let Some(lon) = self.dest_longitude {
                            self.dest_longitude = Some(-lon);
                        }
                    }
                }
            }
        }
        self.dest_bearing = field_f64(exif.get_field(Tag::GPSDestBearing, In::PRIMARY));
        self.dest_distance = field_f64(exif.get_field(Tag::GPSDestDistance, In::PRIMARY));

        // Processing method
        self.processing_method = field_str(exif.get_field(Tag::GPSProcessingMethod, In::PRIMARY));

        // Area information
        self.area_information = field_str(exif.get_field(Tag::GPSAreaInformation, In::PRIMARY));

        // Satellites
        self.satellites = field_str(exif.get_field(Tag::GPSSatellites, In::PRIMARY));

        // Differential
        self.differential = field_u16(exif.get_field(Tag::GPSDifferential, In::PRIMARY));

        // H Positioning Error
        self.h_positioning_error =
            field_f64(exif.get_field(Tag::GPSHPositioningError, In::PRIMARY));
    }

    /// Check if GPS data is available
    pub fn has_coordinates(&self) -> bool {
        self.latitude.is_some() && self.longitude.is_some()
    }

    /// Validate coordinates are in valid ranges
    pub fn validate(&self) -> bool {
        if let (Some(lat), Some(lon)) = (self.latitude, self.longitude) {
            (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)
        } else {
            false
        }
    }

    /// Format coordinates as decimal string
    pub fn format_decimal(&self) -> String {
        if let (Some(lat), Some(lon)) = (self.latitude, self.longitude) {
            format!("{:.6}, {:.6}", lat, lon)
        } else {
            "No coordinates".to_string()
        }
    }

    /// Format coordinates as DMS string
    pub fn format_dms(&self) -> String {
        let lat_str = self
            .latitude_dms
            .as_ref()
            .map(|dms| {
                format!(
                    "{}°{}'{:.2}\"{}",
                    dms.degrees, dms.minutes, dms.seconds, dms.hemisphere
                )
            })
            .unwrap_or_else(|| "N/A".to_string());

        let lon_str = self
            .longitude_dms
            .as_ref()
            .map(|dms| {
                format!(
                    "{}°{}'{:.2}\"{}",
                    dms.degrees, dms.minutes, dms.seconds, dms.hemisphere
                )
            })
            .unwrap_or_else(|| "N/A".to_string());

        format!("{} {}", lat_str, lon_str)
    }

    /// Format a summary for display
    pub fn format_summary(&self) -> String {
        let mut out = String::new();

        if self.has_coordinates() {
            out.push_str(&format!("Coordinates: {}\n", self.format_decimal()));
            out.push_str(&format!("DMS: {}\n", self.format_dms()));
        } else {
            out.push_str("Coordinates: Not available\n");
        }

        if let Some(alt) = self.altitude {
            out.push_str(&format!("Altitude: {:.1} m\n", alt));
        }

        if let Some(ts) = self.timestamp {
            out.push_str(&format!(
                "GPS Time: {}\n",
                ts.format("%Y-%m-%d %H:%M:%S UTC")
            ));
        }

        if let Some(speed) = self.speed {
            out.push_str(&format!("Speed: {:.1} km/h\n", speed));
        }

        if let Some(track) = self.track {
            out.push_str(&format!("Track: {:.1}°\n", track));
        }

        if let Some(ref satellites) = self.satellites {
            out.push_str(&format!("Satellites: {}\n", satellites));
        }

        if let Some(hpe) = self.h_positioning_error {
            out.push_str(&format!("Accuracy: ±{:.1} m\n", hpe));
        }

        if let Some(ref addr) = self.address {
            out.push_str(&format!("Location: {}\n", addr));
        }

        out
    }
}

impl Default for GpsData {
    fn default() -> Self {
        Self::new()
    }
}

// --- Field value helpers (same shape as in metadata module) ---------------

fn field_str(field: Option<&Field>) -> Option<String> {
    field.map(|f| f.display_value().to_string())
}

fn field_u16(field: Option<&Field>) -> Option<u16> {
    field.and_then(|f| f.value.get_uint(0).map(|v| v as u16))
}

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

fn field_rational_array(field: Option<&Field>) -> Option<Vec<f64>> {
    let f = field?;
    match &f.value {
        Value::Rational(r) => Some(r.iter().map(|x| x.to_f64()).collect()),
        Value::SRational(r) => Some(r.iter().map(|x| x.to_f64()).collect()),
        _ => None,
    }
}

/// Convert DMS to decimal degrees
fn dms_to_decimal(degrees: f64, minutes: f64, seconds: f64) -> f64 {
    degrees + minutes / 60.0 + seconds / 3600.0
}

/// Parse GPS date and time into DateTime
fn parse_gps_datetime(date: &str, hours: u32, minutes: u32, seconds: f64) -> Option<DateTime<Utc>> {
    // GPS date format: "YYYY:MM:DD"
    let parts: Vec<&str> = date.split(':').collect();
    if parts.len() != 3 {
        return None;
    }

    let year = parts[0].parse().ok()?;
    let month = parts[1].parse().ok()?;
    let day = parts[2].parse().ok()?;

    let secs = seconds as u32;
    let nanos = ((seconds - secs as f64) * 1_000_000_000.0) as u32;

    chrono::NaiveDate::from_ymd_opt(year, month, day)?
        .and_hms_nano_opt(hours, minutes, secs, nanos)
        .map(|dt| DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc))
}

/// Extract GPS data from a file
pub async fn extract_gps(path: &Path) -> Result<Option<GpsData>> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match extension.as_str() {
        "jpg" | "jpeg" | "tiff" | "tif" => extract_exif_gps(path).await,
        _ => Ok(None),
    }
}

async fn extract_exif_gps(path: &Path) -> Result<Option<GpsData>> {
    let data = fs::read(path).await?;
    let exif = match Reader::new().read_from_container(&mut std::io::Cursor::new(&data)) {
        Ok(exif) => exif,
        // Unparseable / no EXIF is not a per-file error
        Err(_) => return Ok(None),
    };

    // Check if GPS data exists
    if exif.get_field(Tag::GPSLatitude, In::PRIMARY).is_none()
        && exif.get_field(Tag::GPSLongitude, In::PRIMARY).is_none()
    {
        return Ok(None);
    }

    Ok(Some(GpsData::from_exif(&exif)?))
}

/// Calculate distance between two coordinates in meters (Haversine formula)
pub fn haversine_distance(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const R: f64 = 6_371_000.0; // Earth radius in meters

    let lat1_rad = lat1.to_radians();
    let lat2_rad = lat2.to_radians();
    let delta_lat = (lat2 - lat1).to_radians();
    let delta_lon = (lon2 - lon1).to_radians();

    let a = (delta_lat / 2.0).sin().powi(2)
        + lat1_rad.cos() * lat2_rad.cos() * (delta_lon / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());

    R * c
}

/// Format coordinate for display with configurable precision
pub fn format_coordinate(coord: f64, is_latitude: bool, precision: usize) -> String {
    let hemisphere = if is_latitude {
        if coord >= 0.0 {
            'N'
        } else {
            'S'
        }
    } else {
        if coord >= 0.0 {
            'E'
        } else {
            'W'
        }
    };

    let abs_coord = coord.abs();
    let degrees = abs_coord as u32;
    let minutes = ((abs_coord - degrees as f64) * 60.0) as u32;
    let seconds = (abs_coord - degrees as f64 - minutes as f64 / 60.0) * 3600.0;

    format!(
        "{:0width$}°{:02}'{:0width$.prec$}\"{}",
        degrees,
        minutes,
        seconds,
        hemisphere,
        width = if is_latitude { 2 } else { 3 },
        prec = precision
    )
}
