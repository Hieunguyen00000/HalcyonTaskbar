//! `config.json` compatibility with Halcyon Taskbar v5.5.0 (schema 56).
//! Comments and trailing commas are accepted. A corrupt file does not stop the app.

use crate::color::Rgba;
use crate::effects;
use crate::regions;
use crate::seasons;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const CURRENT_CONFIG_VERSION: i32 = 56;
pub const OFFICIAL_UPDATE_REPO: &str = "Hieunguyen00000/HalcyonTaskbar";
pub const LEGACY_UPDATE_REPO: &str = "Hieunguyen00000/AudioTaskbar";
pub const DEFAULT_TRAIN_CYCLE_MINUTES: f32 = 2.0;
pub const MIN_DAY_CYCLE_MINUTES: f32 = 0.5;
pub const MAX_DAY_CYCLE_MINUTES: f32 = 10080.0;
pub const DEFAULT_WEATHER_CYCLE_MINUTES: f32 = 12.5;
pub const MIN_WEATHER_CYCLE_MINUTES: f32 = 0.5;
pub const MAX_WEATHER_CYCLE_MINUTES: f32 = 1440.0;
pub const MIN_SEASON_CYCLE_MINUTES: f32 = 0.5;
pub const MAX_SEASON_CYCLE_MINUTES: f32 = 10080.0;
pub const MIN_AIRPLANE_CYCLE_MINUTES: f32 = 0.5;
pub const MAX_AIRPLANE_CYCLE_MINUTES: f32 = 240.0;
pub const DEFAULT_AIRPLANE_CYCLE_MINUTES: f32 = 3.0;

pub const WEATHER_OFF: &str = "off";
pub const WEATHER_INTERVAL: &str = "interval";
pub const WEATHER_RANDOM: &str = "random";

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub bar_count: i32,
    pub sensitivity: f32,
    pub auto_gain: bool,
    pub opacity: f32,
    pub bar_opacity: f32,
    pub color_low: String,
    pub color_mid: String,
    pub color_high: String,
    pub bar_color: String,
    pub bar_color_by_frequency: bool,
    pub fps: i32,
    pub fft_size: i32,
    pub mode: String,
    pub bar_height_percent: f32,
    pub bar_gap_percent: f32,
    pub smoothing: f32,
    pub color_attack: f32,
    pub color_release: f32,
    pub min_freq: f32,
    pub max_freq: f32,
    pub show_on_all_monitors: bool,
    pub peak_hold: bool,
    pub peak_decay: f32,
    pub hide_when_fullscreen: bool,
    pub preset: String,
    pub intensity: f32,
    pub idle_fade: bool,
    pub idle_fade_seconds: f32,
    pub icon_safe_fade: bool,
    pub icon_safe_padding: i32,
    pub fuse_into_taskbar: bool,
    pub make_taskbar_transparent: bool,
    pub hotkey: String,
    pub backdrop_opacity: f32,
    pub block_wallpaper: bool,
    pub mirrored_bars: bool,
    pub show_spectrum: bool,
    pub show_waveform: bool,
    pub show_weather: bool,
    pub show_weather_ambient: bool,
    pub weather_position: String,
    pub weather_units: String,
    pub weather_city: String,
    pub weather_latitude: Option<f64>,
    pub weather_longitude: Option<f64>,
    pub weather_refresh_minutes: i32,
    pub weather_on_primary_only: bool,
    pub enable_audio: bool,
    pub show_train: bool,
    pub show_cyclist: bool,
    pub show_ambient_details: bool,
    pub show_weather_effects: bool,
    pub weather_preview: String,
    pub train_crossing_minutes: f32,
    pub region_mode: String,
    pub show_weather_hud: bool,
    pub weather_follows_region: bool,
    pub tap_timeout_seconds: f32,
    pub tap_mode: String,
    pub time_mode: String,
    pub day_cycle_minutes: f32,
    pub day_cycle_offset_hours: f32,
    pub config_version: i32,
    pub start_minimized: bool,
    pub auto_update_enabled: bool,
    pub auto_update_silent_install: bool,
    pub update_repo: String,
    pub update_feed_url: String,
    pub show_icon_padding: bool,
    pub tray_contrast: String,
    pub season: String,
    pub season_cycle_enabled: bool,
    pub season_cycle_minutes: f32,
    pub weather_cycle_mode: Option<String>,
    pub weather_cycle_minutes: f32,
    pub weather_cycle_random_minutes: f32,
    pub weather_cycle_random_min_minutes: f32,
    pub weather_cycle_random_max_minutes: f32,
    pub sound_master_volume: i32,
    pub sound_volumes: BTreeMap<String, i32>,
    pub sound_auto_mix: bool,
    pub sound_manual: Vec<String>,
    pub language: String,
    pub show_airplane: bool,
    pub airplane_cycle_minutes: f32,
    pub rgba_low: Rgba,
    pub rgba_mid: Rgba,
    pub rgba_high: Rgba,
    pub rgba_bar: Rgba,
    pub effective_opacity: f32,
    pub effective_bar_opacity: f32,
    /// Runtime only (never saved): weather chosen by "Ngẫu nhiên".
    pub runtime_weather: Option<String>,
    /// Runtime only (never saved): season resolved for "Tự đổi mùa" / "Thực tế".
    pub runtime_season: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self::fresh()
    }
}

impl AppConfig {
    pub fn fresh() -> Self {
        let mut c = Self::raw_defaults();
        c.config_version = CURRENT_CONFIG_VERSION;
        c.normalize();
        c
    }

    /// Field defaults of `new AppConfig()` before `Normalize`.
    pub fn new_raw() -> Self {
        Self::raw_defaults()
    }

