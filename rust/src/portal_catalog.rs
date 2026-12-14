//! Every control the C# 5.5.0 settings window exposes, plus the tray actions
//! that change the same config keys. Names come from the interface language.
//! Values are clamped by `AppConfig::normalize` before they are shown or saved.

use crate::config::AppConfig;
use crate::i18n;
use crate::regions;
use crate::sounds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Combo,
    Check,
    Slider,
    Number,
    Button,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub id: &'static str,
    pub kind: Kind,
    pub name_key: &'static str,
    pub unit_key: Option<&'static str>,
    /// JSON key. Empty for buttons and for the registry-backed autostart check.
    pub config_key: &'static str,
}

pub const REGION_IDS: [&str; 10] = [
    "auto", "hcmc", "baria-vungtau", "hanoi", "danang-hoian", "tokyo", "paris", "sydney", "newyork", "default",
];
pub const WEATHER_IDS: [&str; 8] = ["live", "random", "sunny", "cloudy", "rain", "storm", "snow", "night"];
pub const SEASON_IDS: [&str; 6] = ["real", "cycle", "spring", "summer", "autumn", "winter"];
pub const TIME_IDS: [&str; 4] = ["cycle", "real", "day", "night"];
pub const HOTKEY_IDS: [&str; 4] = ["F8", "F9", "Ctrl+Alt+F8", "Ctrl+Shift+F8"];
pub const LANG_IDS: [&str; 4] = ["vi", "en", "ja", "zh-Hans"];

pub fn specs() -> &'static [Spec] {
    &SPECS
}

const SPECS: [Spec; 38] = [
    spec("region", Kind::Combo, "RowRegion", None, "regionMode"),
    spec("weather", Kind::Combo, "RowWeather", None, "weatherPreview"),
    spec("weatherMinutes", Kind::Number, "RowChangeEvery", Some("UnitMinutes"), "weatherCycleRandomMinutes"),
    spec("effects", Kind::Check, "RowWeatherEffects", None, "showWeatherEffects"),
    spec("season", Kind::Combo, "RowSeason", None, "season"),
    spec("seasonMinutes", Kind::Number, "RowSeasonLength", Some("UnitMinutes"), "seasonCycleMinutes"),
    spec("time", Kind::Combo, "RowDayNight", None, "timeMode"),
    spec("cycleMinutes", Kind::Number, "RowCycleLength", Some("UnitMinPerDay"), "dayCycleMinutes"),
    spec("train", Kind::Check, "RowTrain", None, "showTrain"),
    spec("trainMinutes", Kind::Number, "RowTrain", Some("UnitMinPerRun"), "trainCrossingMinutes"),
    spec("plane", Kind::Check, "RowPlane", None, "showAirplane"),
    spec("planeMinutes", Kind::Number, "RowPlane", Some("UnitMinPerRun"), "airplaneCycleMinutes"),
    spec("traffic", Kind::Check, "RowVehicles", None, "showCyclist"),
    spec("ambient", Kind::Check, "RowBackground", None, "showAmbientDetails"),
    spec("padding", Kind::Check, "RowPadding", None, "showIconPadding"),
    spec("master", Kind::Slider, "RowMasterVolume", None, "soundMasterVolume"),
    spec("automix", Kind::Check, "CheckAutoMix", None, "soundAutoMix"),
    spec("remix", Kind::Button, "ButtonRemix", None, ""),
    spec("rain", Kind::Slider, "Sound.rain", None, "soundVolumes"),
    spec("thunder", Kind::Slider, "Sound.thunder", None, "soundVolumes"),
    spec("wind", Kind::Slider, "Sound.wind", None, "soundVolumes"),
    spec("traffic-sound", Kind::Slider, "Sound.traffic", None, "soundVolumes"),
    spec("horns", Kind::Slider, "Sound.horns", None, "soundVolumes"),
    spec("train-sound", Kind::Slider, "Sound.train", None, "soundVolumes"),
    spec("airplane", Kind::Slider, "Sound.airplane", None, "soundVolumes"),
    spec("birds", Kind::Slider, "Sound.birds", None, "soundVolumes"),
    spec("insects", Kind::Slider, "Sound.insects", None, "soundVolumes"),
    spec("animals", Kind::Slider, "Sound.animals", None, "soundVolumes"),
    spec("waves", Kind::Slider, "Sound.waves", None, "soundVolumes"),
    spec("hotkey", Kind::Combo, "RowHotkey", None, "hotkey"),
    spec("language", Kind::Combo, "RowLanguage", None, "language"),
    spec("autostart", Kind::Check, "CheckAutostart", None, ""),
    spec("autoupdate", Kind::Check, "CheckAutoUpdate", None, "autoUpdateEnabled"),
    spec("startmin", Kind::Check, "CheckStartMinimized", None, "startMinimized"),
    spec("update", Kind::Button, "ButtonUpdate", None, ""),
    spec("save", Kind::Button, "ButtonSave", None, ""),
    spec("close", Kind::Button, "ButtonClose", None, ""),
    spec("exit", Kind::Button, "ButtonExit", None, ""),
];

