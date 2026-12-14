//! Settings portal behaviour shared by tests and the Win32 window.
//!
//! Wheel over a closed dropdown scrolls the panel and leaves the selection alone.
//! An open dropdown scrolls its list. Collapsing a section clamps the scroll offset
//! and does not jump back to the top. Language is applied by the caller immediately.
//! Closing with unsaved edits is save / discard / cancel.

use crate::color::Rgba;
use crate::config::AppConfig;
use crate::i18n;
use crate::portal::{CloseChoice, Portal};
use crate::regions::RegionProfile;
use crate::weather::WeatherSnapshot;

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

/// Label column that fits every row, leaving at least 160 px for the control.
pub fn label_column(labels: &[&str], font_px: i32, client_w: i32) -> i32 {
    let font_px = font_px.max(1);
    let need = labels.iter().map(|t| text_width_px(t, font_px)).max().unwrap_or(140);
    let room = (client_w - 48 - 160).max(120);
    need.clamp(140, room.max(140))
}

pub fn row_width_for(text: &str, dpi: i32) -> i32 {
    let font = px(13, dpi).max(12);
    text_width_px(text, font) + px(28, dpi)
}

/// Panel colours from `PortalForm.Palette`. The scrollbar is mixed from these, not from system chrome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelPalette {
    pub dark: bool,
    pub back: Rgba,
    pub card: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub sub: Rgba,
    pub hover: Rgba,
}

pub fn dark_panel() -> PanelPalette {
    PanelPalette {
        dark: true,
        back: Rgba::rgb(32, 33, 38),
        card: Rgba::rgb(43, 45, 52),
        border: Rgba::rgb(70, 74, 84),
        text: Rgba::rgb(236, 238, 242),
        sub: Rgba::rgb(168, 174, 186),
        hover: Rgba::rgb(62, 66, 76),
    }
}

pub fn light_panel() -> PanelPalette {
    PanelPalette {
        dark: false,
        back: Rgba::rgb(242, 244, 247),
        card: Rgba::rgb(255, 255, 255),
        border: Rgba::rgb(214, 219, 226),
        text: Rgba::rgb(28, 32, 40),
        sub: Rgba::rgb(96, 104, 118),
        hover: Rgba::rgb(234, 238, 243),
    }
}

/// Track is the panel background. Thumb idle / hover / drag are `Mix(border, sub, 0.28 / 0.58 / 0.85)`.
pub fn scrollbar_colors(panel: PanelPalette) -> ScrollPalette {
    ScrollPalette {
        track: panel.back,
        idle: panel.border.mix(panel.sub, 0.28),
        hover: panel.border.mix(panel.sub, 0.58),
        drag: panel.border.mix(panel.sub, 0.85),
    }
}

pub fn dark_scrollbar() -> ScrollPalette {
    scrollbar_colors(dark_panel())
}

pub fn is_system_light(c: Rgba) -> bool {
    let r = c.r as i32;
    let g = c.g as i32;
    let b = c.b as i32;
    (c.r >= 230 && c.g >= 230 && c.b >= 230)
        || (c.r >= 200
            && c.g >= 200
            && c.b >= 200
            && (r - g).abs() < 12
            && (g - b).abs() < 12
            && r - g.min(b) < 12
            && (r + g + b) / 3 >= 200)
}

/// Theme applied to an open combo's drop-down list. Light mode leaves the list alone.
pub fn combo_list_theme(dark: bool) -> Option<&'static str> {
    if dark {
        Some("DarkMode_Explorer")
    } else {
        None
    }
}

