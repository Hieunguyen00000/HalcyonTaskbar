//! Settings portal behaviour shared by tests and the Win32 window.
//!
//! Wheel over a closed dropdown scrolls the panel and leaves the selection alone.
//! An open dropdown scrolls its list. Collapsing a section clamps the scroll offset
//! and does not jump back to the top. Language is applied by the caller immediately.
//! Closing with unsaved edits is save / discard / cancel.

use crate::color::Rgba;
use crate::i18n;
use crate::portal::{CloseChoice, Portal};

#[derive(Clone, Debug)]
pub struct ComboBox {
    pub id: &'static str,
    pub options: Vec<String>,
    pub selected: usize,
    pub open: bool,
    pub list_top: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelTarget {
    Panel,
    Combo(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelResult {
    PanelScrolled,
    ListScrolled,
    Edge,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollPalette {
    pub track: Rgba,
    pub idle: Rgba,
    pub hover: Rgba,
    pub drag: Rgba,
}

pub fn px(logical: i32, dpi: i32) -> i32 {
    let dpi = dpi.max(96);
    ((logical as f32) * (dpi as f32 / 96.0)).round() as i32
}

pub fn scrollbar_width(dpi: i32) -> i32 {
    px(12, dpi).max(8)
}

/// Average advance of one glyph. CJK and Vietnamese letters with diacritics take a full em.
pub fn text_width_px(text: &str, font_px: i32) -> i32 {
    let mut w = 0i32;
    for ch in text.chars() {
        let em = if (ch as u32) > 0x2E00 || ch > '\u{00FF}' { 1.05 } else { 0.56 };
        w += ((font_px as f32) * em).ceil() as i32;
    }
    w.max(font_px / 2)
}

pub fn text_fits(text: &str, box_width: i32, font_px: i32) -> bool {
    text_width_px(text, font_px) + 2 <= box_width
}

pub fn row_width_for(text: &str, dpi: i32) -> i32 {
    let font = px(13, dpi).max(12);
    text_width_px(text, font) + px(28, dpi)
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    a.mix(b, t)
}

pub fn dark_scrollbar() -> ScrollPalette {
    let back = Rgba::rgb(32, 33, 38);
    let border = Rgba::rgb(70, 74, 84);
    let sub = Rgba::rgb(168, 174, 186);
    let hover = Rgba::rgb(62, 66, 76);
    ScrollPalette {
        track: back,
        idle: mix(border, sub, 0.28),
        hover: mix(hover, sub, 0.45),
        drag: mix(sub, Rgba::rgb(236, 238, 242), 0.35),
    }
}

pub fn is_system_light(c: Rgba) -> bool {
    (c.r >= 230 && c.g >= 230 && c.b >= 230)
        || (c.r >= 200 && c.g >= 200 && c.b >= 200 && (c.r as i32 - c.g as i32).abs() < 12 && (c.g as i32 - c.b as i32).abs() < 12 && (c.r as u16 + c.g as u16 + c.b as u16) / 3 >= 200)
}

#[derive(Clone, Debug)]
pub struct PortalRow {
    pub kind: RowKind,
    pub y: i32,
    pub h: i32,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Title,
    Combo(usize),
    Check(usize),
    ExpanderSettings,
    ExpanderSound,
    ButtonSave,
    ButtonClose,
    ButtonExit,
}

#[derive(Clone)]
pub struct PortalView {
    pub portal: Portal,
    pub scroll_y: i32,
    pub viewport_h: i32,
    pub content_h: i32,
    pub settings_expanded: bool,
    pub sound_expanded: bool,
    pub dpi: i32,
    pub combos: Vec<ComboBox>,
    pub checks: Vec<(&'static str, bool)>,
}

impl PortalView {
    pub fn open(portal: Portal, viewport_h: i32, dpi: i32) -> Self {
        let lang = portal.draft.language.clone();
        let mut view = Self {
            portal,
            scroll_y: 0,
            viewport_h,
            content_h: 0,
            settings_expanded: true,
            sound_expanded: false,
            dpi,
            combos: Vec::new(),
            checks: vec![
                ("weather", true),
                ("vehicles", true),
                ("ambient", true),
                ("padding", true),
                ("automix", true),
                ("autostart", false),
                ("autoupdate", true),
                ("minimized", false),
            ],
        };
        view.rebuild_combos(&lang);
        view.relayout();
        view
    }

    fn rebuild_combos(&mut self, lang: &str) {
        i18n::set(lang);
        let keep = |id: &'static str, options: Vec<String>| {
            let selected = self.combos.iter().find(|c| c.id == id).map(|c| c.selected).unwrap_or(0);
            let open = self.combos.iter().find(|c| c.id == id).map(|c| c.open).unwrap_or(false);
            let list_top = self.combos.iter().find(|c| c.id == id).map(|c| c.list_top).unwrap_or(0);
            ComboBox {
                id,
                selected: selected.min(options.len().saturating_sub(1)),
                options,
                open,
                list_top,
            }
        };
        let labels = |prefix: &str, ids: &[&str]| ids.iter().map(|id| i18n::key_in(lang, &format!("{prefix}.{id}"))).collect();
        self.combos = vec![
            keep("region", labels("Region", &["auto", "hcmc", "hanoi", "tokyo", "paris", "sydney", "newyork", "default"])),
            keep("weather", labels("Weather", &["live", "random", "sunny", "cloudy", "rain", "storm", "snow", "night"])),
            keep("season", labels("Season", &["real", "cycle", "spring", "summer", "autumn", "winter"])),
            keep("time", labels("Time", &["cycle", "real", "day", "night"])),
            keep("language", vec!["Tiếng Việt".into(), "English".into(), "日本語".into(), "中文（简体）".into()]),
            keep("hotkey", vec!["F8".into(), "Ctrl+Alt+F8".into(), "Ctrl+F9".into()]),
        ];
    }

    pub fn relayout(&mut self) {
        let row = px(28, self.dpi);
        let mut rows = 8; // title, info, four primary combos, buttons
        if self.settings_expanded {
            rows += 8;
        }
        if self.sound_expanded {
            rows += 6;
        }
        rows += 2; // expander headers
        self.content_h = rows * row + px(24, self.dpi);
        let max = self.scroll_max();
        self.scroll_y = self.scroll_y.clamp(0, max);
    }

    pub fn scroll_max(&self) -> i32 {
        (self.content_h - self.viewport_h).max(0)
    }

    pub fn scrolling(&self) -> bool {
        self.scroll_max() > 0
    }

    pub fn set_viewport(&mut self, h: i32) {
        self.viewport_h = h.max(1);
        self.relayout();
    }

    pub fn set_dpi(&mut self, dpi: i32) {
        self.dpi = dpi.max(96);
        self.relayout();
    }

    pub fn set_settings_expanded(&mut self, on: bool) {
        let before = self.scroll_y;
        self.settings_expanded = on;
        self.relayout();
        self.scroll_y = before.clamp(0, self.scroll_max());
    }

    pub fn set_sound_expanded(&mut self, on: bool) {
        let before = self.scroll_y;
        self.sound_expanded = on;
        self.relayout();
        self.scroll_y = before.clamp(0, self.scroll_max());
    }

    pub fn wheel(&mut self, target: WheelTarget, delta: i32) -> WheelResult {
        if let WheelTarget::Combo(i) = target {
            if self.combos.get(i).map(|c| c.open).unwrap_or(false) {
                let combo = &mut self.combos[i];
                let max_top = (combo.options.len() as i32 - 6).max(0);
                let next = (combo.list_top + if delta < 0 { 1 } else { -1 }).clamp(0, max_top);
                if next == combo.list_top {
                    return WheelResult::Edge;
                }
                combo.list_top = next;
                return WheelResult::ListScrolled;
            }
        }
        if !self.scrolling() {
            return WheelResult::Edge;
        }
        let step = px(40, self.dpi);
        let dir = if delta < 0 { 1 } else { -1 };
        let next = (self.scroll_y + dir * step).clamp(0, self.scroll_max());
        if next == self.scroll_y {
            return WheelResult::Edge;
        }
        self.scroll_y = next;
        WheelResult::PanelScrolled
    }

    pub fn selection(&self, id: &str) -> Option<usize> {
        self.combos.iter().find(|c| c.id == id).map(|c| c.selected)
    }

    pub fn click_combo(&mut self, index: usize) {
        if let Some(c) = self.combos.get_mut(index) {
            c.open = !c.open;
        }
        let open_id = self.combos.get(index).filter(|c| c.open).map(|c| c.id);
        for (i, c) in self.combos.iter_mut().enumerate() {
            if Some(c.id) != open_id && i != index {
                c.open = false;
            }
        }
    }

    pub fn choose(&mut self, index: usize, option: usize) {
        if let Some(c) = self.combos.get_mut(index) {
            if option < c.options.len() {
                c.selected = option;
                c.open = false;
            }
        }
        if self.combos.get(index).map(|c| c.id) == Some("language") {
            let code = match option {
                1 => "en",
                2 => "ja",
                3 => "zh-Hans",
                _ => "vi",
            };
            self.portal.set_language(code);
            let lang = self.portal.draft.language.clone();
            self.rebuild_combos(&lang);
        }
        if self.combos.get(index).map(|c| c.id) == Some("weather") {
            let id = ["live", "random", "sunny", "cloudy", "rain", "storm", "snow", "night"].get(option).copied().unwrap_or("live");
            self.portal.set_weather(id);
        }
        if self.combos.get(index).map(|c| c.id) == Some("season") {
            let id = ["real", "cycle", "spring", "summer", "autumn", "winter"].get(option).copied().unwrap_or("summer");
            self.portal.set_season(id);
        }
    }

    pub fn rows(&self) -> Vec<PortalRow> {
        let h = px(28, self.dpi);
        let mut y = px(8, self.dpi);
        let mut out = Vec::new();
        let push = |out: &mut Vec<PortalRow>, kind: RowKind, text: String, y: &mut i32| {
            out.push(PortalRow { kind, y: *y, h, text });
            *y += h;
        };
        push(&mut out, RowKind::Title, i18n::text("SettingsTitle"), &mut y);
        for (i, c) in self.combos.iter().enumerate() {
            if matches!(c.id, "language" | "hotkey") && !self.settings_expanded {
                continue;
            }
            if matches!(c.id, "region" | "weather" | "season" | "time") || self.settings_expanded || !matches!(c.id, "language" | "hotkey") {
                let label = c.options.get(c.selected).cloned().unwrap_or_default();
                push(&mut out, RowKind::Combo(i), format!("{}: {label}", c.id), &mut y);
            }
        }
        push(&mut out, RowKind::ExpanderSettings, i18n::text("SettingsTitle"), &mut y);
        if self.settings_expanded {
            for (i, (id, on)) in self.checks.iter().enumerate() {
                push(&mut out, RowKind::Check(i), format!("{id}: {}", if *on { "on" } else { "off" }), &mut y);
            }
        }
        push(&mut out, RowKind::ExpanderSound, i18n::text("SoundTitle"), &mut y);
        push(&mut out, RowKind::ButtonSave, i18n::text("ButtonSave"), &mut y);
        push(&mut out, RowKind::ButtonClose, i18n::text("ButtonClose"), &mut y);
        push(&mut out, RowKind::ButtonExit, i18n::text("ButtonExit"), &mut y);
        let _ = y;
        out
    }

    pub fn request_close(&mut self, choice: Option<CloseChoice>) -> bool {
        if !self.portal.dirty() {
            return true;
        }
        match choice {
            Some(c) => self.portal.close(c),
            None => false,
        }
    }
}