/// Card the control belongs to. Empty for the save / close / exit row.
/// Matches the C# portal cards: scene, weather, season, scenery, sound, system, updates.
pub fn section_key(id: &str) -> &'static str {
    match id {
        "region" => "InfoTitle",
        "weather" | "weatherMinutes" | "effects" => "WeatherTitle",
        "season" | "seasonMinutes" => "SeasonTitle",
        "time" | "cycleMinutes" | "train" | "trainMinutes" | "plane" | "planeMinutes" | "traffic" | "ambient" | "padding" => "SceneryTitle",
        "master" | "automix" | "remix" | "rain" | "thunder" | "wind" | "traffic-sound" | "horns" | "train-sound" | "airplane" | "birds"
        | "insects" | "animals" | "waves" => "SoundTitle",
        "hotkey" | "language" | "autostart" | "autoupdate" | "startmin" => "SystemTitle",
        "update" => "UpdateTitle",
        _ => "",
    }
}

/// Client height of the settings window. Tall enough for `content`, at least
/// 560 when the work area allows it, and never taller than the work area.
pub fn portal_client_height(content: i32, work_client: i32) -> i32 {
    // Leave about 60 px so a 1020 px work area opens near 960, and the
    // window cannot extend under the taskbar.
    let limit = (work_client - 60).max(1);
    let floor = 560.min(limit);
    content.clamp(floor, limit)
}

/// How far the settings list can scroll. `content` is the unscrolled bottom of
/// the last row; `view` is the client height above the footer.
pub fn max_scroll_px(content: i32, view: i32) -> i32 {
    (content - view).max(0)
}

/// Client y of a row after scrolling. Every row whose height fits in `view`
/// can be placed fully inside it.
/// Wheel notches become pixels. `delta` is the raw `WM_MOUSEWHEEL` distance
/// (120 per notch, less for a high-resolution wheel). `lines` is
/// `SPI_GETWHEELSCROLLLINES` (3 by default). Each line is one settings row.
pub fn wheel_scroll_px(delta: i32, lines: i32) -> i32 {
    let lines = if lines < 0 { 10 } else { lines.max(1) };
    -delta * lines * 32 / 120
}

/// A caption row matches when the screen and a PrintWindow grab differ only
/// by antialiasing. A second copy of the last glyph pushes this over the limit.
pub fn caption_buffers_match(screen: &[u8], printed: &[u8]) -> bool {
    if screen.len() != printed.len() || screen.len() < 4 || screen.len() % 4 != 0 {
        return false;
    }
    let mut far = 0usize;
    for (a, b) in screen.chunks_exact(4).zip(printed.chunks_exact(4)) {
        let d = (a[0] as i32 - b[0] as i32).abs() + (a[1] as i32 - b[1] as i32).abs() + (a[2] as i32 - b[2] as i32).abs();
        if d > 48 {
            far += 1;
        }
    }
    far * 100 < (screen.len() / 4) * 2
}

pub fn row_fits_in_view(content_y: i32, row_h: i32, content: i32, view: i32) -> bool {
    if row_h > view || view <= 0 {
        return false;
    }
    let scroll = content_y.clamp(0, max_scroll_px(content, view));
    let shown = content_y - scroll;
    shown >= 0 && shown + row_h <= view
}