    fn raw_defaults() -> Self {
        Self {
            bar_count: 72,
            sensitivity: 1.0,
            auto_gain: true,
            opacity: 0.52,
            bar_opacity: 0.78,
            color_low: "#071526".into(),
            color_mid: "#2EE6A6".into(),
            color_high: "#7AE7FF".into(),
            bar_color: "#E8F4FF".into(),
            bar_color_by_frequency: true,
            fps: 30,
            fft_size: 2048,
            mode: "diorama".into(),
            bar_height_percent: 62.0,
            bar_gap_percent: 32.0,
            smoothing: 0.72,
            color_attack: 0.28,
            color_release: 0.07,
            min_freq: 30.0,
            max_freq: 16000.0,
            show_on_all_monitors: true,
            peak_hold: true,
            peak_decay: 0.025,
            hide_when_fullscreen: true,
            preset: "aurora".into(),
            intensity: 1.0,
            idle_fade: false,
            idle_fade_seconds: 1.6,
            icon_safe_fade: true,
            icon_safe_padding: 28,
            fuse_into_taskbar: false,
            make_taskbar_transparent: false,
            hotkey: "F8".into(),
            backdrop_opacity: 1.0,
            block_wallpaper: true,
            mirrored_bars: true,
            show_spectrum: false,
            show_waveform: false,
            show_weather: true,
            show_weather_ambient: true,
            weather_position: "left".into(),
            weather_units: "celsius".into(),
            weather_city: String::new(),
            weather_latitude: None,
            weather_longitude: None,
            weather_refresh_minutes: 15,
            weather_on_primary_only: true,
            enable_audio: false,
            show_train: true,
            show_cyclist: true,
            show_ambient_details: true,
            show_weather_effects: true,
            weather_preview: "live".into(),
            train_crossing_minutes: DEFAULT_TRAIN_CYCLE_MINUTES,
            region_mode: "auto".into(),
            show_weather_hud: false,
            weather_follows_region: false,
            tap_timeout_seconds: 3.5,
            tap_mode: "auto".into(),
            time_mode: "cycle".into(),
            day_cycle_minutes: 30.0,
            day_cycle_offset_hours: 0.0,
            config_version: 0,
            start_minimized: false,
            auto_update_enabled: true,
            auto_update_silent_install: true,
            update_repo: OFFICIAL_UPDATE_REPO.into(),
            update_feed_url: String::new(),
            show_icon_padding: true,
            tray_contrast: "auto".into(),
            season: "summer".into(),
            season_cycle_enabled: false,
            season_cycle_minutes: 30.0,
            weather_cycle_mode: None,
            weather_cycle_minutes: 0.0,
            weather_cycle_random_minutes: 0.0,
            weather_cycle_random_min_minutes: 0.0,
            weather_cycle_random_max_minutes: 0.0,
            sound_master_volume: 0,
            sound_volumes: BTreeMap::new(),
            sound_auto_mix: true,
            sound_manual: Vec::new(),
            language: "vi".into(),
            show_airplane: true,
            airplane_cycle_minutes: DEFAULT_AIRPLANE_CYCLE_MINUTES,
            rgba_low: Rgba::rgb(0, 0, 0),
            rgba_mid: Rgba::rgb(0, 0, 0),
            rgba_high: Rgba::rgb(0, 0, 0),
            rgba_bar: Rgba::rgb(0, 0, 0),
            effective_opacity: 0.0,
            effective_bar_opacity: 0.0,
            runtime_weather: None,
            runtime_season: None,
        }
    }

    /// v4 retirement applied by the running host (not by a bare parse).
    pub fn retire_audio_engine(&mut self) {
        self.show_spectrum = false;
        self.show_waveform = false;
        self.enable_audio = false;
        self.normalize();
    }

    pub fn effective_weather<'a>(&'a self, runtime: Option<&'a str>) -> &'a str {
        if let Some(r) = runtime {
            return r;
        }
        if let Some(r) = self.runtime_weather.as_deref() {
            return r;
        }
        if self.weather_preview == WEATHER_RANDOM {
            "live"
        } else {
            &self.weather_preview
        }
    }

    /// Season shown right now. A fixed season is itself; cycle/real fall back to the real season at TP.HCM until a runtime value is set.
    pub fn effective_season(&self, runtime: Option<&str>) -> String {
        if let Some(r) = runtime {
            return r.to_string();
        }
        if let Some(r) = &self.runtime_season {
            return r.clone();
        }
        if seasons::is_fixed(&self.season) {
            return self.season.clone();
        }
        seasons::real_at(utc_now_civil(), seasons::FALLBACK_LATITUDE).id().to_string()
    }

