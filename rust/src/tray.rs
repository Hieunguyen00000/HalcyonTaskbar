//! Tray menu structure and the v5.5 tray-contrast decision.

use crate::color::Rgba;
use crate::i18n;
use crate::layout::Rect;

pub const OPEN: &str = "open";
pub const SCENE: &str = "scene";
pub const TIME: &str = "time";
pub const SEASON: &str = "season";
pub const REGION: &str = "region";
pub const PREVIEW: &str = "preview";
pub const REFRESH: &str = "refresh";
pub const RELOAD: &str = "reload";
pub const UPDATE: &str = "update";
pub const EXIT: &str = "exit";
pub const SEP: &str = "-";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuEntry {
    pub id: String,
    pub text: String,
}

pub fn top_level(store_updates: bool) -> Vec<MenuEntry> {
    let mut list = vec![
        entry(OPEN, "TrayOpen"),
        entry(SEP, ""),
        entry(SCENE, "TrayScene"),
        entry(TIME, "TrayTime"),
        entry(SEASON, "TraySeason"),
        entry(REGION, "TrayRegion"),
        entry(PREVIEW, "TrayPreview"),
        entry(REFRESH, "TrayRefresh"),
        entry(SEP, ""),
        entry(RELOAD, "TrayReload"),
    ];
    if !store_updates {
        list.push(MenuEntry { id: UPDATE.into(), text: i18n::text("ButtonUpdate") });
    }
    list.push(entry(SEP, ""));
    list.push(entry(EXIT, "ButtonExit"));
    list
}

fn entry(id: &str, key: &str) -> MenuEntry {
    MenuEntry { id: id.into(), text: if key.is_empty() { String::new() } else { i18n::text(key) } }
}

pub const SEASON_IDS: [&str; 6] = ["real", "cycle", "spring", "summer", "autumn", "winter"];
pub const WEATHER_IDS: [&str; 8] = ["live", "random", "sunny", "cloudy", "rain", "storm", "snow", "night"];
pub const TIME_IDS: [&str; 4] = ["cycle", "real", "day", "night"];
pub const CONTRAST_IDS: [&str; 3] = ["auto", "plate", "off"];

pub fn seasons() -> Vec<(String, String)> {
    SEASON_IDS.iter().map(|id| (id.to_string(), i18n::text(&format!("Season.{id}")))).collect()
}
pub fn weathers() -> Vec<(String, String)> {
    WEATHER_IDS.iter().map(|id| (id.to_string(), i18n::text(&format!("Weather.{id}")))).collect()
}
pub fn times() -> Vec<(String, String)> {
    TIME_IDS.iter().map(|id| (id.to_string(), i18n::text(&format!("Time.{id}")))).collect()
}
pub fn contrasts() -> Vec<(String, String)> {
    CONTRAST_IDS.iter().map(|id| ((*id).to_string(), i18n::text(&format!("TrayContrast.{id}")))).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAid {
    None,
    LightPlate,
    DarkPlate,
}

pub const MIN_CONTRAST: f64 = 4.5;

pub fn wants_white_tray(mode: &str, system_light: bool) -> bool {
    crate::config::normalize_tray(mode) == "auto" && system_light
}

pub fn decide(mode: &str, system_light: bool, behind_taskbar: bool) -> TrayAid {
    if !behind_taskbar || crate::config::normalize_tray(mode) != "plate" {
        return TrayAid::None;
    }
    if system_light { TrayAid::LightPlate } else { TrayAid::DarkPlate }
}

pub fn needs_explorer_restart_for_white_tray(wants_white: bool, tap_loaded: bool, white_text_loaded: bool) -> bool {
    wants_white && tap_loaded && !white_text_loaded
}

pub fn glyph_color(aid: TrayAid) -> Rgba {
    if aid == TrayAid::LightPlate { Rgba::rgb(0, 0, 0) } else { Rgba::rgb(255, 255, 255) }
}

pub fn plate_color(aid: TrayAid) -> Rgba {
    match aid {
        TrayAid::LightPlate => Rgba::new(243, 245, 248, 214),
        TrayAid::DarkPlate => Rgba::new(18, 20, 26, 200),
        TrayAid::None => Rgba::new(0, 0, 0, 0),
    }
}

/// The change-detection half of `TrayThemeSignal.Publish`: the wish is published
/// only when it changes. Opening the named Windows events is a host concern.
#[derive(Clone, Debug, Default)]
pub struct TrayThemeWish {
    last: Option<bool>,
}

impl TrayThemeWish {
    pub fn new() -> Self {
        Self { last: None }
    }

    /// True when `want_white` differs from the last published wish.
    pub fn publish(&mut self, want_white: bool) -> bool {
        if self.last == Some(want_white) {
            return false;
        }
        self.last = Some(want_white);
        true
    }

    pub fn wants_white(&self) -> Option<bool> {
        self.last
    }
}

pub fn plate_rect(tray: Rect, bar: Rect, scale: f32) -> Rect {
    if tray.is_empty() || bar.is_empty() {
        return Rect::empty();
    }
    let tray = tray.intersect(bar);
    if tray.is_empty() {
        return Rect::empty();
    }
    let vertical = crate::layout::is_vertical(bar);
    let margin = (4.0 * scale).round().max(2.0) as i32;
    let inset = (4.0 * scale).round().max(1.0) as i32;
    let r = Rect::new(tray.x - bar.x, tray.y - bar.y, tray.w, tray.h);
    let r = if vertical {
        Rect::new(r.x + inset, r.y - margin, r.w - 2 * inset, r.h + 2 * margin)
    } else {
        Rect::new(r.x - margin, r.y + inset, r.w + 2 * margin, r.h - 2 * inset)
    };
    r.intersect(Rect::new(0, 0, bar.w, bar.h))
}