pub const SECTION_KEYS: [&str; 7] = [
    "InfoTitle",
    "WeatherTitle",
    "SeasonTitle",
    "SceneryTitle",
    "SoundTitle",
    "SystemTitle",
    "UpdateTitle",
];

const fn spec(id: &'static str, kind: Kind, name_key: &'static str, unit_key: Option<&'static str>, config_key: &'static str) -> Spec {
    Spec { id, kind, name_key, unit_key, config_key }
}

pub fn accessible_name(item: &Spec) -> String {
    let label = i18n::text(item.name_key);
    match item.unit_key {
        Some(unit) => format!("{label} ({})", i18n::text(unit)),
        None => label,
    }
}

/// Slider rows that still follow the scene get C#'s " · tự phối" suffix.
pub fn row_label(item: &Spec, cfg: &AppConfig) -> String {
    let name = accessible_name(item);
    let effect = sound_id(item.id);
    let name = if item.kind == Kind::Slider && item.id != "master" && cfg.sound_auto_mix && !cfg.sound_manual.iter().any(|s| s == effect) {
        format!("{name}{}", i18n::text("AutoSuffix"))
    } else {
        name
    };
    if item.kind == Kind::Slider {
        let value = if item.id == "master" {
            cfg.sound_master_volume
        } else {
            cfg.sound_volumes.get(effect).copied().unwrap_or(0)
        };
        format!("{name}  {value}")
    } else {
        name
    }
}

/// A failed register leaves the previous hotkey in charge.
pub fn active_hotkey<'a>(previous: &'a str, requested: &'a str, register_ok: bool) -> &'a str {
    if register_ok { requested } else { previous }
}

/// Button and checkbox captions treat `&` as a mnemonic. `&&` shows one ampersand.
pub fn button_caption(text: &str) -> String {
    text.replace('&', "&&")
}

pub fn uia_named_controls() -> Vec<(String, &'static str)> {
    specs()
        .iter()
        .map(|s| {
            let role = match s.kind {
                Kind::Combo => "ComboBox",
                Kind::Check => "CheckBox",
                Kind::Slider => "Slider",
                Kind::Number => "Edit",
                Kind::Button => "Button",
            };
            (accessible_name(s), role)
        })
        .collect()
}

pub fn combo_ids(id: &str) -> &'static [&'static str] {
    match id {
        "region" => &REGION_IDS,
        "weather" => &WEATHER_IDS,
        "season" => &SEASON_IDS,
        "time" => &TIME_IDS,
        "hotkey" => &HOTKEY_IDS,
        "language" => &LANG_IDS,
        _ => &[],
    }
}

pub fn combo_labels(id: &str) -> Vec<String> {
    match id {
        "region" => REGION_IDS.iter().map(|id| i18n::text(&format!("Region.{id}"))).collect(),
        "weather" => WEATHER_IDS.iter().map(|id| i18n::text(&format!("Weather.{id}"))).collect(),
        "season" => SEASON_IDS.iter().map(|id| i18n::text(&format!("Season.{id}"))).collect(),
        "time" => TIME_IDS.iter().map(|id| i18n::text(&format!("Time.{id}"))).collect(),
        "hotkey" => HOTKEY_IDS.iter().map(|s| (*s).to_string()).collect(),
        "language" => vec!["Tiếng Việt".into(), "English".into(), "日本語".into(), "中文（简体）".into()],
        _ => Vec::new(),
    }
}

pub fn combo_index(cfg: &AppConfig, id: &str) -> usize {
    let current = match id {
        "region" => cfg.region_mode.as_str(),
        "weather" => cfg.weather_preview.as_str(),
        "season" => cfg.season.as_str(),
        "time" => cfg.time_mode.as_str(),
        "hotkey" => cfg.hotkey.as_str(),
        "language" => cfg.language.as_str(),
        _ => return 0,
    };
    combo_ids(id).iter().position(|item| *item == current).unwrap_or(0)
}

pub fn checked(cfg: &AppConfig, id: &str) -> bool {
    match id {
        "effects" => cfg.show_weather_effects,
        "train" => cfg.show_train,
        "plane" => cfg.show_airplane,
        "traffic" => cfg.show_cyclist,
        "ambient" => cfg.show_ambient_details,
        "padding" => cfg.show_icon_padding,
        "automix" => cfg.sound_auto_mix,
        "autoupdate" => cfg.auto_update_enabled,
        "startmin" => cfg.start_minimized,
        _ => false,
    }
}

