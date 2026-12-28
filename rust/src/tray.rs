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

/// One row of the tray popup. Exclusive choices are radios. Scene toggles are checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuNode {
    Sep,
    Command { action: String, text: String },
    Check { action: String, text: String, on: bool },
    Radio { action: String, text: String, on: bool },
    Sub { id: String, text: String, children: Vec<MenuNode> },
}

/// The right-click menu. Submenus match `TrayApp.BuildMenu`: scene, time, season,
/// region, and weather preview apply and persist; refresh is its own command.
fn menu_status(cfg: &crate::config::AppConfig) -> String {
    let pick = |group: &str, id: &str| {
        let ids = crate::portal_catalog::combo_ids(group);
        let labels = crate::portal_catalog::combo_labels(group);
        ids.iter().position(|item| *item == id).and_then(|i| labels.get(i).cloned()).unwrap_or_else(|| id.to_string())
    };
    format!(
        "{} · {} · {}",
        pick("region", &cfg.region_mode),
        pick("weather", &cfg.weather_preview),
        pick("season", &cfg.season)
    )
}

pub fn popup_menu(cfg: &crate::config::AppConfig, store_updates: bool) -> Vec<MenuNode> {
    let mut menu = vec![
        command(OPEN, "TrayOpen"),
        MenuNode::Command { action: "status".into(), text: menu_status(cfg) },
        MenuNode::Sep,
        MenuNode::Sub { id: SCENE.into(), text: i18n::text("TrayScene"), children: scene_nodes(cfg) },
        MenuNode::Sub { id: TIME.into(), text: i18n::text("TrayTime"), children: time_nodes(cfg) },
        MenuNode::Sub { id: SEASON.into(), text: i18n::text("TraySeason"), children: season_nodes(cfg) },
        MenuNode::Sub { id: REGION.into(), text: i18n::text("TrayRegion"), children: region_nodes(cfg) },
        MenuNode::Sub { id: PREVIEW.into(), text: i18n::text("TrayPreview"), children: preview_nodes(cfg) },
        command(REFRESH, "TrayRefresh"),
        MenuNode::Sep,
        command(RELOAD, "TrayReload"),
    ];
    if !store_updates {
        menu.push(MenuNode::Command { action: UPDATE.into(), text: i18n::text("ButtonUpdate") });
    }
    menu.push(MenuNode::Sep);
    menu.push(MenuNode::Command { action: EXIT.into(), text: i18n::text("ButtonExit") });
    menu
}

fn command(action: &str, key: &str) -> MenuNode {
    MenuNode::Command { action: action.into(), text: i18n::text(key) }
}

fn radio_group(prefix: &str, ids: &[&str], current: &str) -> Vec<MenuNode> {
    ids.iter()
        .map(|id| MenuNode::Radio {
            action: format!("{prefix}:{id}"),
            text: match prefix {
                "weather" => i18n::text(&format!("Weather.{id}")),
                "contrast" => i18n::text(&format!("TrayContrast.{id}")),
                _ => (*id).to_string(),
            },
            on: *id == current,
        })
        .collect()
}

fn cycle_label(minutes: f32) -> String {
    if minutes <= 0.0 {
        String::new()
    } else if (minutes - minutes.round()).abs() < 0.05 {
        format!("{}", minutes.round() as i32)
    } else {
        format!("{minutes:.1}")
    }
}

fn scene_nodes(cfg: &crate::config::AppConfig) -> Vec<MenuNode> {
    let train = i18n::format_key("TrayTrain", &[&cycle_label(cfg.train_crossing_minutes)]);
    let plane = i18n::format_key("TrayPlane", &[&cycle_label(cfg.airplane_cycle_minutes)]);
    vec![
        MenuNode::Check { action: "toggle:train".into(), text: train, on: cfg.show_train },
        MenuNode::Check { action: "toggle:plane".into(), text: plane, on: cfg.show_airplane },
        MenuNode::Check { action: "toggle:traffic".into(), text: i18n::text("TrayTraffic"), on: cfg.show_cyclist },
        MenuNode::Check { action: "toggle:ambient".into(), text: i18n::text("TrayAmbient"), on: cfg.show_ambient_details },
        MenuNode::Check { action: "toggle:effects".into(), text: i18n::text("TrayWeatherEffects"), on: cfg.show_weather_effects },
        MenuNode::Check { action: "toggle:padding".into(), text: i18n::text("TrayIconPadding"), on: cfg.show_icon_padding },
        MenuNode::Sub {
            id: "contrast".into(),
            text: i18n::text("TrayContrastMenu"),
            children: radio_group("contrast", &CONTRAST_IDS, &cfg.tray_contrast),
        },
    ]
}

fn time_nodes(cfg: &crate::config::AppConfig) -> Vec<MenuNode> {
    let mut nodes = Vec::new();
    for id in TIME_IDS {
        let text = if id == "cycle" {
            i18n::format_key("TrayTimeCycle", &[&cycle_label(cfg.day_cycle_minutes)])
        } else {
            i18n::text(&format!("Time.{id}"))
        };
        nodes.push(MenuNode::Radio { action: format!("time:{id}"), text, on: cfg.time_mode == id });
    }
    nodes
}