    pub fn normalize(&mut self) {
        self.bar_count = self.bar_count.clamp(8, 256);
        self.sensitivity = finite_or(self.sensitivity, 1.0).clamp(0.05, 8.0);
        self.opacity = finite_or(self.opacity, 0.52).clamp(0.0, 1.0);
        self.bar_opacity = finite_or(self.bar_opacity, 0.78).clamp(0.0, 1.0);
        self.fps = self.fps.clamp(15, 90);
        let mut fft = self.fft_size;
        if fft < 512 {
            fft = 512;
        }
        if fft > 8192 {
            fft = 8192;
        }
        let mut p = 1;
        while p < fft {
            p <<= 1;
        }
        self.fft_size = p;
        self.bar_height_percent = finite_or(self.bar_height_percent, 62.0).clamp(10.0, 100.0);
        self.bar_gap_percent = finite_or(self.bar_gap_percent, 32.0).clamp(0.0, 80.0);
        self.smoothing = finite_or(self.smoothing, 0.72).clamp(0.0, 0.95);
        self.color_attack = finite_or(self.color_attack, 0.28).clamp(0.01, 1.0);
        self.color_release = finite_or(self.color_release, 0.07).clamp(0.01, 1.0);
        self.min_freq = finite_or(self.min_freq, 30.0).clamp(10.0, 2000.0);
        self.max_freq = finite_or(self.max_freq, 16000.0).clamp(200.0, 24000.0).max(self.min_freq + 100.0);
        self.peak_decay = finite_or(self.peak_decay, 0.025).clamp(0.005, 0.5);
        self.intensity = finite_or(self.intensity, 1.0).clamp(0.25, 2.0);
        self.idle_fade_seconds = finite_or(self.idle_fade_seconds, 1.6).clamp(0.3, 8.0);
        self.icon_safe_padding = self.icon_safe_padding.clamp(0, 200);
        self.tray_contrast = normalize_tray(&self.tray_contrast);
        self.weather_refresh_minutes = self.weather_refresh_minutes.clamp(5, 120);
        self.train_crossing_minutes = if self.train_crossing_minutes.is_finite() {
            self.train_crossing_minutes.clamp(0.25, 240.0)
        } else {
            DEFAULT_TRAIN_CYCLE_MINUTES
        };
        self.airplane_cycle_minutes = if self.airplane_cycle_minutes.is_finite() && self.airplane_cycle_minutes > 0.0 {
            self.airplane_cycle_minutes.clamp(MIN_AIRPLANE_CYCLE_MINUTES, MAX_AIRPLANE_CYCLE_MINUTES)
        } else {
            DEFAULT_AIRPLANE_CYCLE_MINUTES
        };
        self.time_mode = normalize_time_mode(&self.time_mode);
        self.day_cycle_minutes = if self.day_cycle_minutes.is_finite() && self.day_cycle_minutes > 0.0 {
            self.day_cycle_minutes.clamp(MIN_DAY_CYCLE_MINUTES, MAX_DAY_CYCLE_MINUTES)
        } else {
            30.0
        };
        self.day_cycle_offset_hours = round_cycle_offset(self.day_cycle_offset_hours);
        self.region_mode = regions::normalize_mode(&self.region_mode);
        let tap = self.tap_mode.trim().to_lowercase();
        self.tap_mode = if matches!(tap.as_str(), "off" | "safe" | "false") { "off" } else { "auto" }.into();
        self.tap_timeout_seconds = if self.tap_timeout_seconds.is_finite() {
            self.tap_timeout_seconds.clamp(1.5, 8.0)
        } else {
            3.5
        };
        self.update_repo = self.update_repo.trim().trim_matches('/').to_string();
        if self.update_repo.is_empty() || self.update_repo.chars().filter(|c| *c == '/').count() != 1 || is_legacy_update_repo(&self.update_repo) {
            self.update_repo = OFFICIAL_UPDATE_REPO.into();
        }
        self.update_feed_url = self.update_feed_url.trim().to_string();
        self.season = seasons::normalize_mode(&self.season);
        if self.season_cycle_enabled {
            self.season = seasons::CYCLE.into();
            self.season_cycle_enabled = false;
        }
        self.season_cycle_minutes = if self.season_cycle_minutes.is_finite() && self.season_cycle_minutes > 0.0 {
            self.season_cycle_minutes.clamp(MIN_SEASON_CYCLE_MINUTES, MAX_SEASON_CYCLE_MINUTES)
        } else {
            30.0
        };
        let legacy_cycle = normalize_weather_cycle_mode(self.weather_cycle_mode.as_deref().unwrap_or(""));
        self.weather_cycle_random_minutes = resolve_weather_cycle_minutes(
            self.weather_cycle_random_minutes,
            self.weather_cycle_random_min_minutes,
            self.weather_cycle_random_max_minutes,
            &legacy_cycle,
            self.weather_cycle_minutes,
        );
        self.weather_cycle_mode = None;
        self.weather_cycle_minutes = 0.0;
        self.weather_cycle_random_min_minutes = 0.0;
        self.weather_cycle_random_max_minutes = 0.0;
        self.language = crate::i18n::normalize(&self.language).into();
        self.sound_master_volume = self.sound_master_volume.clamp(0, 100);
        let old = std::mem::take(&mut self.sound_volumes);
        let mut vols = BTreeMap::new();
        for id in effects::IDS {
            let v = old.get(id).copied().unwrap_or(0).clamp(0, 100);
            vols.insert(id.to_string(), v);
        }
        self.sound_volumes = vols;
        let mut manual = Vec::new();
        for id in std::mem::take(&mut self.sound_manual) {
            if effects::is_known(&id) && !manual.contains(&id) {
                manual.push(id);
            }
        }
        self.sound_manual = manual;
        if !self.update_feed_url.is_empty() && !is_http_url(&self.update_feed_url) {
            self.update_feed_url.clear();
        }
        self.mode = self.mode.trim().to_lowercase();
        if !matches!(self.mode.as_str(), "diorama" | "scene" | "spectrum" | "waveform" | "both") {
            self.mode = "diorama".into();
        } else if matches!(self.mode.as_str(), "spectrum" | "waveform" | "both") && !self.show_spectrum && !self.show_waveform {
            self.show_spectrum = self.mode == "spectrum" || self.mode == "both";
            self.show_waveform = self.mode == "waveform" || self.mode == "both";
        }
        self.weather_preview = normalize_weather_preview(&self.weather_preview);
        if legacy_cycle != WEATHER_OFF {
            self.weather_preview = WEATHER_RANDOM.into();
        }
        let pos = self.weather_position.trim().to_lowercase();
        self.weather_position = if pos == "right" { "right" } else { "left" }.into();
        let units = self.weather_units.trim().to_lowercase();
        self.weather_units = if matches!(units.as_str(), "f" | "fahrenheit" | "°f") {
            "fahrenheit"
        } else {
            "celsius"
        }
        .into();
        self.weather_city = self.weather_city.trim().to_string();
        self.preset = self.preset.trim().to_lowercase();
        if self.hotkey.trim().is_empty() {
            self.hotkey = "F8".into();
        } else {
            self.hotkey = self.hotkey.trim().to_string();
        }
        self.block_wallpaper = true;
        self.backdrop_opacity = 1.0;
        self.rgba_low = Rgba::parse(&self.color_low, Rgba::rgb(7, 21, 38));
        self.rgba_mid = Rgba::parse(&self.color_mid, Rgba::rgb(46, 230, 166));
        self.rgba_high = Rgba::parse(&self.color_high, Rgba::rgb(122, 231, 255));
        self.rgba_bar = Rgba::parse(&self.bar_color, Rgba::rgb(232, 244, 255));
        self.effective_opacity = (self.opacity * self.intensity).clamp(0.0, 1.0);
        self.effective_bar_opacity = (self.bar_opacity * self.intensity).clamp(0.0, 1.0);
    }

    pub fn apply_weather_override_selection(&mut self, weather_mode: &str) -> bool {
        self.weather_preview = weather_mode.to_string();
        let before = self.time_mode.clone();
        self.normalize();
        if self.weather_preview == "night" {
            self.time_mode = "night".into();
        }
        if self.weather_preview == "snow" {
            self.season = "winter".into();
        }
        self.time_mode != normalize_time_mode(&before)
    }