pub fn slider_value(cfg: &AppConfig, id: &str) -> i32 {
    if id == "master" {
        return cfg.sound_master_volume.clamp(0, 100);
    }
    let effect = sound_id(id);
    cfg.sound_volumes.get(effect).copied().unwrap_or(0).clamp(0, 100)
}

pub fn number_text(cfg: &AppConfig, id: &str) -> String {
    let value = match id {
        "weatherMinutes" => cfg.weather_cycle_random_minutes,
        "seasonMinutes" => cfg.season_cycle_minutes,
        "cycleMinutes" => cfg.day_cycle_minutes,
        "trainMinutes" => cfg.train_crossing_minutes,
        "planeMinutes" => cfg.airplane_cycle_minutes,
        _ => 0.0,
    };
    format_minutes(value)
}

pub fn number_visible(cfg: &AppConfig, id: &str) -> bool {
    match id {
        "weatherMinutes" => cfg.weather_preview == "random",
        "seasonMinutes" => cfg.season == "cycle",
        "cycleMinutes" => cfg.time_mode == "cycle",
        _ => true,
    }
}

pub fn apply_combo(cfg: &mut AppConfig, id: &str, index: usize) {
    let Some(value) = combo_ids(id).get(index).copied() else { return };
    match id {
        "region" => {
            cfg.region_mode = regions::normalize_mode(value);
        }
        "weather" => {
            cfg.apply_weather_override_selection(value);
        }
        "season" => cfg.apply_season_selection(value),
        "time" => cfg.time_mode = value.into(),
        "hotkey" => {
            if crate::hotkey::try_parse(value).is_some() {
                cfg.hotkey = value.into();
            }
        }
        "language" => cfg.language = i18n::normalize(value).into(),
        _ => {}
    }
    cfg.normalize();
}

pub fn apply_check(cfg: &mut AppConfig, id: &str, on: bool) {
    match id {
        "effects" => cfg.show_weather_effects = on,
        "train" => cfg.show_train = on,
        "plane" => cfg.show_airplane = on,
        "traffic" => cfg.show_cyclist = on,
        "ambient" => cfg.show_ambient_details = on,
        "padding" => cfg.show_icon_padding = on,
        "automix" => sounds::set_auto_mix(cfg, on, None),
        "autoupdate" => cfg.auto_update_enabled = on,
        "startmin" => cfg.start_minimized = on,
        _ => return,
    }
    cfg.normalize();
}

pub fn apply_slider(cfg: &mut AppConfig, id: &str, value: i32) {
    let value = value.clamp(0, 100);
    if id == "master" {
        cfg.sound_master_volume = value;
    } else {
        sounds::set_manual(cfg, sound_id(id), value);
    }
    cfg.normalize();
}

/// Rejects a blank or non-numeric edit. A valid number is clamped into the C# range.
pub fn apply_number(cfg: &mut AppConfig, id: &str, text: &str) -> bool {
    let Some(value) = parse_minutes(text) else { return false };
    match id {
        "weatherMinutes" => cfg.weather_cycle_random_minutes = value,
        "seasonMinutes" => cfg.season_cycle_minutes = value,
        "cycleMinutes" => cfg.day_cycle_minutes = value,
        "trainMinutes" => cfg.train_crossing_minutes = value,
        "planeMinutes" => cfg.airplane_cycle_minutes = value,
        _ => return false,
    }
    cfg.normalize();
    true
}

pub fn remix(cfg: &mut AppConfig) {
    // Automatic mix turns back on. Effects the user moved stay in `soundManual`;
    // only a slider edit changes that list.
    cfg.sound_auto_mix = true;
    cfg.normalize();
}

