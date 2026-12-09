//! Open-Meteo forecast parsing, cache replacement, and IP-jump stabilization.
//! The live HTTP call is optional; tests feed JSON fixtures.

use crate::i18n;
use crate::time::CivilTime;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
    Night,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherSnapshot {
    pub ok: bool,
    pub source: String,
    pub location_name: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    pub temperature_c: f32,
    pub weather_code: i32,
    pub is_day: bool,
    pub precipitation: f32,
    pub cloud_cover: f32,
    pub fetched_unix: f64,
    pub error: Option<String>,
}

impl WeatherSnapshot {
    pub fn kind(&self) -> WeatherKind {
        kind_of(self.weather_code, self.is_day)
    }

    pub fn temperature_text(&self, fahrenheit: bool) -> String {
        if fahrenheit {
            format!("{}°F", (self.temperature_c * 9.0 / 5.0 + 32.0).round() as i32)
        } else {
            format!("{}°C", self.temperature_c.round() as i32)
        }
    }

    pub fn condition(&self) -> String {
        i18n::text(&format!("Wx.{}", condition_key(self.weather_code, self.is_day)))
    }

    pub fn condition_vi(&self) -> String {
        i18n::key_in(i18n::VI, &format!("Wx.{}", condition_key(self.weather_code, self.is_day)))
    }
}

pub fn kind_of(code: i32, is_day: bool) -> WeatherKind {
    match code {
        95 | 96 | 99 => WeatherKind::Storm,
        71 | 73 | 75 | 77 | 85 | 86 => WeatherKind::Snow,
        51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => WeatherKind::Rain,
        45 | 48 => WeatherKind::Fog,
        1 | 2 | 3 => WeatherKind::Cloudy,
        _ if !is_day => WeatherKind::Night,
        _ => WeatherKind::Clear,
    }
}

pub fn snow_amount(code: i32) -> f32 {
    match code {
        71 | 77 => 0.45,
        85 => 0.55,
        73 => 0.7,
        75 | 86 => 1.0,
        _ => 0.0,
    }
}

pub fn condition_key(code: i32, is_day: bool) -> &'static str {
    match code {
        0 => {
            if is_day {
                "clear"
            } else {
                "clearNight"
            }
        }
        1 => {
            if is_day {
                "fewClouds"
            } else {
                "fewCloudsNight"
            }
        }
        2 => "scattered",
        3 => "overcast",
        45 | 48 => "fog",
        51 | 53 | 55 | 56 | 57 => "drizzle",
        61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => "rain",
        71 | 77 | 85 => "lightSnow",
        73 => "snow",
        75 | 86 => "heavySnow",
        95 | 96 | 99 => "thunder",
        _ => "unknown",
    }
}

pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,is_day,precipitation,cloud_cover,wind_speed_10m&timezone=auto",
        lat = format_num(lat),
        lon = format_num(lon)
    )
}

pub fn geocode_url(city: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=vi&format=json",
        urlencoding_min(city)
    )
}

fn format_num(v: f64) -> String {
    // Invariant, trim trailing zeros the way a general format does, but keep a decimal when needed.
    let s = format!("{v}");
    s
}

fn urlencoding_min(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn parse_forecast(json: &str, source: &str, name: &str, country: &str, lat: f64, lon: f64, now: CivilTime) -> Result<WeatherSnapshot, String> {
    let doc: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let current = doc.get("current").ok_or_else(|| "missing current".to_string())?;
    let temperature_c = current.get("temperature_2m").and_then(|v| v.as_f64()).ok_or("temperature")? as f32;
    let weather_code = current.get("weather_code").and_then(|v| v.as_i64()).ok_or("code")? as i32;
    let is_day = current.get("is_day").and_then(|v| v.as_i64()) == Some(1);
    let precipitation = current.get("precipitation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let cloud_cover = current.get("cloud_cover").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    Ok(WeatherSnapshot {
        ok: true,
        source: source.into(),
        location_name: name.into(),
        country: country.into(),
        latitude: lat,
        longitude: lon,
        temperature_c,
        weather_code,
        is_day,
        precipitation,
        cloud_cover,
        fetched_unix: now.unix_seconds(),
        error: None,
    })
}

pub fn parse_geocode(json: &str, city: &str) -> Result<(f64, f64, String, String), String> {
    let doc: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let results = doc.get("results").and_then(|v| v.as_array()).ok_or_else(|| i18n::format_key("CityNotFound", &[city]))?;
    if results.is_empty() {
        return Err(i18n::format_key("CityNotFound", &[city]));
    }
    let r = &results[0];
    let mut name = r.get("name").and_then(|v| v.as_str()).unwrap_or(city).to_string();
    let admin = r.get("admin1").and_then(|v| v.as_str());
    let country = r.get("country").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if let Some(admin) = admin {
        if !admin.is_empty() && !admin.eq_ignore_ascii_case(&name) {
            name = format!("{name}, {admin}");
        }
    }
    let lat = r.get("latitude").and_then(|v| v.as_f64()).ok_or("lat")?;
    let lon = r.get("longitude").and_then(|v| v.as_f64()).ok_or("lon")?;
    Ok((lat, lon, name, country))
}