/// Footer column widths. Each button keeps its text width when the row can afford it;
/// leftover space is shared so the three cells fill `total` exactly. Margins live inside the cells.
pub fn footer_columns(total: i32, gap: i32, needed: &[i32]) -> Vec<i32> {
    let n = needed.len();
    if n == 0 {
        return Vec::new();
    }
    let n_i = n as i32;
    let avail = total - gap * (n_i - 1);
    let sum: i32 = needed.iter().copied().sum();
    let mut w = vec![0i32; n];
    if sum <= avail {
        let equal = avail / n_i;
        if needed.iter().all(|x| *x <= equal) {
            w.fill(equal);
        } else {
            let extra = (avail - sum) / n_i;
            for (cell, need) in w.iter_mut().zip(needed.iter().copied()) {
                *cell = need + extra;
            }
        }
    } else {
        for (cell, need) in w.iter_mut().zip(needed.iter().copied()) {
            *cell = ((need as f64) * (avail as f64) / (sum as f64)).floor() as i32;
        }
    }
    let used: i32 = w.iter().sum();
    w[n - 1] += avail - used;
    for (i, cell) in w.iter_mut().enumerate() {
        let margin = if i == 0 || i + 1 == n { gap / 2 } else { gap };
        *cell += margin;
    }
    w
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

#[derive(Clone, Debug)]
pub struct NumberBox {
    pub id: &'static str,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub increment: f32,
    pub enabled: bool,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThumbRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl ThumbRect {
    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboArrow {
    Up,
    Down,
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
    pub padding_top: i32,
    pub combos: Vec<ComboBox>,
    pub checks: Vec<(&'static str, bool)>,
    pub numbers: Vec<NumberBox>,
    pub save_count: u32,
    pub discard_count: u32,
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
            padding_top: px(12, dpi),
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
            numbers: vec![
                NumberBox { id: "weatherMinutes", value: 5.0, min: 0.5, max: 180.0, increment: 1.0, enabled: true, visible: true },
                NumberBox { id: "seasonMinutes", value: 30.0, min: 0.5, max: 10080.0, increment: 1.0, enabled: true, visible: true },
                NumberBox { id: "planeMinutes", value: 3.0, min: 0.5, max: 240.0, increment: 0.5, enabled: true, visible: true },
            ],
            save_count: 0,
            discard_count: 0,
        };
        view.rebuild_combos(&lang);
        view.relayout();
        view
    }

    fn rebuild_combos(&mut self, lang: &str) {
        i18n::set(lang);
        let draft_index = |id: &str| match id {
            "region" => crate::host_logic::combo_index(&["auto", "hcmc", "hanoi", "tokyo", "paris", "sydney", "newyork", "default"], &self.portal.draft.region_mode),
            "weather" => crate::host_logic::combo_index(&["live", "random", "sunny", "cloudy", "rain", "storm", "snow", "night"], &self.portal.draft.weather_preview),
            "season" => crate::host_logic::combo_index(&["real", "cycle", "spring", "summer", "autumn", "winter"], &self.portal.draft.season),
            "time" => crate::host_logic::combo_index(&["cycle", "real", "day", "night"], &self.portal.draft.time_mode),
            "language" => match self.portal.draft.language.as_str() {
                "en" => 1,
                "ja" => 2,
                "zh-Hans" => 3,
                _ => 0,
            },
            "hotkey" => crate::host_logic::combo_index(&["F8", "Ctrl+Alt+F8", "Ctrl+F9"], &self.portal.draft.hotkey),
            _ => 0,
        };
        let keep = |id: &'static str, options: Vec<String>| {
            let selected = self.combos.iter().find(|c| c.id == id).map(|c| c.selected).unwrap_or_else(|| draft_index(id));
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
        self.padding_top = px(12, self.dpi);
        self.relayout();
    }

    /// The custom bar replaces system AutoScroll. It is shown only while the content is taller than the viewport.
    pub fn system_autoscroll(&self) -> bool {
        false
    }

    pub fn dark_scroll_bar_visible(&self) -> bool {
        self.scrolling()
    }

    pub fn scroll_bar_width(&self) -> i32 {
        scrollbar_width(self.dpi)
    }

    /// Stack Y after a scroll: padding top minus the offset. Collapsing clamps the offset; it does not jump to zero
    /// unless the new range is zero.
    pub fn content_y(&self) -> i32 {
        self.padding_top - self.scroll_y
    }

    pub fn scroll_content_to(&mut self, y: i32) {
        self.scroll_y = y.clamp(0, self.scroll_max());
    }

    pub fn thumb_rect(&self) -> ThumbRect {
        let bar_w = self.scroll_bar_width();
        let travel = self.viewport_h.max(0);
        let range = self.scroll_max();
        let viewport = self.viewport_h.max(1);
        let content = range + viewport;
        if content <= viewport || travel <= 0 {
            return ThumbRect { x: 0, y: 0, w: 0, h: 0 };
        }
        let min_thumb = (bar_w * 2).max(24);
        let mut thumb_h = min_thumb.max(((viewport as f64) / (content as f64) * (travel as f64)).round() as i32);
        thumb_h = thumb_h.min(travel);
        let room = (travel - thumb_h).max(0);
        let y = if range == 0 || room == 0 {
            0
        } else {
            ((self.scroll_y as f64) / (range as f64) * (room as f64)).round() as i32
        };
        let pad = 2.max((bar_w as f64 * 0.22).round() as i32);
        ThumbRect { x: pad, y, w: (bar_w - 2 * pad).max(3), h: thumb_h }
    }

    /// Click above the thumb pages up; click on or below it pages down. The thumb stays inside the bar.
    pub fn page_towards(&mut self, y: i32) {
        let page = (self.viewport_h.max(1) * 9 / 10).max(1);
        let thumb_y = self.thumb_rect().y;
        let next = if y < thumb_y { self.scroll_y - page } else { self.scroll_y + page };
        self.scroll_y = next.clamp(0, self.scroll_max());
    }

    pub fn season_minutes_shown(&self) -> bool {
        self.portal.draft.season == "cycle"
    }

    pub fn weather_interval_shown(&self) -> bool {
        self.portal.draft.weather_preview == "random"
    }

    pub fn set_weather_cycle_minutes(&mut self, minutes: f32) {
        self.portal.draft.weather_cycle_random_minutes = minutes;
        self.portal.draft.normalize();
    }

    pub fn saved_hint(&self) -> String {
        if self.portal.dirty() {
            i18n::text("Unsaved")
        } else {
            i18n::text("Saved")
        }
    }

    pub fn save_enabled(&self) -> bool {
        self.portal.dirty()
    }

    pub fn save(&mut self) {
        self.portal.save();
        self.save_count += 1;
    }

    /// Nothing unsaved: leave without asking. Otherwise one prompt decides save, discard, or cancel.
    pub fn confirm_leave(&mut self, prompt: &mut dyn FnMut() -> CloseChoice) -> bool {
        if !self.portal.dirty() {
            return true;
        }
        match prompt() {
            CloseChoice::Save => {
                self.save();
                true
            }
            CloseChoice::Discard => {
                self.portal.close(CloseChoice::Discard);
                self.discard_count += 1;
                true
            }
            CloseChoice::Cancel => false,
        }
    }

    pub fn set_check(&mut self, id: &str, on: bool) {
        if let Some(c) = self.checks.iter_mut().find(|c| c.0 == id) {
            c.1 = on;
        }
        if id == "padding" {
            self.portal.draft.show_icon_padding = on;
        }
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

    /// A horizontal wheel over a closed combo changes neither the selection nor the panel offset.
    pub fn horizontal_wheel(&mut self, _target: WheelTarget, _delta: i32) -> WheelResult {
        WheelResult::Edge
    }

    /// Arrow keys on a focused combo change the option. They are not stolen to scroll the panel.
    pub fn arrow_on_combo(&mut self, index: usize, key: ComboArrow) {
        let Some(combo) = self.combos.get_mut(index) else { return };
        match key {
            ComboArrow::Down => {
                if combo.selected + 1 < combo.options.len() {
                    combo.selected += 1;
                }
            }
            ComboArrow::Up => {
                if combo.selected > 0 {
                    combo.selected -= 1;
                }
            }
        }
    }

    /// A wheel over a number box changes its value and does not scroll the panel.
    pub fn wheel_number(&mut self, index: usize, delta: i32) -> bool {
        let Some(n) = self.numbers.get_mut(index) else { return false };
        if !n.enabled || !n.visible || n.increment == 0.0 || delta == 0 {
            return false;
        }
        let dir = if delta > 0 { 1.0 } else { -1.0 };
        let next = (n.value + dir * n.increment).clamp(n.min, n.max);
        if (next - n.value).abs() <= f32::EPSILON {
            return false;
        }
        n.value = next;
        true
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
            self.sync_selection_from_draft();
        }
        if self.combos.get(index).map(|c| c.id) == Some("season") {
            let id = ["real", "cycle", "spring", "summer", "autumn", "winter"].get(option).copied().unwrap_or("summer");
            self.portal.set_season(id);
            self.sync_selection_from_draft();
        }
    }

    fn sync_selection_from_draft(&mut self) {
        let weather = self.portal.draft.weather_preview.clone();
        let season = self.portal.draft.season.clone();
        if let Some(c) = self.combos.iter_mut().find(|c| c.id == "weather") {
            if let Some(i) = ["live", "random", "sunny", "cloudy", "rain", "storm", "snow", "night"].iter().position(|id| *id == weather) {
                c.selected = i;
            }
        }
        if let Some(c) = self.combos.iter_mut().find(|c| c.id == "season") {
            if let Some(i) = ["real", "cycle", "spring", "summer", "autumn", "winter"].iter().position(|id| *id == season) {
                c.selected = i;
            }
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
                let title = match c.id {
                    "region" => i18n::text("RowRegion"),
                    "weather" => i18n::text("RowWeather"),
                    "season" => i18n::text("RowSeason"),
                    "time" => i18n::text("RowDayNight"),
                    "language" => i18n::text("RowLanguage"),
                    "hotkey" => i18n::text("RowHotkey"),
                    other => other.to_string(),
                };
                push(&mut out, RowKind::Combo(i), format!("{title}: {label}"), &mut y);
            }
        }
        push(&mut out, RowKind::ExpanderSettings, i18n::text("SettingsTitle"), &mut y);
        if self.settings_expanded {
            for (i, (id, on)) in self.checks.iter().enumerate() {
                let name = match *id {
                    "weather" => i18n::text("RowWeatherEffects"),
                    "vehicles" => i18n::text("RowVehicles"),
                    "ambient" => i18n::text("RowBackground"),
                    "padding" => i18n::text("RowPadding"),
                    "automix" => i18n::text("CheckAutoMix"),
                    "autostart" => i18n::text("CheckAutostart"),
                    "autoupdate" => i18n::text("CheckAutoUpdate"),
                    "minimized" => i18n::text("CheckStartMinimized"),
                    other => other.to_string(),
                };
                let state = if *on { i18n::text("StatusOn") } else { i18n::text("StatusOff") };
                push(&mut out, RowKind::Check(i), format!("{name}: {state}"), &mut y);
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

/// Colours for the settings window, taken from the live sky and nudged so text stays readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneChrome {
    pub back: Rgba,
    pub card: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub sub: Rgba,
    pub accent: Rgba,
    pub slider: Rgba,
}

/// One short line under a section title. Vietnamese, and short enough for one row.
pub fn section_blurb(key: &str) -> &'static str {
    match key {
        "InfoTitle" => "Nơi và bầu trời đang hiện",
        "WeatherTitle" => "Mây, mưa và gió của khung cảnh",
        "SeasonTitle" => "Sắc mùa trên đường phố",
        "SceneryTitle" => "Ngày đêm, tàu và những chi tiết nhỏ",
        "SoundTitle" => "Âm thanh hoà cùng cảnh",
        "SystemTitle" => "Phím tắt, ngôn ngữ, lúc khởi động",
        "UpdateTitle" => "Bản mới, khi bạn muốn",
        _ => "",
    }
}

fn weather_shift(sky: Rgba, glow: Rgba, weather: &str) -> (Rgba, Rgba) {
    match weather {
        "rain" => (sky.mix(Rgba::rgb(70, 96, 120), 0.45), glow.mix(Rgba::rgb(150, 180, 200), 0.55)),
        "storm" => (sky.mix(Rgba::rgb(36, 32, 64), 0.55), glow.mix(Rgba::rgb(180, 160, 255), 0.4)),
        "snow" => (sky.mix(Rgba::rgb(210, 224, 236), 0.5), glow.mix(Rgba::rgb(230, 240, 255), 0.45)),
        "cloudy" => (sky.mix(Rgba::rgb(120, 128, 140), 0.35), glow.mix(Rgba::rgb(180, 186, 196), 0.4)),
        "night" => (sky.mix(Rgba::rgb(12, 16, 36), 0.55), glow.mix(Rgba::rgb(210, 220, 255), 0.5)),
        _ => (sky, glow),
    }
}

/// Panel palette for this hour and weather. Light mode lifts the same hue toward paper.
pub fn scene_chrome(hour: f32, weather: &str, light: bool) -> SceneChrome {
    let pal = crate::scene::palette_at(hour.rem_euclid(24.0));
    let (sky, glow) = weather_shift(pal[0], pal[3], weather);
    let paper = if light { Rgba::rgb(255, 252, 248) } else { Rgba::rgb(16, 14, 20) };
    let ink = if light { Rgba::rgb(32, 26, 28) } else { Rgba::rgb(246, 242, 236) };
    let lift = if light { 0.84 } else { 0.58 };
    let back = sky.mix(paper, lift);
    let card = sky.mix(paper, if light { 0.92 } else { 0.42 });
    let border = sky.mix(ink, if light { 0.16 } else { 0.28 });
    let accent_base = if light { Rgba::rgb(12, 104, 96) } else { Rgba::rgb(255, 186, 96) };
    let accent = glow.mix(accent_base, 0.42);
    SceneChrome {
        back,
        card,
        border,
        text: ink,
        sub: ink.mix(sky, 0.42),
        accent,
        slider: accent.mix(glow, 0.35),
    }
}

pub fn mix_chrome(from: SceneChrome, to: SceneChrome, t: f32) -> SceneChrome {
    let m = |a: Rgba, b: Rgba| a.mix(b, t);
    SceneChrome {
        back: m(from.back, to.back),
        card: m(from.card, to.card),
        border: m(from.border, to.border),
        text: m(from.text, to.text),
        sub: m(from.sub, to.sub),
        accent: m(from.accent, to.accent),
        slider: m(from.slider, to.slider),
    }
}

/// Smooth 0→1 over half a second. The panel uses this when day, night, or weather changes.
pub fn chrome_fade_t(elapsed_secs: f32) -> f32 {
    let u = (elapsed_secs / 0.5).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Footer band, button top, and button height at `dpi`. The button stays inside the client.
pub fn scaled_footer(client_h: i32, dpi: i32) -> (i32, i32, i32) {
    let band = px(52, dpi);
    let button = px(36, dpi);
    let mut top = client_h - px(46, dpi);
    if top + button > client_h {
        top = (client_h - button).max(0);
    }
    if top < 0 {
        top = 0;
    }
    let _ = band;
    (band, top, button)
}

fn put_bgra(pixels: &mut [u8], width: i32, x: i32, y: i32, c: Rgba) {
    if x < 0 || y < 0 || x >= width {
        return;
    }
    let height = if width <= 0 { 0 } else { pixels.len() / (width as usize * 4) };
    if (y as usize) >= height {
        return;
    }
    let i = (y as usize * width as usize + x as usize) * 4;
    if i + 3 >= pixels.len() {
        return;
    }
    let a = c.a as u32;
    if a == 0 {
        return;
    }
    if a >= 255 {
        pixels[i] = c.b;
        pixels[i + 1] = c.g;
        pixels[i + 2] = c.r;
        pixels[i + 3] = 255;
        return;
    }
    let inv = 255 - a;
    pixels[i] = ((c.b as u32 * a + pixels[i] as u32 * inv) / 255) as u8;
    pixels[i + 1] = ((c.g as u32 * a + pixels[i + 1] as u32 * inv) / 255) as u8;
    pixels[i + 2] = ((c.r as u32 * a + pixels[i + 2] as u32 * inv) / 255) as u8;
    pixels[i + 3] = 255;
}

fn fill_disc(pixels: &mut [u8], width: i32, cx: i32, cy: i32, r: i32, c: Rgba) {
    let r2 = r * r;
    for y in (cy - r)..=(cy + r) {
        for x in (cx - r)..=(cx + r) {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= r2 {
                put_bgra(pixels, width, x, y, c);
            }
        }
    }
}

/// Miniature of the taskbar sky: the same palette and arc, no icons and no place names.
pub fn paint_sky_strip(pixels: &mut [u8], width: i32, height: i32, hour: f32, weather: &str, tick: f32) {
    let width = width.max(0);
    let height = height.max(0);
    let need = (width as usize).saturating_mul(height as usize).saturating_mul(4);
    if width < 8 || height < 8 || pixels.len() < need {
        return;
    }
    let hour = hour.rem_euclid(24.0);
    let pal = crate::scene::palette_at(hour);
    let (top, glow) = weather_shift(pal[0], pal[3], weather);
    let (mid, _) = weather_shift(pal[1], pal[3], weather);
    let (bot, _) = weather_shift(pal[2], pal[3], weather);
    for y in 0..height {
        let f = y as f32 / height as f32;
        let c = if f < 0.55 { top.mix(mid, f / 0.55) } else { mid.mix(bot, (f - 0.55) / 0.45) };
        for x in 0..width {
            put_bgra(pixels, width, x, y, c);
        }
    }
    let night = hour < 5.0 || hour >= 19.5;
    if night {
        for i in 0..16 {
            let x = ((i * 97 + 13) as i32) % width;
            let y = ((i * 41) as i32) % (height / 2).max(1);
            let tw = 0.45 + 0.55 * (tick * 1.6 + i as f32).sin();
            let a = (180.0 * tw) as u8;
            put_bgra(pixels, width, x, y, Rgba::new(255, 248, 230, a));
        }
    }
    let day = (5.5..18.5).contains(&hour);
    let t = if day { crate::scene::sun_arc_t(hour) } else { crate::scene::moon_arc_t(hour) };
    let t = t.clamp(0.02, 0.98);
    let r = (height as f32 * 0.16).clamp(3.0, 8.0);
    let (ax, ay, _) = crate::scene::arc_point(t, r, width as f32, height as f32 * 0.78);
    let disc = if day { glow.mix(Rgba::rgb(255, 220, 120), 0.35) } else { Rgba::rgb(236, 236, 228) };
    fill_disc(pixels, width, ax.round() as i32, ay.round() as i32, r.round() as i32, disc);
    let veil = match weather {
        "rain" | "storm" => 90,
        "snow" | "cloudy" => 50,
        _ => 28,
    };
    for i in 0..4 {
        let drift = (tick * 18.0 + i as f32 * (width as f32 * 0.28)) % (width as f32 + 40.0);
        let cx = drift as i32 - 20;
        let cy = height / 5 + (i as i32 % 2) * (height / 7);
        fill_disc(pixels, width, cx, cy, height / 7, Rgba::new(255, 255, 255, veil));
        fill_disc(pixels, width, cx + height / 6, cy + 1, height / 9, Rgba::new(255, 255, 255, veil));
    }
    let ground = Rgba::rgb(28, 32, 40).mix(bot, 0.35);
    for x in 0..width {
        let wave = ((x as f32) * 0.04).sin() * (height as f32 * 0.06);
        let gy = (height as f32 * 0.78 + wave) as i32;
        for y in gy..height {
            put_bgra(pixels, width, x, y, ground);
        }
        if x % 37 < 8 {
            let bh = 6 + (x % 5) * 2;
            for y in (gy - bh)..gy {
                put_bgra(pixels, width, x, y, ground.mix(Rgba::rgb(20, 18, 24), 0.4));
            }
        }
    }
    if weather == "rain" || weather == "storm" {
        for i in 0..24 {
            let x = ((i * 29 + (tick * 40.0) as i32) % width.max(1) + width) % width;
            let y0 = (i * 17) % height;
            for k in 0..6 {
                put_bgra(pixels, width, x, y0 + k, Rgba::new(190, 210, 230, 140));
            }
        }
    }
    if weather == "snow" {
        for i in 0..18 {
            let x = ((i * 41 + (tick * 12.0) as i32) % width.max(1) + width) % width;
            let y = ((i * 23 + (tick * 10.0) as i32) % height.max(1) + height) % height;
            fill_disc(pixels, width, x, y, 1, Rgba::new(255, 255, 255, 220));
        }
    }
}

/// A settings card with the live sky strip on top. No taskbar icons and no personal data.
pub fn render_panel_sample(width: i32, height: i32, hour: f32, weather: &str, tick: f32) -> Vec<u8> {
    let width = width.max(1);
    let height = height.max(1);
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let chrome = scene_chrome(hour, weather, false);
    for y in 0..height {
        for x in 0..width {
            put_bgra(&mut pixels, width, x, y, chrome.back);
        }
    }
    let strip_h = (height / 5).clamp(36, 72);
    paint_sky_strip(&mut pixels, width, strip_h, hour, weather, tick);
    let card_top = strip_h + 12;
    let card_bot = (height - 16).max(card_top + 8);
    for y in card_top..card_bot {
        for x in 12..(width - 12).max(13) {
            put_bgra(&mut pixels, width, x, y, chrome.card);
        }
    }
    let track_y = card_top + (card_bot - card_top) / 2;
    for x in 28..(width - 28).max(29) {
        put_bgra(&mut pixels, width, x, track_y, chrome.border);
        put_bgra(&mut pixels, width, x, track_y + 1, chrome.border);
        if x < width / 2 {
            put_bgra(&mut pixels, width, x, track_y, chrome.slider);
            put_bgra(&mut pixels, width, x, track_y + 1, chrome.slider);
        }
    }
    fill_disc(&mut pixels, width, width / 2, track_y, 6, chrome.accent);
    pixels
}

/// Paint the same rows the Win32 portal lists, into a BGRA buffer.
/// Unix settings windows use this. It is not the WinForms card layout.
pub fn paint_portal(view: &PortalView, pixels: &mut [u8], width: i32, height: i32) {
    let width = width.max(0) as usize;
    let height = height.max(0) as usize;
    let need = width.saturating_mul(height).saturating_mul(4);
    if pixels.len() < need || width == 0 || height == 0 {
        return;
    }
    let bg = Rgba::rgb(32, 33, 38);
    let row_c = Rgba::rgb(46, 48, 56);
    let title = Rgba::rgb(70, 110, 150);
    for y in 0..height {
        for x in 0..width {
            put(pixels, width, x, y, bg);
        }
    }
    for row in view.rows() {
        let y0 = (row.y - view.scroll_y).max(0) as usize;
        let y1 = ((row.y - view.scroll_y + row.h).max(0) as usize).min(height);
        let color = if row.kind == RowKind::Title { title } else { row_c };
        for y in y0..y1 {
            for x in 8..width.saturating_sub(8) {
                put(pixels, width, x, y, color);
            }
        }
    }
}

fn put(pixels: &mut [u8], width: usize, x: usize, y: usize, c: Rgba) {
    let i = (y * width + x) * 4;
    if i + 3 < pixels.len() {
        pixels[i] = c.b;
        pixels[i + 1] = c.g;
        pixels[i + 2] = c.r;
        pixels[i + 3] = c.a;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortalInfoLines {
    pub line1: String,
    pub line2: String,
}

/// Location and scene lines shown in the info card. A missing forecast still produces a line.
pub fn portal_info_lines(weather: Option<&WeatherSnapshot>, cfg: &AppConfig, region: &RegionProfile) -> PortalInfoLines {
    let ok = weather.is_some_and(|w| w.ok);
    let location = if ok {
        crate::scene::short_place(weather.map(|w| w.location_name.as_str()))
    } else {
        i18n::text("NoLocation")
    };
    let temp = if ok {
        weather.unwrap().temperature_text(cfg.weather_units == "fahrenheit")
    } else {
        "—".into()
    };
    let cond = if ok { weather.unwrap().condition() } else { i18n::text("NoData") };
    let mode = crate::seasons::normalize_mode(&cfg.season);
    let effective = if crate::seasons::is_fixed(&cfg.season) {
        mode.clone()
    } else {
        crate::seasons::real_at(
            crate::time::CivilTime::new(2026, 12, 9, 8, 0, 0),
            crate::seasons::FALLBACK_LATITUDE,
        )
        .id()
        .to_string()
    };
    let season_name = i18n::text(&format!("Season.{effective}"));
    let suffix = if mode == "cycle" {
        i18n::text("SuffixCycle")
    } else if mode == "real" {
        i18n::text("SuffixReal")
    } else {
        String::new()
    };
    let showing_id = cfg.effective_weather(None);
    let showing_name = match showing_id {
        "sunny" | "cloudy" | "rain" | "storm" | "snow" | "night" => i18n::text(&format!("Weather.{showing_id}")),
        _ => i18n::text("LiveWeatherOf").replace("{0}", &cond),
    };
    let showing = if cfg.weather_preview == "random" {
        format!("{showing_name}{}", i18n::text("SuffixRandom"))
    } else {
        showing_name
    };
    PortalInfoLines {
        line1: i18n::format_key("InfoLine1", &[&location, &temp, &cond]),
        line2: i18n::format_key("InfoLine2", &[&region.name(), &format!("{season_name}{suffix}"), &showing]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::portal::Portal;

    #[test]
    fn settings_rows_show_the_stored_region_weather_and_season() {
        let mut cfg = AppConfig::fresh();
        cfg.region_mode = "hcmc".into();
        cfg.weather_preview = "random".into();
        cfg.season = "cycle".into();
        cfg.language = "vi".into();
        let view = PortalView::open(Portal::open(cfg), 600, 96);
        let rows = view.rows();
        let text = rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n");
        assert!(text.contains("TP. Hồ Chí Minh"), "{text}");
        assert!(text.contains("Ngẫu nhiên") || text.to_lowercase().contains("random") || text.contains("ngẫu"), "{text}");
        assert!(view.combos.iter().find(|c| c.id == "region").unwrap().selected == 1);
        assert!(view.combos.iter().find(|c| c.id == "weather").unwrap().selected == 1);
        assert!(view.combos.iter().find(|c| c.id == "season").unwrap().selected == 1);
        assert!(text.contains("Khu vực"), "{text}");
        assert!(text.contains("Tự phối theo cảnh"), "{text}");
        assert!(text.contains("Khởi động cùng Windows"), "{text}");
        assert!(!text.contains("region:"), "{text}");
        assert!(!text.contains("automix"), "{text}");
        assert!(!text.contains("autostart"), "{text}");
        assert!(!text.contains("autoupdate"), "{text}");
        assert!(!text.contains("minimized"), "{text}");
    }

    #[test]
    fn the_panel_palette_follows_the_hour_and_the_weather() {
        let dawn = scene_chrome(6.0, "sunny", false);
        let day = scene_chrome(12.0, "sunny", false);
        let dusk = scene_chrome(18.6, "sunny", false);
        let night = scene_chrome(22.0, "sunny", false);
        assert_ne!(dawn.back, day.back);
        assert_ne!(day.back, dusk.back);
        assert_ne!(dusk.back, night.back);
        assert_ne!(day.accent, night.accent);
        let rain = scene_chrome(12.0, "rain", false);
        assert_ne!(rain.back, day.back);
        assert!(rain.back.b as i32 + rain.back.g as i32 >= day.back.b as i32);
        assert_eq!(mix_chrome(day, night, 0.0), day);
        assert_eq!(mix_chrome(day, night, 1.0), night);
        let mid = mix_chrome(day, night, 0.5);
        assert_ne!(mid.back, day.back);
        assert_ne!(mid.back, night.back);
        assert!((chrome_fade_t(0.0) - 0.0).abs() < 0.001);
        assert!((chrome_fade_t(0.5) - 1.0).abs() < 0.001);
        let early = chrome_fade_t(0.1);
        assert!(early > 0.0 && early < 0.5, "the first moment of a phase change should still be mostly the old colour, got {early}");
        for key in ["InfoTitle", "WeatherTitle", "SeasonTitle", "SceneryTitle", "SoundTitle", "SystemTitle", "UpdateTitle"] {
            let line = section_blurb(key);
            assert!(!line.is_empty(), "{key}");
            assert!(line.chars().count() <= 42, "{key} is too long: {line}");
        }
    }

    #[test]
    fn the_footer_stays_inside_the_window_at_100_125_and_150_percent() {
        for dpi in [96, 120, 144] {
            for client_h in [560, 720, 900] {
                let scaled_h = px(client_h, dpi);
                let (band, top, button) = scaled_footer(scaled_h, dpi);
                assert!(band > 0 && button > 0, "dpi {dpi}");
                assert!(top >= 0, "dpi {dpi} top {top}");
                assert!(top + button <= scaled_h, "dpi {dpi}: button ends at {} past {scaled_h}", top + button);
                assert!(scaled_h - band <= top + px(16, dpi), "the button should sit in the footer band at {dpi}");
            }
        }
    }

    #[test]
    fn the_header_strip_shows_a_day_sun_and_a_night_sky() {
        let w = 320;
        let h = 56;
        let mut day = vec![0u8; (w * h * 4) as usize];
        let mut night = vec![0u8; (w * h * 4) as usize];
        paint_sky_strip(&mut day, w, h, 12.0, "sunny", 0.4);
        paint_sky_strip(&mut night, w, h, 23.0, "sunny", 0.4);
        let sample = |buf: &[u8], x: i32, y: i32| -> i32 {
            let i = ((y * w + x) * 4) as usize;
            buf[i + 2] as i32 + buf[i + 1] as i32 + buf[i] as i32
        };
        let day_sky = sample(&day, 8, 6);
        let night_sky = sample(&night, 8, 6);
        assert!(day_sky > night_sky + 40, "noon sky {day_sky} should be brighter than night {night_sky}");
        let mut brightest = 0;
        for y in 0..h / 2 {
            for x in w / 4..3 * w / 4 {
                brightest = brightest.max(sample(&day, x, y));
            }
        }
        assert!(brightest > day_sky + 30, "the sun disc should read brighter than the sky, {brightest} vs {day_sky}");
        let card = render_panel_sample(480, 220, 18.6, "rain", 1.2);
        assert_eq!(card.len(), 480 * 220 * 4);
        if let Some(dir) = std::env::var_os("PORTAL_SHOTS") {
            let dir = std::path::PathBuf::from(dir);
            let _ = std::fs::create_dir_all(&dir);
            for (name, hour, weather) in [
                ("panel-dawn", 6.2, "sunny"),
                ("panel-day", 12.0, "sunny"),
                ("panel-dusk", 18.6, "sunny"),
                ("panel-night", 22.5, "night"),
                ("panel-rain", 15.0, "rain"),
            ] {
                let px = render_panel_sample(640, 280, hour, weather, 0.8);
                let path = dir.join(format!("{name}.png"));
                let _ = write_png(&path, 640, 280, &px);
            }
        }
    }

    fn write_png(path: &std::path::Path, w: u32, h: u32, bgra: &[u8]) -> std::io::Result<()> {
        fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
            let mut out = Vec::new();
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            let mut crc = 0xFFFF_FFFFu32;
            for b in kind.iter().chain(data.iter()) {
                crc ^= *b as u32;
                for _ in 0..8 {
                    let bit = crc & 1;
                    crc >>= 1;
                    if bit == 1 {
                        crc ^= 0xEDB8_8320;
                    }
                }
            }
            out.extend_from_slice(&(!crc).to_be_bytes());
            out
        }
        let mut raw = Vec::with_capacity((w as usize + 1) * h as usize * 4);
        for y in 0..h as usize {
            raw.push(0);
            for x in 0..w as usize {
                let i = (y * w as usize + x) * 4;
                raw.push(bgra[i + 2]);
                raw.push(bgra[i + 1]);
                raw.push(bgra[i]);
                raw.push(255);
            }
        }
        let mut zlib = vec![0x78, 0x01];
        let mut i = 0;
        while i < raw.len() {
            let n = (raw.len() - i).min(65535);
            let last = i + n == raw.len();
            zlib.push(if last { 1 } else { 0 });
            zlib.extend_from_slice(&(n as u16).to_le_bytes());
            zlib.extend_from_slice(&(!(n as u16)).to_le_bytes());
            zlib.extend_from_slice(&raw[i..i + n]);
            i += n;
        }
        let mut s1 = 1u32;
        let mut s2 = 0u32;
        for b in &raw {
            s1 = (s1 + *b as u32) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(chunk(b"IHDR", &ihdr));
        png.extend(chunk(b"IDAT", &zlib));
        png.extend(chunk(b"IEND", &[]));
        std::fs::write(path, png)
    }
}