/// Tray menu command. `weather:rain`, `time:night`, `season:winter`, `region:hanoi`,
/// `toggle:train`, `contrast:plate`, `toggle:follows`.
pub fn apply_action(cfg: &mut AppConfig, action: &str) -> bool {
    if let Some(id) = action.strip_prefix("weather:") {
        if WEATHER_IDS.contains(&id) {
            cfg.apply_weather_override_selection(id);
            return true;
        }
        return false;
    }
    if let Some(id) = action.strip_prefix("time:") {
        if TIME_IDS.contains(&id) {
            cfg.time_mode = id.into();
            cfg.normalize();
            return true;
        }
        return false;
    }
    if let Some(id) = action.strip_prefix("season:") {
        if SEASON_IDS.contains(&id) {
            cfg.apply_season_selection(id);
            cfg.normalize();
            return true;
        }
        return false;
    }
    if let Some(id) = action.strip_prefix("region:") {
        let mode = regions::normalize_mode(id);
        let known = id.eq_ignore_ascii_case("auto") || regions::ALL.iter().any(|r| r.id == mode) && mode != "auto";
        if known {
            cfg.region_mode = mode;
            cfg.normalize();
            return true;
        }
        return false;
    }
    if let Some(id) = action.strip_prefix("contrast:") {
        if matches!(id, "auto" | "plate" | "off") {
            cfg.tray_contrast = id.into();
            cfg.normalize();
            return true;
        }
        return false;
    }
    if let Some(id) = action.strip_prefix("toggle:") {
        match id {
            "train" => cfg.show_train = !cfg.show_train,
            "plane" => cfg.show_airplane = !cfg.show_airplane,
            "traffic" => cfg.show_cyclist = !cfg.show_cyclist,
            "ambient" => cfg.show_ambient_details = !cfg.show_ambient_details,
            "effects" => cfg.show_weather_effects = !cfg.show_weather_effects,
            "padding" => cfg.show_icon_padding = !cfg.show_icon_padding,
            "follows" => cfg.weather_follows_region = !cfg.weather_follows_region,
            _ => return false,
        }
        cfg.normalize();
        return true;
    }
    false
}

fn sound_id(control_id: &str) -> &str {
    match control_id {
        "traffic-sound" => "traffic",
        "train-sound" => "train",
        other => other,
    }
}

pub fn parse_minutes(text: &str) -> Option<f32> {
    let trimmed = text.trim().replace(',', ".");
    if trimmed.is_empty() {
        return None;
    }
    let value = trimmed.parse::<f32>().ok()?;
    if value.is_finite() { Some(value) } else { None }
}