#[derive(Clone, Debug)]
pub struct LocationStabilizer {
    stable: Option<Place>,
    pending: Option<Place>,
    pending_count: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
    pub name: String,
    pub country: String,
}

impl LocationStabilizer {
    pub const JUMP_KM: f64 = 80.0;

    pub fn new() -> Self {
        Self { stable: None, pending: None, pending_count: 0 }
    }

    pub fn apply(&mut self, lat: f64, lon: f64, name: &str, country: &str, seed: Option<Place>) -> (Place, bool) {
        let stable = self.stable.clone().or(seed);
        if let Some(st) = stable {
            if distance_km(st.lat, st.lon, lat, lon) > Self::JUMP_KM {
                if let Some(pd) = &self.pending {
                    if distance_km(pd.lat, pd.lon, lat, lon) <= Self::JUMP_KM {
                        self.pending_count += 1;
                    } else {
                        self.pending = Some(Place { lat, lon, name: name.into(), country: country.into() });
                        self.pending_count = 1;
                    }
                } else {
                    self.pending = Some(Place { lat, lon, name: name.into(), country: country.into() });
                    self.pending_count = 1;
                }
                if self.pending_count < 2 {
                    return (st, true);
                }
                let place = Place { lat, lon, name: name.into(), country: country.into() };
                self.stable = Some(place.clone());
                self.pending = None;
                self.pending_count = 0;
                return (place, false);
            }
        }
        let place = Place { lat, lon, name: name.into(), country: country.into() };
        self.stable = Some(place.clone());
        self.pending = None;
        self.pending_count = 0;
        (place, false)
    }
}

pub fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    if ![lat1, lon1, lat2, lon2].iter().all(|v| v.is_finite()) {
        return f64::MAX;
    }
    let r = 6371.0;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lon = (lon2 - lon1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().min(1.0).asin()
}

/// One snapshot only. Replacing it drops the previous value.
#[derive(Clone, Debug, Default)]
pub struct WeatherCache {
    pub latest: Option<WeatherSnapshot>,
    pub writes: u64,
}

impl WeatherCache {
    pub fn store(&mut self, snap: WeatherSnapshot) {
        self.latest = Some(snap);
        self.writes += 1;
    }

    pub fn to_json(&self) -> Option<String> {
        let s = self.latest.as_ref()?;
        if !s.ok {
            return None;
        }
        let mut m = BTreeMap::new();
        m.insert("ok", Value::Bool(true));
        m.insert("source", Value::String(s.source.clone()));
        m.insert("locationName", Value::String(s.location_name.clone()));
        m.insert("country", Value::String(s.country.clone()));
        m.insert("latitude", serde_json::json!(s.latitude));
        m.insert("longitude", serde_json::json!(s.longitude));
        m.insert("temperatureC", serde_json::json!(s.temperature_c));
        m.insert("weatherCode", serde_json::json!(s.weather_code));
        m.insert("isDay", Value::Bool(s.is_day));
        m.insert("precipitation", serde_json::json!(s.precipitation));
        m.insert("cloudCover", serde_json::json!(s.cloud_cover));
        Some(serde_json::to_string(&m).unwrap_or_default())
    }
}

/// Where the next forecast should be requested from.
#[derive(Clone, Debug, PartialEq)]
pub enum LocatePlan {
    Region { id: String, lat: f64, lon: f64, name: String },
    Coords { lat: f64, lon: f64, name: String },
    City { city: String },
    Ip,
}

pub fn locate_plan(region_mode: &str, follows_region: bool, city: &str, lat: Option<f64>, lon: Option<f64>) -> LocatePlan {
    let mode = crate::regions::normalize_mode(region_mode);
    if follows_region && mode != "auto" && mode != "default" {
        let r = crate::regions::get(&mode);
        return LocatePlan::Region { id: r.id.into(), lat: r.lat, lon: r.lon, name: r.weather_city.into() };
    }
    if let (Some(lat), Some(lon)) = (lat, lon) {
        let name = if city.trim().is_empty() {
            format!("{}, {}", format_coord(lat), format_coord(lon))
        } else {
            city.to_string()
        };
        return LocatePlan::Coords { lat, lon, name };
    }
    if !city.trim().is_empty() {
        return LocatePlan::City { city: city.trim().to_string() };
    }
    LocatePlan::Ip
}

fn format_coord(v: f64) -> String {
    format!("{v:.2}")
}