    pub fn apply_season_selection(&mut self, season: &str) {
        self.season = seasons::normalize_mode(season);
        if self.season != "winter" && self.weather_preview == "snow" {
            self.weather_preview = "live".into();
        }
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

fn utc_now_civil() -> crate::time::CivilTime {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    crate::time::CivilTime::from_unix_seconds(secs)
}

pub fn is_legacy_update_repo(repo: &str) -> bool {
    repo.trim().trim_matches('/').eq_ignore_ascii_case(LEGACY_UPDATE_REPO)
}

pub fn normalize_time_mode(mode: &str) -> String {
    let m = mode.trim().to_lowercase();
    match m.as_str() {
        "real" | "clock" | "thuc" | "that" | "theo gio that" | "theo giờ thật" => "real",
        "day" | "ngay" | "ngày" | "ban ngay" | "ban ngày" | "co dinh ban ngay" | "cố định ban ngày" | "fixed-day" => "day",
        "night" | "dem" | "đêm" | "ban dem" | "ban đêm" | "co dinh ban dem" | "cố định ban đêm" | "fixed-night" => "night",
        _ => "cycle",
    }
    .into()
}

pub fn normalize_tray(value: &str) -> String {
    match value.trim().to_lowercase().as_str() {
        "plate" | "scrim" | "backing" => "plate",
        "off" | "none" | "system" => "off",
        _ => "auto",
    }
    .into()
}

pub fn normalize_weather_cycle_mode(mode: &str) -> String {
    match regions::fold(mode.trim()).as_str() {
        "interval" | "fixed" | "time" | "theo thoi gian" | "theo khoang thoi gian" => WEATHER_INTERVAL.into(),
        "random" | "ngau nhien" => WEATHER_RANDOM.into(),
        _ => WEATHER_OFF.into(),
    }
}

pub fn normalize_weather_preview(text: &str) -> String {
    match text.trim().to_lowercase().as_str() {
        "random" | "ngau nhien" | "ngẫu nhiên" => WEATHER_RANDOM.into(),
        "sunny" | "nang" | "nắng" | "nắng đẹp" | "nang dep" => "sunny".into(),
        "cloudy" | "may" | "mây" | "mây trôi" | "may troi" => "cloudy".into(),
        "rain" | "mua" | "mưa" | "mưa rào" | "mua rao" => "rain".into(),
        "storm" | "giong" | "giông" | "giông bão" | "giong bao" => "storm".into(),
        "night" | "dem" | "đêm" | "đêm sao" | "dem sao" => "night".into(),
        "snow" | "tuyet" | "tuyết" | "tuyết rơi" | "tuyet roi" => "snow".into(),
        _ => "live".into(),
    }
}

pub fn resolve_weather_cycle_minutes(minutes: f32, min: f32, max: f32, legacy_mode: &str, legacy_interval: f32) -> f32 {
    let raw = if let Some(v) = try_weather_minutes(minutes) {
        v
    } else if legacy_mode == WEATHER_INTERVAL {
        if let Some(v) = try_weather_minutes(legacy_interval) {
            v
        } else {
            average_range(min, max)
        }
    } else {
        average_range(min, max)
    };
    round1_away(raw).clamp(MIN_WEATHER_CYCLE_MINUTES, MAX_WEATHER_CYCLE_MINUTES)
}

fn average_range(min: f32, max: f32) -> f32 {
    let lo = try_weather_minutes(min);
    let hi = try_weather_minutes(max);
    match (lo, hi) {
        (Some(a), Some(b)) => (a + b) / 2.0,
        (Some(a), None) => a,
        (None, Some(b)) => b,
        _ => DEFAULT_WEATHER_CYCLE_MINUTES,
    }
}

fn try_weather_minutes(value: f32) -> Option<f32> {
    if value.is_finite() && value > 0.0 {
        Some(value.clamp(MIN_WEATHER_CYCLE_MINUTES, MAX_WEATHER_CYCLE_MINUTES))
    } else {
        None
    }
}

fn round1_away(x: f32) -> f32 {
    let s = if x >= 0.0 { 1.0 } else { -1.0 };
    let y = (x * 10.0).abs();
    let f = y.floor();
    let r = if y - f >= 0.5 { f + 1.0 } else { f };
    s * r / 10.0
}

fn is_http_url(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && s.len() > 8
}

fn migrate(cfg: &mut AppConfig) {
    if cfg.config_version >= CURRENT_CONFIG_VERSION {
        return;
    }
    if cfg.config_version < 51 && (cfg.train_crossing_minutes - 25.0).abs() < 0.01 {
        cfg.train_crossing_minutes = DEFAULT_TRAIN_CYCLE_MINUTES;
    }
    if cfg.config_version < 54 {
        cfg.sound_master_volume = 0;
        cfg.sound_volumes = effects::IDS.into_iter().map(|id| (id.to_string(), 0)).collect();
        cfg.season = "summer".into();
        cfg.season_cycle_enabled = false;
        cfg.weather_cycle_mode = Some("off".into());
        cfg.show_icon_padding = true;
        cfg.show_weather_hud = false;
    }
    if cfg.config_version < 55 {
        cfg.show_airplane = true;
        cfg.airplane_cycle_minutes = DEFAULT_AIRPLANE_CYCLE_MINUTES;
        cfg.sound_volumes.entry("airplane".into()).or_insert(0);
    }
    if cfg.config_version < 56 {
        cfg.sound_auto_mix = true;
        let vols = cfg.sound_volumes.clone();
        cfg.sound_manual = effects::IDS
            .into_iter()
            .filter(|id| cfg.sound_master_volume > 0 || vols.get(*id).copied().unwrap_or(0) > 0)
            .map(|s| s.to_string())
            .collect();
    }
    cfg.config_version = CURRENT_CONFIG_VERSION;
}

pub fn parse_config_str(text: &str) -> Result<AppConfig, String> {
    let stripped = strip_json(text);
    let value: Value = serde_json::from_str(&stripped).map_err(|e| e.to_string())?;
    let mut cfg = from_value(&value)?;
    migrate(&mut cfg);
    cfg.normalize();
    Ok(cfg)
}

fn should_persist_migration(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.contains("hieunguyen00000/audiotaskbar") {
        return true;
    }
    let stripped = strip_json(text);
    let Ok(value) = serde_json::from_str::<Value>(&stripped) else {
        return false;
    };
    match value.get("configVersion").and_then(|v| v.as_i64()) {
        Some(v) if v >= i64::from(CURRENT_CONFIG_VERSION) => false,
        _ => true,
    }
}

pub fn load_path(path: &Path) -> (AppConfig, Option<String>) {
    if !path.exists() {
        return (AppConfig::fresh(), None);
    }
    match fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() || text.trim() == "null" => (AppConfig::fresh(), None),
        Ok(text) => match parse_config_str(&text) {
            Ok(cfg) => {
                if should_persist_migration(&text) {
                    let _ = save_path(path, &cfg);
                }
                (cfg, None)
            }
            Err(err) => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let backup = path.with_file_name(format!(
                    "config.json.corrupt-{stamp}"
                ));
                let _ = fs::copy(path, backup);
                let fresh = AppConfig::fresh();
                let _ = save_path(path, &fresh);
                (fresh, Some(err))
            }
        },
        Err(e) => {
            let fresh = AppConfig::fresh();
            (fresh, Some(e.to_string()))
        }
    }
}