fn format_minutes(value: f32) -> String {
    if (value - value.round()).abs() < 0.001 {
        format!("{}", value.round() as i32)
    } else {
        format!("{value:.2}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{self, persisted_eq, AppConfig};

    #[test]
    fn every_portal_control_has_a_unique_name_and_a_role() {
        i18n::set("vi");
        let named = uia_named_controls();
        assert!(named.len() >= 30);
        let mut seen = std::collections::BTreeSet::new();
        for (name, role) in &named {
            assert!(!name.trim().is_empty(), "{role}");
            assert!(seen.insert(name.clone()), "duplicate UIA name {name}");
            assert!(matches!(*role, "ComboBox" | "CheckBox" | "Slider" | "Edit" | "Button"));
        }
        assert!(named.iter().any(|(n, r)| n == "Khu vực" && *r == "ComboBox"));
        assert!(named.iter().any(|(n, r)| n == "Lưu cấu hình" && *r == "Button"));
        assert!(named.iter().any(|(n, r)| n == "Âm lượng tổng" && *r == "Slider"));
    }

    #[test]
    fn every_portal_key_round_trips_through_config_json() {
        let mut cfg = AppConfig::fresh();
        apply_combo(&mut cfg, "region", 3);
        apply_combo(&mut cfg, "weather", 4);
        apply_combo(&mut cfg, "season", 4);
        apply_combo(&mut cfg, "time", 0);
        apply_combo(&mut cfg, "hotkey", 2);
        apply_combo(&mut cfg, "language", 0);
        apply_check(&mut cfg, "effects", false);
        apply_check(&mut cfg, "train", false);
        apply_check(&mut cfg, "plane", false);
        apply_check(&mut cfg, "traffic", false);
        apply_check(&mut cfg, "ambient", false);
        apply_check(&mut cfg, "padding", false);
        apply_check(&mut cfg, "automix", false);
        apply_check(&mut cfg, "autoupdate", false);
        apply_check(&mut cfg, "startmin", true);
        apply_slider(&mut cfg, "master", 40);
        for id in crate::effects::IDS {
            apply_slider(&mut cfg, id, 15);
        }
        assert!(apply_number(&mut cfg, "weatherMinutes", "12,5"));
        assert!(apply_number(&mut cfg, "seasonMinutes", "45"));
        assert!(apply_number(&mut cfg, "cycleMinutes", "20"));
        assert!(apply_number(&mut cfg, "trainMinutes", "1.5"));
        assert!(apply_number(&mut cfg, "planeMinutes", "4"));
        assert!(!apply_number(&mut cfg, "cycleMinutes", "nope"));
        cfg.normalize();
        let back = config::parse_config_str(&config::to_pretty_json(&cfg)).expect("json");
        assert!(persisted_eq(&cfg, &back));
        assert_eq!(back.region_mode, "hanoi");
        assert_eq!(back.weather_preview, "rain");
        assert_eq!(back.hotkey, "Ctrl+Alt+F8");
        assert!(!back.show_train);
        assert_eq!(back.sound_master_volume, 40);
        assert_eq!(back.sound_volumes.get("rain"), Some(&15));
        let pretty = config::to_pretty_json(&AppConfig::fresh());
        assert!(pretty.contains("0.78"), "{pretty}");
        assert!(!pretty.contains("779999"), "{pretty}");
        assert_eq!(config::json_f32(0.78).to_string(), "0.78");
        assert_eq!(config::json_f32(12.5).to_string(), "12.5");
        assert_eq!(config::json_f32(30.0).to_string(), "30");
        assert!((config::round_cycle_offset(1.6276245) - 1.63).abs() < 1e-4);
        assert_eq!(config::f32_token(config::round_cycle_offset(1.6276245)), "1.63");
        let mut offset = AppConfig::fresh();
        offset.day_cycle_offset_hours = 1.6276245;
        offset.normalize();
        let offset_json = config::to_pretty_json(&offset);
        assert!(offset_json.contains("\"dayCycleOffsetHours\": 1.63"), "{offset_json}");
        assert!(!offset_json.contains("1.6276245"), "{offset_json}");
        for n in [0.52f32, 0.78, 0.72, 0.28, 0.07, 0.025, 1.6, 3.5, 12.5, 0.95, 0.005, 1.5] {
            let got = config::json_f32(n).to_string();
            let expect = config::f32_token(n);
            assert_eq!(got, expect, "serde rewrote {n}");
        }
        assert_short_floats(&pretty);
        let mut ugly = String::from('{');
        for n in [0.52f32, 0.78, 0.72, 0.28, 0.07, 0.025, 1.6, 3.5, 12.5] {
            let long = format!("{}", n as f64);
            ugly.push_str(&format!("\"k{n}\": {long},"));
        }
        ugly.push_str("\"barOpacity\": ");
        ugly.push_str(&format!("{}", 0.78f32 as f64));
        ugly.push_str(", \"smoothing\": ");
        ugly.push_str(&format!("{}", 0.72f32 as f64));
        ugly.push_str(", \"colorRelease\": ");
        ugly.push_str(&format!("{}", 0.07f32 as f64));
        ugly.push_str(", \"peakDecay\": ");
        ugly.push_str(&format!("{}", 0.025f32 as f64));
        ugly.push_str(", \"idleFadeSeconds\": ");
        ugly.push_str(&format!("{}", 1.6f32 as f64));
        ugly.push_str(", \"opacity\": ");
        ugly.push_str(&format!("{}", 0.52f32 as f64));
        ugly.push_str(", \"colorAttack\": ");
        ugly.push_str(&format!("{}", 0.28f32 as f64));
        ugly.push_str(", \"tapTimeoutSeconds\": ");
        ugly.push_str(&format!("{}", 3.5f32 as f64));
        ugly.push_str(", \"intensity\": ");
        ugly.push_str(&format!("{}", 1.0f32 as f64));
        ugly.push_str(", \"backdropOpacity\": ");
        ugly.push_str(&format!("{}", 1.0f32 as f64));
        ugly.push('}');
        let loaded = config::parse_config_str(&ugly).expect("ugly");
        let again = config::to_pretty_json(&loaded);
        assert_short_floats(&again);
        assert!(again.contains("0.78"), "{again}");
        assert!(again.contains("0.72"), "{again}");
        assert!(again.contains("0.07"), "{again}");
        assert!(again.contains("0.025"), "{again}");
        assert!(again.contains("1.6"), "{again}");
        assert!(!again.contains("__HALCYON_F32__"), "{again}");
        let mut located = loaded;
        located.weather_latitude = Some(0.78f32 as f64);
        located.weather_longitude = Some(21.027763);
        let located_json = config::to_pretty_json(&located);
        assert!(located_json.contains("\"weatherLatitude\": 0.78"), "{located_json}");
        assert!(!located_json.contains("779999"), "{located_json}");
        assert!(located_json.contains("weatherLongitude"), "{located_json}");
        assert_short_floats(&located_json.lines().filter(|l| !l.contains("weatherLongitude")).collect::<Vec<_>>().join("\n"));
        assert!((back.weather_cycle_random_minutes - 12.5).abs() < 0.01);
        assert!((back.train_crossing_minutes - 1.5).abs() < 0.01);
        let fresh = AppConfig::fresh();
        let again = config::parse_config_str(&config::to_pretty_json(&fresh)).unwrap();
        assert!(persisted_eq(&fresh, &again));
    }

fn assert_short_floats(pretty: &str) {
    for line in pretty.lines() {
        let Some((_, rest)) = line.split_once(':') else { continue };
        let token = rest.trim().trim_end_matches(',');
        if let Some((_, frac)) = token.split_once('.') {
            let digits = frac.chars().take_while(|c| c.is_ascii_digit()).count();
            assert!(digits < 6, "long float {line}");
        }
    }
}

    #[test]
    fn a_dragged_slider_is_manual_until_remix() {
        i18n::set("vi");
        let mut cfg = AppConfig::fresh();
        assert!(cfg.sound_auto_mix);
        apply_slider(&mut cfg, "rain", 40);
        assert!(cfg.sound_manual.iter().any(|id| id == "rain"), "{:?}", cfg.sound_manual);
        assert_eq!(cfg.sound_volumes.get("rain"), Some(&40));
        assert!(!row_label(specs().iter().find(|s| s.id == "rain").unwrap(), &cfg).contains("tự phối"));
        remix(&mut cfg);
        assert!(cfg.sound_manual.iter().any(|id| id == "rain"), "remix keeps a slider the user moved: {:?}", cfg.sound_manual);
        assert!(cfg.sound_auto_mix);
        assert!(!row_label(specs().iter().find(|s| s.id == "rain").unwrap(), &cfg).contains("tự phối"));
        assert_eq!(active_hotkey("F8", "Ctrl+Alt+F8", false), "F8");
        assert_eq!(active_hotkey("F8", "Ctrl+Alt+F8", true), "Ctrl+Alt+F8");
        assert_eq!(button_caption("Ngày & đêm"), "Ngày && đêm");
        assert_eq!(button_caption("Day & night"), "Day && night");
        assert_eq!(button_caption("Kiểm tra & cập nhật"), "Kiểm tra && cập nhật");
        assert_eq!(button_caption("Check & update"), "Check && update");
        assert_eq!(combo_index(&cfg, "language"), 0);
        let back = config::parse_config_str(&config::to_pretty_json(&cfg)).unwrap();
        assert!(back.sound_manual.iter().any(|id| id == "rain"));
    }

    #[test]
    fn tray_actions_use_the_same_keys_and_reject_unknown_values() {
        let mut cfg = AppConfig::fresh();
        assert!(apply_action(&mut cfg, "region:tokyo"));
        assert_eq!(cfg.region_mode, "tokyo");
        assert!(apply_action(&mut cfg, "weather:snow"));
        assert_eq!(cfg.season, "winter");
        assert!(apply_action(&mut cfg, "toggle:padding"));
        assert!(!cfg.show_icon_padding);
        assert!(apply_action(&mut cfg, "contrast:off"));
        assert_eq!(cfg.tray_contrast, "off");
        assert!(!apply_action(&mut cfg, "weather:hail"));
        assert!(!apply_action(&mut cfg, "region:rome"));
        let back = config::parse_config_str(&config::to_pretty_json(&cfg)).unwrap();
        assert_eq!(back.region_mode, "tokyo");
        assert_eq!(back.tray_contrast, "off");
    }

    #[test]
    fn save_keeps_a_backup_of_the_previous_file() {
        let dir = std::env::temp_dir().join(format!("halcyon-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let mut first = AppConfig::fresh();
        first.hotkey = "F9".into();
        config::save_path(&path, &first).unwrap();
        assert!(!dir.join("config.json.bak").exists());
        let mut second = first.clone();
        second.region_mode = "paris".into();
        config::save_path(&path, &second).unwrap();
        let bak = std::fs::read_to_string(dir.join("config.json.bak")).unwrap();
        let live = std::fs::read_to_string(&path).unwrap();
        assert!(bak.contains("F9"));
        assert!(live.contains("paris"));
        let junk = dir.join("config.json");
        std::fs::write(&junk, "{ not json").unwrap();
        let (loaded, err) = config::load_path(&junk);
        assert!(err.is_some());
        assert_eq!(loaded.language, "vi");
        assert!(std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("config.json.corrupt-")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_portal_opens_tall_enough_for_the_footer_and_not_past_the_work_area() {
        assert_eq!(portal_client_height(1100, 1020), 960);
        assert_eq!(portal_client_height(800, 1020), 800);
        assert_eq!(portal_client_height(400, 1020), 560);
        assert_eq!(portal_client_height(900, 400), 340);
    }

    #[test]
    fn every_expanded_slider_can_scroll_fully_above_the_footer() {
        let view = 800;
        let mut y = 900;
        let mut rows = Vec::new();
        for _ in 0..12 {
            rows.push(y);
            y += 32;
        }
        let content = y + 16;
        let scroll = max_scroll_px(content, view);
        assert!(scroll > 400, "opening the sound section has to grow the range, got {scroll}");
        assert_eq!(wheel_scroll_px(120, 3), -96);
        assert_eq!(wheel_scroll_px(-120, 3), 96);
        assert_eq!(wheel_scroll_px(40, 3), -32, "a high-resolution notch is a fraction of a line");
        let row = [0u8, 0, 0, 255].repeat(8);
        assert!(caption_buffers_match(&row, &row));
        let mut shifted = row.clone();
        shifted[4] = 255;
        shifted[5] = 255;
        shifted[6] = 255;
        assert!(!caption_buffers_match(&row, &shifted), "an extra glyph must not match");
        for top in rows {
            assert!(
                row_fits_in_view(top, 26, content, view),
                "slider at content y {top} never sits fully in the view"
            );
            let at_bottom = top - scroll;
            assert!(at_bottom + 26 <= view, "at the bottom of the scroll the row covers the footer ({at_bottom})");
        }
    }

    #[test]
    fn sections_follow_the_card_order_and_labels_fit() {
        let ids: Vec<_> = specs().iter().map(|s| s.id).collect();
        let rain = ids.iter().position(|id| *id == "rain").unwrap();
        let hotkey = ids.iter().position(|id| *id == "hotkey").unwrap();
        let save = ids.iter().position(|id| *id == "save").unwrap();
        assert!(rain < hotkey);
        assert!(hotkey < save);
        assert_eq!(specs().len(), 38);
        for lang in ["vi", "en", "ja", "zh-Hans"] {
            i18n::with_lang(lang, || {
                let cfg = AppConfig::fresh();
                let labels: Vec<String> = specs()
                    .iter()
                    .filter(|s| matches!(s.kind, Kind::Combo | Kind::Slider | Kind::Number))
                    .map(|s| row_label(s, &cfg))
                    .collect();
                let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
                let col = crate::portal_view::label_column(&refs, 15, 640);
                for text in &labels {
                    assert!(crate::portal_view::text_width_px(text, 15) <= col, "{lang} '{text}' wider than {col}");
                }
                for key in SECTION_KEYS {
                    let title = i18n::text(key);
                    assert!(!title.is_empty());
                    assert!(crate::portal_view::text_width_px(&title, 15) + 40 <= 640, "{lang} {key} '{title}'");
                }
                for key in ["Saved", "Unsaved", "HotkeyTaken"] {
                    let title = i18n::text(key);
                    assert!(crate::portal_view::text_width_px(&title, 15) + 40 <= 640, "{lang} {key} '{title}'");
                }
            });
        }
    }
}