fn season_nodes(cfg: &crate::config::AppConfig) -> Vec<MenuNode> {
    let mut nodes = Vec::new();
    for id in SEASON_IDS {
        if id == "cycle" {
            nodes.push(MenuNode::Sep);
        }
        nodes.push(MenuNode::Radio { action: format!("season:{id}"), text: i18n::text(&format!("Season.{id}")), on: cfg.season == id });
    }
    nodes
}

fn region_nodes(cfg: &crate::config::AppConfig) -> Vec<MenuNode> {
    let mut nodes = Vec::new();
    for id in crate::portal_catalog::REGION_IDS {
        if id == "auto" {
            nodes.push(MenuNode::Radio { action: format!("region:{id}"), text: i18n::text(&format!("Region.{id}")), on: cfg.region_mode == id });
            nodes.push(MenuNode::Sep);
            continue;
        }
        if id == "default" {
            nodes.push(MenuNode::Sep);
        }
        nodes.push(MenuNode::Radio { action: format!("region:{id}"), text: i18n::text(&format!("Region.{id}")), on: cfg.region_mode == id });
    }
    nodes.push(MenuNode::Sep);
    nodes.push(MenuNode::Check {
        action: "toggle:follows".into(),
        text: i18n::text("TrayWeatherFollowsRegion"),
        on: cfg.weather_follows_region,
    });
    nodes
}

fn preview_nodes(cfg: &crate::config::AppConfig) -> Vec<MenuNode> {
    radio_group("weather", &WEATHER_IDS, &cfg.weather_preview)
}

pub fn submenu<'a>(menu: &'a [MenuNode], id: &str) -> Option<&'a MenuNode> {
    menu.iter().find(|n| matches!(n, MenuNode::Sub { id: sid, .. } if sid == id))
}

pub fn checked_actions(nodes: &[MenuNode]) -> Vec<String> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            MenuNode::Check { action, on: true, .. } | MenuNode::Radio { action, on: true, .. } => out.push(action.clone()),
            MenuNode::Sub { children, .. } => out.extend(checked_actions(children)),
            _ => {}
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::{checked_actions, popup_menu, submenu, MenuNode};
    use crate::config::AppConfig;
    use crate::portal_catalog;

    fn sub<'a>(menu: &'a [MenuNode], id: &str) -> &'a MenuNode {
        submenu(menu, id).unwrap_or_else(|| panic!("missing submenu {id}"))
    }

    #[test]
    fn tray_submenus_check_the_live_choice_and_apply_persists() {
        let cfg = AppConfig::fresh();
        let menu = popup_menu(&cfg, false);
        for id in ["scene", "time", "season", "region", "preview"] {
            assert!(submenu(&menu, id).is_some(), "{id}");
        }
        assert!(menu.iter().any(|n| matches!(n, MenuNode::Command { action, .. } if action == "refresh")));
        let time = sub(&menu, "time");
        let MenuNode::Sub { children, .. } = time else { panic!("time") };
        let on: Vec<_> = children.iter().filter_map(|n| match n {
            MenuNode::Radio { action, on: true, .. } => Some(action.as_str()),
            _ => None,
        }).collect();
        assert_eq!(on, ["time:cycle"]);
        let scene = sub(&menu, "scene");
        let MenuNode::Sub { children, .. } = scene else { panic!("scene") };
        assert!(submenu(children, "contrast").is_some());
        assert!(checked_actions(children).iter().any(|a| a == "toggle:train"));

        let mut cfg = cfg;
        assert!(portal_catalog::apply_action(&mut cfg, "season:winter"));
        assert!(portal_catalog::apply_action(&mut cfg, "time:night"));
        assert!(portal_catalog::apply_action(&mut cfg, "weather:rain"));
        assert!(portal_catalog::apply_action(&mut cfg, "region:tokyo"));
        assert!(portal_catalog::apply_action(&mut cfg, "contrast:plate"));
        assert!(portal_catalog::apply_action(&mut cfg, "toggle:train"));
        let menu = popup_menu(&cfg, false);
        let checked = checked_actions(&menu);
        assert!(checked.iter().any(|a| a == "season:winter"));
        assert!(checked.iter().any(|a| a == "time:night"));
        assert!(checked.iter().any(|a| a == "weather:rain"));
        assert!(checked.iter().any(|a| a == "region:tokyo"));
        assert!(checked.iter().any(|a| a == "contrast:plate"));
        assert!(!checked.iter().any(|a| a == "toggle:train"));
        let again = crate::config::parse_config_str(&crate::config::to_pretty_json(&cfg)).unwrap();
        assert_eq!(again.season, "winter");
        assert_eq!(again.time_mode, "night");
        assert_eq!(again.region_mode, "tokyo");
        assert!(!again.show_train);
    }
}