pub fn save_path(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    let mut cfg = cfg.clone();
    cfg.normalize();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if path.exists() {
        let bak = path.with_file_name("config.json.bak");
        fs::copy(path, &bak).map_err(|e| format!("config backup: {e}"))?;
    }
    let body = to_pretty_json(&cfg);
    let tmp = path.with_file_name("config.json.tmp");
    fs::write(&tmp, body).map_err(|e| e.to_string())?;
    replace_file(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e
    })
}

fn replace_file(from: &Path, to: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
        }
        let wide = |p: &Path| p.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<_>>();
        let from_w = wide(from);
        let to_w = wide(to);
        // REPLACE_EXISTING | WRITE_THROUGH. Rename on Windows will not replace an existing file.
        let ok = unsafe { MoveFileExW(from_w.as_ptr(), to_w.as_ptr(), 0x1 | 0x8) };
        if ok == 0 {
            Err("config replace failed".into())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        fs::rename(from, to).map_err(|e| e.to_string())
    }
}

pub fn local_config_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("AudioTaskbar").join("config.json")
}

fn from_value(v: &Value) -> Result<AppConfig, String> {
    let obj = v.as_object().ok_or_else(|| "config root must be an object".to_string())?;
    let mut c = AppConfig::raw_defaults();
    // Missing configVersion is 0 so an old file migrates. A brand-new struct uses fresh().
    c.config_version = int_field(obj, "configVersion")?.unwrap_or(0);
    set_i32(&mut c.bar_count, obj, "barCount")?;
    set_f32(&mut c.sensitivity, obj, "sensitivity")?;
    set_bool(&mut c.auto_gain, obj, "autoGain")?;
    set_f32(&mut c.opacity, obj, "opacity")?;
    set_f32(&mut c.bar_opacity, obj, "barOpacity")?;
    set_string(&mut c.color_low, obj, "colorLow")?;
    set_string(&mut c.color_mid, obj, "colorMid")?;
    set_string(&mut c.color_high, obj, "colorHigh")?;
    set_string(&mut c.bar_color, obj, "barColor")?;
    set_bool(&mut c.bar_color_by_frequency, obj, "barColorByFrequency")?;
    set_i32(&mut c.fps, obj, "fps")?;
    set_i32(&mut c.fft_size, obj, "fftSize")?;
    set_string(&mut c.mode, obj, "mode")?;
    set_f32(&mut c.bar_height_percent, obj, "barHeightPercent")?;
    set_f32(&mut c.bar_gap_percent, obj, "barGapPercent")?;
    set_f32(&mut c.smoothing, obj, "smoothing")?;
    set_f32(&mut c.color_attack, obj, "colorAttack")?;
    set_f32(&mut c.color_release, obj, "colorRelease")?;
    set_f32(&mut c.min_freq, obj, "minFreq")?;
    set_f32(&mut c.max_freq, obj, "maxFreq")?;
    set_bool(&mut c.show_on_all_monitors, obj, "showOnAllMonitors")?;
    set_bool(&mut c.peak_hold, obj, "peakHold")?;
    set_f32(&mut c.peak_decay, obj, "peakDecay")?;
    set_bool(&mut c.hide_when_fullscreen, obj, "hideWhenFullscreen")?;
    set_string(&mut c.preset, obj, "preset")?;
    set_f32(&mut c.intensity, obj, "intensity")?;
    set_bool(&mut c.idle_fade, obj, "idleFade")?;
    set_f32(&mut c.idle_fade_seconds, obj, "idleFadeSeconds")?;
    set_bool(&mut c.icon_safe_fade, obj, "iconSafeFade")?;
    set_i32(&mut c.icon_safe_padding, obj, "iconSafePadding")?;
    set_bool(&mut c.fuse_into_taskbar, obj, "fuseIntoTaskbar")?;
    set_bool(&mut c.make_taskbar_transparent, obj, "makeTaskbarTransparent")?;
    set_string(&mut c.hotkey, obj, "hotkey")?;
    set_f32(&mut c.backdrop_opacity, obj, "backdropOpacity")?;
    set_bool(&mut c.block_wallpaper, obj, "blockWallpaper")?;
    set_bool(&mut c.mirrored_bars, obj, "mirroredBars")?;
    set_bool(&mut c.show_spectrum, obj, "showSpectrum")?;
    set_bool(&mut c.show_waveform, obj, "showWaveform")?;
    set_bool(&mut c.show_weather, obj, "showWeather")?;
    set_bool(&mut c.show_weather_ambient, obj, "showWeatherAmbient")?;
    set_string(&mut c.weather_position, obj, "weatherPosition")?;
    set_string(&mut c.weather_units, obj, "weatherUnits")?;
    set_string(&mut c.weather_city, obj, "weatherCity")?;
    c.weather_latitude = opt_f64(obj, "weatherLatitude")?;
    c.weather_longitude = opt_f64(obj, "weatherLongitude")?;
    set_i32(&mut c.weather_refresh_minutes, obj, "weatherRefreshMinutes")?;
    set_bool(&mut c.weather_on_primary_only, obj, "weatherOnPrimaryOnly")?;
    set_bool(&mut c.enable_audio, obj, "enableAudio")?;
    set_bool(&mut c.show_train, obj, "showTrain")?;
    set_bool(&mut c.show_cyclist, obj, "showCyclist")?;
    set_bool(&mut c.show_ambient_details, obj, "showAmbientDetails")?;
    set_bool(&mut c.show_weather_effects, obj, "showWeatherEffects")?;
    set_string(&mut c.weather_preview, obj, "weatherPreview")?;
    set_f32(&mut c.train_crossing_minutes, obj, "trainCrossingMinutes")?;
    set_string(&mut c.region_mode, obj, "regionMode")?;
    set_bool(&mut c.show_weather_hud, obj, "showWeatherHud")?;
    set_bool(&mut c.weather_follows_region, obj, "weatherFollowsRegion")?;
    set_f32(&mut c.tap_timeout_seconds, obj, "tapTimeoutSeconds")?;
    set_string(&mut c.tap_mode, obj, "tapMode")?;
    set_string(&mut c.time_mode, obj, "timeMode")?;
    set_f32(&mut c.day_cycle_minutes, obj, "dayCycleMinutes")?;
    set_f32(&mut c.day_cycle_offset_hours, obj, "dayCycleOffsetHours")?;
    set_bool(&mut c.start_minimized, obj, "startMinimized")?;
    set_bool(&mut c.auto_update_enabled, obj, "autoUpdateEnabled")?;
    set_bool(&mut c.auto_update_silent_install, obj, "autoUpdateSilentInstall")?;
    set_string(&mut c.update_repo, obj, "updateRepo")?;
    set_string(&mut c.update_feed_url, obj, "updateFeedUrl")?;
    set_bool(&mut c.show_icon_padding, obj, "showIconPadding")?;
    set_string(&mut c.tray_contrast, obj, "trayContrast")?;
    set_string(&mut c.season, obj, "season")?;
    set_bool(&mut c.season_cycle_enabled, obj, "seasonCycleEnabled")?;
    set_f32(&mut c.season_cycle_minutes, obj, "seasonCycleMinutes")?;
    if obj.contains_key("weatherCycleMode") {
        match &obj["weatherCycleMode"] {
            Value::Null => c.weather_cycle_mode = None,
            Value::String(s) => c.weather_cycle_mode = Some(s.clone()),
            _ => return Err("bad type weatherCycleMode".into()),
        }
    }
    set_f32(&mut c.weather_cycle_minutes, obj, "weatherCycleMinutes")?;
    set_f32(&mut c.weather_cycle_random_minutes, obj, "weatherCycleRandomMinutes")?;
    set_f32(&mut c.weather_cycle_random_min_minutes, obj, "weatherCycleRandomMinMinutes")?;
    set_f32(&mut c.weather_cycle_random_max_minutes, obj, "weatherCycleRandomMaxMinutes")?;
    set_i32(&mut c.sound_master_volume, obj, "soundMasterVolume")?;
    if let Some(sv) = obj.get("soundVolumes") {
        if sv.is_null() {
            c.sound_volumes.clear();
        } else if let Some(map) = sv.as_object() {
            c.sound_volumes.clear();
            for (k, v) in map {
                let n = v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).ok_or_else(|| format!("bad volume {k}"))?;
                c.sound_volumes.insert(k.clone(), n as i32);
            }
        } else {
            return Err("bad type soundVolumes".into());
        }
    }
    set_bool(&mut c.sound_auto_mix, obj, "soundAutoMix")?;
    if let Some(sm) = obj.get("soundManual") {
        if sm.is_null() {
            c.sound_manual.clear();
        } else if let Some(arr) = sm.as_array() {
            c.sound_manual = arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
            if arr.iter().any(|v| !v.is_string()) {
                return Err("bad type soundManual".into());
            }
        } else {
            return Err("bad type soundManual".into());
        }
    }
    set_string(&mut c.language, obj, "language")?;
    set_bool(&mut c.show_airplane, obj, "showAirplane")?;
    set_f32(&mut c.airplane_cycle_minutes, obj, "airplaneCycleMinutes")?;
    Ok(c)
}

