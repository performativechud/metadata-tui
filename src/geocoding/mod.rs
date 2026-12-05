//! Reverse geocoding module

#![cfg(feature = "reverse-geocoding")]

use crate::gps::GpsData;
use anyhow::Result;
use reqwest;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Geocoding provider
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum GeocodingProvider {
    Nominatim {
        #[serde(default = "default_nominatim_url")]
        url: String,
        #[serde(default)]
        email: Option<String>,
    },
    Custom {
        url: String,
        api_key: Option<String>,
    },
}

fn default_nominatim_url() -> String {
    "https://nominatim.openstreetmap.org/reverse".to_string()
}

/// Reverse geocoding result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeocodeResult {
    pub latitude: f64,
    pub longitude: f64,
    pub display_name: String,
    pub address: Option<Address>,
    pub place_id: Option<String>,
    pub licence: Option<String>,
}

/// Address components
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Address {
    pub road: Option<String>,
    pub neighbourhood: Option<String>,
    pub suburb: Option<String>,
    pub city: Option<String>,
    pub county: Option<String>,
    pub state: Option<String>,
    pub postcode: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
}

/// Geocoding cache entry
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEntry {
    result: GeocodeResult,
    timestamp: chrono::DateTime<chrono::Utc>,
}

/// Geocoding service
pub struct GeocodingService {
    provider: GeocodingProvider,
    cache: Arc<RwLock<HashMap<String, CacheEntry>>>,
    client: reqwest::Client,
    cache_enabled: bool,
}

impl GeocodingService {
    /// Create a new geocoding service
    pub fn new(provider: GeocodingProvider, cache_enabled: bool) -> Self {
        let client = reqwest::Client::builder()
            .user_agent("metadata-tui/0.1.0")
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap();

        Self {
            provider,
            cache: Arc::new(RwLock::new(HashMap::new())),
            client,
            cache_enabled,
        }
    }

    /// Reverse geocode coordinates
    pub async fn reverse_geocode(
        &self,
        latitude: f64,
        longitude: f64,
    ) -> Result<Option<GeocodeResult>> {
        // Check cache first
        let cache_key = format!("{:.6},{:.6}", latitude, longitude);

        if self.cache_enabled {
            let cache = self.cache.read().await;
            if let Some(entry) = cache.get(&cache_key) {
                // Cache valid for 30 days
                let age = chrono::Utc::now() - entry.timestamp;
                if age < chrono::Duration::days(30) {
                    return Ok(Some(entry.result.clone()));
                }
            }
        }

        // Perform geocoding request
        let result = match &self.provider {
            GeocodingProvider::Nominatim { url, email } => {
                self.nominatim_reverse(url, latitude, longitude, email.as_deref())
                    .await?
            }
            GeocodingProvider::Custom { url, api_key } => {
                self.custom_reverse(url, latitude, longitude, api_key.as_deref())
                    .await?
            }
        };

        // Store in cache
        if self.cache_enabled && result.is_some() {
            let mut cache = self.cache.write().await;
            cache.insert(
                cache_key,
                CacheEntry {
                    result: result.clone().unwrap(),
                    timestamp: chrono::Utc::now(),
                },
            );
        }

        Ok(result)
    }

    /// Nominatim reverse geocoding
    async fn nominatim_reverse(
        &self,
        base_url: &str,
        latitude: f64,
        longitude: f64,
        email: Option<&str>,
    ) -> Result<Option<GeocodeResult>> {
        let lat_str = latitude.to_string();
        let lon_str = longitude.to_string();
        let mut params = vec![
            ("format", "jsonv2"),
            ("lat", lat_str.as_str()),
            ("lon", lon_str.as_str()),
            ("addressdetails", "1"),
            ("accept-language", "en"),
        ];

        if let Some(email) = email {
            params.push(("email", email));
        }

        let response = self.client.get(base_url).query(&params).send().await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let result: GeocodeResult = response.json().await?;
        Ok(Some(result))
    }

    async fn custom_reverse(
        &self,
        base_url: &str,
        latitude: f64,
        longitude: f64,
        api_key: Option<&str>,
    ) -> Result<Option<GeocodeResult>> {
        let mut request = self.client.get(base_url).query(&[
            ("lat", latitude.to_string()),
            ("lon", longitude.to_string()),
        ]);

        if let Some(key) = api_key {
            request = request.header("Authorization", format!("Bearer {}", key));
        }

        let response = request.send().await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let result: GeocodeResult = response.json().await?;
        Ok(Some(result))
    }

    /// Clear the cache
    pub async fn clear_cache(&self) {
        let mut cache = self.cache.write().await;
        cache.clear();
    }

    /// Get cache size
    pub async fn cache_size(&self) -> usize {
        let cache = self.cache.read().await;
        cache.len()
    }
}

/// Enrich GPS data with reverse geocoding
pub async fn enrich_gps_data(gps: &mut GpsData, service: &GeocodingService) -> Result<()> {
    if let (Some(lat), Some(lon)) = (gps.latitude, gps.longitude) {
        if let Some(result) = service.reverse_geocode(lat, lon).await? {
            gps.address = Some(result.display_name);
        }
    }
    Ok(())
}

/// Format address for display
pub fn format_address(address: &Address) -> String {
    let mut parts = Vec::new();

    if let Some(ref road) = address.road {
        parts.push(road.clone());
    }
    if let Some(ref neighbourhood) = address.neighbourhood {
        parts.push(neighbourhood.clone());
    }
    if let Some(ref suburb) = address.suburb {
        parts.push(suburb.clone());
    }
    if let Some(ref city) = address.city {
        parts.push(city.clone());
    }
    if let Some(ref county) = address.county {
        parts.push(county.clone());
    }
    if let Some(ref state) = address.state {
        parts.push(state.clone());
    }
    if let Some(ref postcode) = address.postcode {
        parts.push(postcode.clone());
    }
    if let Some(ref country) = address.country {
        parts.push(country.clone());
    }

    parts.join(", ")
}