fn set_i32(slot: &mut i32, obj: &Map<String, Value>, key: &str) -> Result<(), String> {
    if let Some(v) = int_field(obj, key)? {
        *slot = v;
    }
    Ok(())
}
fn set_f32(slot: &mut f32, obj: &Map<String, Value>, key: &str) -> Result<(), String> {
    if let Some(v) = f32_field(obj, key)? {
        *slot = v;
    }
    Ok(())
}
fn set_bool(slot: &mut bool, obj: &Map<String, Value>, key: &str) -> Result<(), String> {
    if let Some(v) = bool_field(obj, key)? {
        *slot = v;
    }
    Ok(())
}
fn set_string(slot: &mut String, obj: &Map<String, Value>, key: &str) -> Result<(), String> {
    if let Some(v) = string_field(obj, key)? {
        *slot = v;
    }
    Ok(())
}

fn int_field(obj: &Map<String, Value>, key: &str) -> Result<Option<i32>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).map(|v| Some(v as i32)).ok_or_else(|| format!("bad type {key}")),
        Some(_) => Err(format!("bad type {key}")),
    }
}
fn f32_field(obj: &Map<String, Value>, key: &str) -> Result<Option<f32>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_f64().map(|v| Some(v as f32)).ok_or_else(|| format!("bad type {key}")),
        Some(_) => Err(format!("bad type {key}")),
    }
}
fn bool_field(obj: &Map<String, Value>, key: &str) -> Result<Option<bool>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("bad type {key}")),
    }
}
fn string_field(obj: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("bad type {key}")),
    }
}
fn opt_f64(obj: &Map<String, Value>, key: &str) -> Result<Option<f64>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_f64().map(Some).ok_or_else(|| format!("bad type {key}")),
        Some(_) => Err(format!("bad type {key}")),
    }
}

/// C# writes `float` with a short round-trip. Casting the f32 bits to f64
/// turns 0.78 into 0.7799999713897705. Format as f32 first, then parse that text.
/// Two decimal places. A computed offset such as 1.6276245 is a hundredth of
/// an hour (about half a second on a 30 minute cycle), which is inside the
/// sky-jump tolerance and writes as a short float.
pub fn round_cycle_offset(hours: f32) -> f32 {
    if !hours.is_finite() {
        return 0.0;
    }
    let wrapped = hours.rem_euclid(24.0);
    let rounded = (wrapped * 100.0).round() / 100.0;
    if rounded >= 24.0 { 0.0 } else { rounded }
}

pub fn f32_token(n: f32) -> String {
    if !n.is_finite() {
        return "0".into();
    }
    if n.fract() == 0.0 && n.abs() < 1.0e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

pub fn json_f32(n: f32) -> Value {
    let text = f32_token(n);
    // Parsing the f32 text as f64 and letting serde reprint it turns some values
    // back into the long expansion (0.78 → 0.7799999713897705). When the reprint
    // matches, use a JSON number. When it does not, keep the f32 token for
    // `to_pretty_json` to splice in.
    if let Ok(num) = text.parse::<serde_json::Number>() {
        if num.to_string() == text {
            return Value::Number(num);
        }
    }
    Value::String(format!("__HALCYON_F32__{text}"))
}

fn json_f64(n: f64) -> Value {
    // A `float` that was widened to f64 (0.78 → 0.7799999713897705) is an exact
    // f32 bit pattern. Write that float's short token. Real coordinates are not
    // exact f32 values, so they keep their own shortest text.
    if n.is_finite() && (n as f32) as f64 == n {
        return json_f32(n as f32);
    }
    if !n.is_finite() {
        return Value::from(0);
    }
    let text = if n.fract() == 0.0 && n.abs() < 1.0e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    };
    if let Ok(num) = text.parse::<serde_json::Number>() {
        if num.to_string() == text {
            return Value::Number(num);
        }
    }
    Value::String(format!("__HALCYON_F32__{text}"))
}

fn splice_f32_tokens(raw: &str) -> String {
    const MARK: &str = "\"__HALCYON_F32__";
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find(MARK) {
        out.push_str(&rest[..at]);
        let after = &rest[at + MARK.len()..];
        let Some(end) = after.find('"') else {
            out.push_str(&rest[at..]);
            return out;
        };
        let token = &after[..end];
        let ok = !token.is_empty()
            && token.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E'));
        if ok {
            out.push_str(token);
            rest = &after[end + 1..];
        } else {
            out.push_str(&rest[at..at + MARK.len()]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

pub fn to_pretty_json(cfg: &AppConfig) -> String {
    let mut m = Map::new();
    let num_i = |n: i32| Value::Number(n.into());
    let num_f = |n: f32| json_f32(n);
    m.insert("barCount".into(), num_i(cfg.bar_count));
    m.insert("sensitivity".into(), num_f(cfg.sensitivity));
    m.insert("autoGain".into(), Value::Bool(cfg.auto_gain));
    m.insert("opacity".into(), num_f(cfg.opacity));
    m.insert("barOpacity".into(), num_f(cfg.bar_opacity));
    m.insert("colorLow".into(), Value::String(cfg.color_low.clone()));
    m.insert("colorMid".into(), Value::String(cfg.color_mid.clone()));
    m.insert("colorHigh".into(), Value::String(cfg.color_high.clone()));
    m.insert("barColor".into(), Value::String(cfg.bar_color.clone()));
    m.insert("barColorByFrequency".into(), Value::Bool(cfg.bar_color_by_frequency));
    m.insert("fps".into(), num_i(cfg.fps));
    m.insert("fftSize".into(), num_i(cfg.fft_size));
    m.insert("mode".into(), Value::String(cfg.mode.clone()));
    m.insert("barHeightPercent".into(), num_f(cfg.bar_height_percent));
    m.insert("barGapPercent".into(), num_f(cfg.bar_gap_percent));
    m.insert("smoothing".into(), num_f(cfg.smoothing));
    m.insert("colorAttack".into(), num_f(cfg.color_attack));
    m.insert("colorRelease".into(), num_f(cfg.color_release));
    m.insert("minFreq".into(), num_f(cfg.min_freq));
    m.insert("maxFreq".into(), num_f(cfg.max_freq));
    m.insert("showOnAllMonitors".into(), Value::Bool(cfg.show_on_all_monitors));
    m.insert("peakHold".into(), Value::Bool(cfg.peak_hold));
    m.insert("peakDecay".into(), num_f(cfg.peak_decay));
    m.insert("hideWhenFullscreen".into(), Value::Bool(cfg.hide_when_fullscreen));
    m.insert("preset".into(), Value::String(cfg.preset.clone()));
    m.insert("intensity".into(), num_f(cfg.intensity));
    m.insert("idleFade".into(), Value::Bool(cfg.idle_fade));
    m.insert("idleFadeSeconds".into(), num_f(cfg.idle_fade_seconds));
    m.insert("iconSafeFade".into(), Value::Bool(cfg.icon_safe_fade));
    m.insert("iconSafePadding".into(), num_i(cfg.icon_safe_padding));
    m.insert("fuseIntoTaskbar".into(), Value::Bool(cfg.fuse_into_taskbar));
    m.insert("makeTaskbarTransparent".into(), Value::Bool(cfg.make_taskbar_transparent));
    m.insert("hotkey".into(), Value::String(cfg.hotkey.clone()));
    m.insert("backdropOpacity".into(), num_f(cfg.backdrop_opacity));
    m.insert("blockWallpaper".into(), Value::Bool(cfg.block_wallpaper));
    m.insert("mirroredBars".into(), Value::Bool(cfg.mirrored_bars));
    m.insert("showSpectrum".into(), Value::Bool(cfg.show_spectrum));
    m.insert("showWaveform".into(), Value::Bool(cfg.show_waveform));
    m.insert("showWeather".into(), Value::Bool(cfg.show_weather));
    m.insert("showWeatherAmbient".into(), Value::Bool(cfg.show_weather_ambient));
    m.insert("weatherPosition".into(), Value::String(cfg.weather_position.clone()));
    m.insert("weatherUnits".into(), Value::String(cfg.weather_units.clone()));
    m.insert("weatherCity".into(), Value::String(cfg.weather_city.clone()));
    if let Some(v) = cfg.weather_latitude {
        m.insert("weatherLatitude".into(), json_f64(v));
    }
    if let Some(v) = cfg.weather_longitude {
        m.insert("weatherLongitude".into(), json_f64(v));
    }
    m.insert("weatherRefreshMinutes".into(), num_i(cfg.weather_refresh_minutes));
    m.insert("weatherOnPrimaryOnly".into(), Value::Bool(cfg.weather_on_primary_only));
    m.insert("enableAudio".into(), Value::Bool(cfg.enable_audio));
    m.insert("showTrain".into(), Value::Bool(cfg.show_train));
    m.insert("showCyclist".into(), Value::Bool(cfg.show_cyclist));
    m.insert("showAmbientDetails".into(), Value::Bool(cfg.show_ambient_details));
    m.insert("showWeatherEffects".into(), Value::Bool(cfg.show_weather_effects));
    m.insert("weatherPreview".into(), Value::String(cfg.weather_preview.clone()));
    m.insert("trainCrossingMinutes".into(), num_f(cfg.train_crossing_minutes));
    m.insert("regionMode".into(), Value::String(cfg.region_mode.clone()));
    m.insert("showWeatherHud".into(), Value::Bool(cfg.show_weather_hud));
    m.insert("weatherFollowsRegion".into(), Value::Bool(cfg.weather_follows_region));
    m.insert("tapTimeoutSeconds".into(), num_f(cfg.tap_timeout_seconds));
    m.insert("tapMode".into(), Value::String(cfg.tap_mode.clone()));
    m.insert("timeMode".into(), Value::String(cfg.time_mode.clone()));
    m.insert("dayCycleMinutes".into(), num_f(cfg.day_cycle_minutes));
    m.insert("dayCycleOffsetHours".into(), num_f(cfg.day_cycle_offset_hours));
    m.insert("configVersion".into(), num_i(cfg.config_version));
    m.insert("startMinimized".into(), Value::Bool(cfg.start_minimized));
    m.insert("autoUpdateEnabled".into(), Value::Bool(cfg.auto_update_enabled));
    m.insert("autoUpdateSilentInstall".into(), Value::Bool(cfg.auto_update_silent_install));
    m.insert("updateRepo".into(), Value::String(cfg.update_repo.clone()));
    m.insert("updateFeedUrl".into(), Value::String(cfg.update_feed_url.clone()));
    m.insert("showIconPadding".into(), Value::Bool(cfg.show_icon_padding));
    m.insert("trayContrast".into(), Value::String(cfg.tray_contrast.clone()));
    m.insert("season".into(), Value::String(cfg.season.clone()));
    m.insert("seasonCycleMinutes".into(), num_f(cfg.season_cycle_minutes));
    m.insert("weatherCycleRandomMinutes".into(), num_f(cfg.weather_cycle_random_minutes));
    m.insert("soundMasterVolume".into(), num_i(cfg.sound_master_volume));
    let mut vols = Map::new();
    for id in effects::IDS {
        vols.insert(id.into(), num_i(*cfg.sound_volumes.get(id).unwrap_or(&0)));
    }
    m.insert("soundVolumes".into(), Value::Object(vols));
    m.insert("soundAutoMix".into(), Value::Bool(cfg.sound_auto_mix));
    m.insert("soundManual".into(), Value::Array(cfg.sound_manual.iter().cloned().map(Value::String).collect()));
    m.insert("language".into(), Value::String(cfg.language.clone()));
    m.insert("showAirplane".into(), Value::Bool(cfg.show_airplane));
    m.insert("airplaneCycleMinutes".into(), num_f(cfg.airplane_cycle_minutes));
    let raw = serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_else(|_| "{}".into());
    splice_f32_tokens(&raw)
}

pub fn persisted_eq(a: &AppConfig, b: &AppConfig) -> bool {
    let mut a = a.clone();
    let mut b = b.clone();
    a.normalize();
    b.normalize();
    to_pretty_json(&a) == to_pretty_json(&b)
}

/// Strip `//` and `/* */` comments and trailing commas, without touching string contents.
/// A leading UTF-8 BOM (U+FEFF), which Notepad and PowerShell often write, is dropped first.
pub fn strip_json(src: &str) -> String {
    let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    let b = src.as_bytes();
    let mut raw = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            raw.push(b'"');
            i += 1;
            while i < b.len() {
                raw.push(b[i]);
                if b[i] == b'\\' && i + 1 < b.len() {
                    i += 1;
                    raw.push(b[i]);
                    i += 1;
                    continue;
                }
                let done = b[i] == b'"';
                i += 1;
                if done {
                    break;
                }
            }
            continue;
        }
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        raw.push(b[i]);
        i += 1;
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'"' {
            out.push(b'"');
            i += 1;
            while i < raw.len() {
                out.push(raw[i]);
                if raw[i] == b'\\' && i + 1 < raw.len() {
                    i += 1;
                    out.push(raw[i]);
                    i += 1;
                    continue;
                }
                let done = raw[i] == b'"';
                i += 1;
                if done {
                    break;
                }
            }
            continue;
        }
        if raw[i] == b',' {
            let mut j = i + 1;
            while j < raw.len() && raw[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < raw.len() && (raw[j] == b'}' || raw[j] == b']') {
                i += 1;
                continue;
            }
        }
        out.push(raw[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

#[cfg(test)]
mod bom_tests {
    use super::*;

    #[test]
    fn a_leading_utf8_bom_loads_and_the_save_stays_without_one() {
        let fresh = AppConfig::fresh();
        let body = to_pretty_json(&fresh);
        assert!(!body.starts_with('\u{FEFF}'));
        let bommed = format!("\u{FEFF}{body}");
        let parsed = parse_config_str(&bommed).expect("startup parse");
        assert_eq!(parsed.language, fresh.language);
        assert_eq!(parsed.hotkey, fresh.hotkey);

        let dir = std::env::temp_dir().join(format!("halcyon-bom-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, bommed.as_bytes()).unwrap();
        let (loaded, err) = load_path(&path);
        assert!(err.is_none(), "{err:?}");
        assert_eq!(loaded.hotkey, fresh.hotkey);
        let quarantined = std::fs::read_dir(&dir).unwrap().any(|e| {
            e.unwrap().file_name().to_string_lossy().starts_with("config.json.corrupt-")
        });
        assert!(!quarantined);

        save_path(&path, &loaded).unwrap();
        let saved = std::fs::read(&path).unwrap();
        assert_ne!(saved.get(..3), Some(&[0xEF, 0xBB, 0xBF][..]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
