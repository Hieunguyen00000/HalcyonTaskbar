//! Row-level ports of the C# scene, language, tray-contrast, cycle, starry-night,
//! and fixed-mode render tests. Each function is one C# method; every InlineData
//! row is asserted inside it.
//!
//! Not asserted here (no pure equivalent):
//! - WinForms control trees and layout pixels (panel open/retranslate/discard UI,
//!   live-switch card size, GDI `DrawString` glyph counts).
//! - `InstalledFontCollection` probes and `TextRenderer` measurement.
//! - `EventWaitHandle` / other Windows kernel objects (`TrayThemeSignal` events).
//! - Authenticode and `AudioTaskbar.exe` PE metadata are not in these methods.

use halcyon::color::Rgba;
use halcyon::config::{self, AppConfig};
use halcyon::effects;
use halcyon::i18n;
use halcyon::layout::Rect;
use halcyon::portal::{self, CloseChoice};
use halcyon::regions;
use halcyon::render;
use halcyon::scene::{self, ComposeInput, DayPhase, EnsuredBar};
use halcyon::seasons::{self, SeasonId};
use halcyon::time::CivilTime;
use halcyon::tray::{self, TrayAid};
use halcyon::updater;
use halcyon::weather::{self, WeatherSnapshot};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn scratch(label: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("halcyon-rows-{label}-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn near_f32(actual: f32, expected: f32, precision: i32) {
    let scale = 10f32.powi(precision);
    assert_eq!(
        (actual * scale).round(),
        (expected * scale).round(),
        "{actual} vs {expected} at {precision} dp"
    );
}

fn near_f64(actual: f64, expected: f64, precision: i32) {
    let scale = 10f64.powi(precision);
    assert_eq!(
        (actual * scale).round(),
        (expected * scale).round(),
        "{actual} vs {expected} at {precision} dp"
    );
}

fn cycle_cfg(minutes: f32, offset: f32) -> AppConfig {
    let mut c = AppConfig::fresh();
    c.time_mode = "cycle".into();
    c.day_cycle_minutes = minutes;
    c.day_cycle_offset_hours = offset;
    c.normalize();
    c
}

fn with_mode(time_mode: &str, preview: &str) -> AppConfig {
    let mut c = AppConfig::fresh();
    c.time_mode = time_mode.into();
    c.weather_preview = preview.into();
    c.day_cycle_minutes = 45.0;
    c.normalize();
    c
}

fn snap(code: i32, day: bool, name: &str, temp: f32) -> WeatherSnapshot {
    WeatherSnapshot {
        ok: true,
        source: "preview".into(),
        location_name: name.into(),
        country: String::new(),
        latitude: 10.77,
        longitude: 106.7,
        temperature_c: temp,
        weather_code: code,
        is_day: day,
        precipitation: 0.0,
        cloud_cover: 60.0,
        fetched_unix: 0.0,
        error: None,
    }
}

fn compose(cfg: &AppConfig, local: CivilTime, hour: Option<f32>, live: Option<&WeatherSnapshot>, preview: &str) -> scene::SceneMood {
    let season = if seasons::is_fixed(&cfg.season) {
        seasons::parse(&cfg.season)
    } else {
        SeasonId::Summer
    };
    scene::compose(ComposeInput {
        cfg,
        local,
        hour_override: hour,
        live,
        season,
        weather_preview: preview,
    })
}

fn cutouts(spec: &str, h: i32) -> Vec<Rect> {
    spec.split(',')
        .filter(|p| !p.is_empty())
        .map(|part| {
            let (l, r) = part.split_once('-').unwrap();
            let l: i32 = l.parse().unwrap();
            let r: i32 = r.parse().unwrap();
            Rect::new(l, 0, r - l, h)
        })
        .collect()
}

fn render_frames(cfg: &AppConfig, mood: &scene::SceneMood, region: &str, w: u32, h: u32, frames: i32, cuts: &[Rect]) -> Vec<u8> {
    let mut d = render::Diorama::new();
    let bar = Rect::new(0, 0, w as i32, h as i32);
    for i in 0..frames {
        d.render(cfg, mood, region, 30.0 + i as f64 / 30.0, w, h, cuts, bar);
    }
    d.pixels().to_vec()
}

fn assert_frame(px: &[u8], w: u32, h: u32) {
    assert_eq!(px.len(), w as usize * h as usize * 4, "{w}x{h}");
    assert!(px.len() > 100);
    assert!(px.iter().any(|b| *b != 0), "blank {w}x{h} frame");
}

fn mean_luma(px: &[u8]) -> f64 {
    let n = px.len() / 4;
    let mut s = 0.0;
    for chunk in px.chunks_exact(4) {
        let b = chunk[0] as f64;
        let g = chunk[1] as f64;
        let r = chunk[2] as f64;
        s += 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }
    s / n as f64
}

const VIET: &str = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬÈÉẺẼẸÊỀẾỂỄỆÌÍỈĨỊÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢÙÚỦŨỤƯỪỨỬỮỰỲÝỶỸỴĐ";

fn has_viet(s: &str) -> bool {
    s.chars().any(|c| VIET.contains(c))
}

fn has_kana(s: &str) -> bool {
    s.chars().any(|c| ('\u{3040}'..='\u{30FF}').contains(&c))
}

fn has_han(s: &str) -> bool {
    s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn has_ascii_run(s: &str, n: usize, lower_only: bool) -> bool {
    let mut run = 0;
    for c in s.chars() {
        let ok = if lower_only { c.is_ascii_lowercase() } else { c.is_ascii_alphabetic() };
        if ok {
            run += 1;
            if run >= n {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn placeholders(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        if chars[i] == '{' {
            let start = i;
            i += 1;
            let d0 = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i > d0 && i < chars.len() && chars[i] == '}' {
                out.push(chars[start..=i].iter().collect());
                i += 1;
                continue;
            }
            continue;
        }
        i += 1;
    }
    out.sort();
    out
}

fn csharp_literals(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut buf = String::new();
        while let Some(n) = chars.next() {
            if n == '\\' {
                if let Some(esc) = chars.next() {
                    buf.push(esc);
                }
                continue;
            }
            if n == '"' {
                break;
            }
            buf.push(n);
        }
        out.push(buf);
    }
    out
}

fn dynamic_keys() -> HashSet<String> {
    let mut keys = HashSet::new();
    for id in tray::SEASON_IDS {
        keys.insert(format!("Season.{id}"));
    }
    for id in tray::WEATHER_IDS {
        keys.insert(format!("Weather.{id}"));
    }
    for id in tray::TIME_IDS {
        keys.insert(format!("Time.{id}"));
    }
    for id in tray::CONTRAST_IDS {
        keys.insert(format!("TrayContrast.{id}"));
    }
    keys.insert("Region.auto".into());
    keys.insert("Region.default.pick".into());
    for r in regions::ALL {
        keys.insert(format!("Region.{}", r.id));
    }
    for id in effects::IDS {
        keys.insert(format!("Sound.{id}"));
    }
    for code in 0..100 {
        keys.insert(format!("Wx.{}", weather::condition_key(code, true)));
        keys.insert(format!("Wx.{}", weather::condition_key(code, false)));
    }
    keys.insert("Wx.unknown".into());
    keys
}

fn portal_lines(w: Option<&WeatherSnapshot>, cfg: &AppConfig, region: &regions::RegionProfile) -> (String, String) {
    let ok = w.is_some_and(|s| s.ok);
    let location = if ok {
        scene::short_place(w.map(|s| s.location_name.as_str()))
    } else {
        i18n::text("NoLocation")
    };
    let temp = if ok { w.unwrap().temperature_text(cfg.weather_units == "fahrenheit") } else { "—".into() };
    let cond = if ok { w.unwrap().condition() } else { i18n::text("NoData") };
    let season_id = if seasons::is_fixed(&cfg.season) {
        seasons::parse(&cfg.season)
    } else {
        seasons::real_at(CivilTime::new(2026, 12, 9, 12, 0, 0), seasons::FALLBACK_LATITUDE)
    };
    let mut season = i18n::text(&format!("Season.{}", season_id.id()));
    let mode = seasons::normalize_mode(&cfg.season);
    if mode == seasons::CYCLE {
        season.push_str(&i18n::text("SuffixCycle"));
    } else if mode == seasons::REAL {
        season.push_str(&i18n::text("SuffixReal"));
    }
    let effective = if cfg.weather_preview == "random" { "live" } else { cfg.weather_preview.as_str() };
    let mut showing = if matches!(effective, "sunny" | "cloudy" | "rain" | "storm" | "snow" | "night") {
        i18n::text(&format!("Weather.{effective}"))
    } else {
        i18n::format_key("LiveWeatherOf", &[&cond])
    };
    if cfg.weather_preview == "random" {
        showing.push_str(&i18n::text("SuffixRandom"));
    }
    let line1 = i18n::format_key("InfoLine1", &[&location, &temp, &cond]);
    let line2 = i18n::format_key("InfoLine2", &[&region.name(), &season, &showing]);
    (line1, line2)
}

// ---------------- SceneTests (43) ----------------

#[test]
fn virtual_hour_stays_in_0_to_24_over_a_long_run() {
    let cfg = cycle_cfg(30.0, 0.0);
    let t = CivilTime::new(2026, 11, 27, 0, 0, 0);
    for i in 0..20000 {
        let h = scene::virtual_hour(&cfg, t.add_seconds(i as f64 * 7.3), None);
        assert!(h.is_finite(), "{h}");
        assert!((0.0..=23.99999).contains(&h), "{h} at step {i}");
    }
}

#[test]
fn thirty_minute_cycle_wraps_exactly() {
    let cfg = cycle_cfg(30.0, 0.0);
    let t = CivilTime::new(2026, 11, 27, 10, 0, 0);
    let a = scene::virtual_hour(&cfg, t, None);
    let b = scene::virtual_hour(&cfg, t.add_minutes(30.0), None);
    let c = scene::virtual_hour(&cfg, t.add_minutes(60.0), None);
    near_f32(b, a, 2);
    near_f32(c, a, 2);
    let q = scene::virtual_hour(&cfg, t.add_minutes(7.5), None);
    near_f32(q, (a + 6.0) % 24.0, 1);
}

#[test]
fn dates_before_1970_do_not_go_negative() {
    let cfg = cycle_cfg(30.0, 0.0);
    let h = scene::virtual_hour(&cfg, CivilTime::new(1900, 1, 1, 0, 0, 0), None);
    assert!((0.0..=24.0).contains(&h), "{h}");
}

#[test]
fn real_mode_uses_wall_clock() {
    let mut cfg = AppConfig::fresh();
    cfg.time_mode = "real".into();
    cfg.normalize();
    let h = scene::virtual_hour(&cfg, CivilTime::new(2026, 1, 1, 13, 30, 0), None);
    near_f32(h, 13.5, 3);
}

#[test]
fn hour_override_wraps() {
    let cfg = cycle_cfg(30.0, 0.0);
    let now = CivilTime::new(2026, 6, 1, 8, 0, 0);
    for (input, expected) in [(25.0f32, 1.0), (-1.0, 23.0), (48.0, 0.0), (12.0, 12.0)] {
        let h = scene::virtual_hour(&cfg, now, Some(input));
        near_f32(h, expected, 3);
    }
}

#[test]
fn every_hour_has_a_phase() {
    let mut h = 0.0f32;
    while h < 24.0 {
        match scene::phase_at_hour(h) {
            DayPhase::Night | DayPhase::Dawn | DayPhase::Day | DayPhase::Golden | DayPhase::Dusk => {}
        }
        h += 0.25;
    }
    assert_eq!(scene::phase_at_hour(0.0), DayPhase::Night);
    assert_eq!(scene::phase_at_hour(12.0), DayPhase::Day);
}

#[test]
fn sun_and_moon_arc_parameters() {
    near_f32(scene::sun_arc_t(scene::SUN_RISE), 0.0, 3);
    near_f32(scene::sun_arc_t(scene::SUN_SET), 1.0, 3);
    let noon = scene::sun_arc_t(12.0);
    assert!((0.4..=0.6).contains(&noon), "{noon}");
    near_f32(scene::moon_arc_t(0.0), 0.5, 2);
    let mut h = 0.0f32;
    while h < 24.0 {
        if h < scene::SUN_RISE || h > scene::SUN_SET {
            let m = scene::moon_arc_t(h);
            assert!((-0.001..=1.001).contains(&m), "moon {m} at {h}");
        }
        h += 0.1;
    }
}

#[test]
fn sun_and_moon_stay_inside_the_bar() {
    for (w, h) in [(1920, 48), (2400, 60), (2880, 72), (5760, 144), (800, 30), (64, 16)] {
        let bar = EnsuredBar::ensure(w, h);
        for r in [3.0f32, 5.0, h as f32 * 0.12] {
            let mut t = -0.2f32;
            while t <= 1.2 {
                let (x, y, e) = bar.arc_point(t, r);
                assert!(x.is_finite() && y.is_finite(), "{w}x{h} t={t} r={r}");
                assert!((0.0..=1.0).contains(&e), "elev {e}");
                if (0.0..=1.0).contains(&t) {
                    assert!((0.0..=w as f32).contains(&x), "x {x} w {w} t {t}");
                    assert!((0.0..=h as f32).contains(&y), "y {y} h {h} t {t} r {r}");
                } else {
                    near_f32(e, 0.0, 5);
                    assert!((-0.05 * w as f32..=1.05 * w as f32).contains(&x), "x {x}");
                    assert!(y >= bar.ground_top, "y {y} ground {}", bar.ground_top);
                }
                t += 0.01;
            }
        }
    }
}

#[test]
fn zero_or_negative_size_bars_do_not_crash() {
    for (w, h) in [(0, 0), (1, 1), (-50, -10), (2, 48)] {
        let bar = EnsuredBar::ensure(w, h);
        let (x, y, _) = bar.arc_point(0.5, 3.0);
        assert!(x.is_finite() && y.is_finite(), "{w}x{h} -> {x},{y}");
    }
}

#[test]
fn train_progress_is_always_in_0_1() {
    let rows = [
        (0.0, 0.0, 60.0),
        (0.37, 1e9, 60.0),
        (0.9, 123456.789, 15.0),
        (f64::NAN, 10.0, 60.0),
        (0.0, f64::INFINITY, 60.0),
        (0.0, 10.0, 0.0),
        (0.0, 10.0, -5.0),
        (0.0, 10.0, f64::NAN),
        (-3.2, -999.0, 60.0),
    ];
    for (phase, time, period) in rows {
        let p = halcyon::transit::cycle(phase, time, period);
        assert!(!p.is_nan(), "{phase} {time} {period} -> {p}");
        assert!((0.0..=0.999999999).contains(&p), "{p}");
    }
}

#[test]
fn train_moves_smoothly_and_wraps_once_per_period() {
    let mut prev = halcyon::transit::cycle(0.2, 0.0, 60.0);
    let mut wraps = 0;
    for f in 1..=60 * 30 {
        let p = halcyon::transit::cycle(0.2, f as f64 / 30.0, 60.0);
        let mut dp = p - prev;
        if dp < 0.0 {
            wraps += 1;
            dp += 1.0;
        }
        assert!((0.0..=0.01).contains(&dp), "dp {dp} at {f}");
        prev = p;
    }
    assert_eq!(wraps, 1);
}

#[test]
fn scene_mood_is_finite_for_every_preview() {
    let local = CivilTime::new(2026, 11, 27, 12, 0, 0);
    for (preview, hour) in [("snow", 12.0f32), ("snow", 0.0), ("rain", 17.5), ("storm", 6.0), ("night", 23.0), ("live", 12.0)] {
        let mut cfg = AppConfig::fresh();
        cfg.weather_preview = preview.into();
        cfg.normalize();
        let mood = compose(&cfg, local, Some(hour), None, preview);
        assert!((0.0..=24.0).contains(&mood.hour), "{preview} hour {}", mood.hour);
        assert!((0.0..=1.0).contains(&mood.day_k), "day {}", mood.day_k);
        assert!((0.0..=1.0).contains(&mood.stars_k), "stars {}", mood.stars_k);
        assert!((0.0..=1.0).contains(&mood.lights_k), "lights {}", mood.lights_k);
        assert!((0.0..=1.0).contains(&mood.cloudiness), "cloud {}", mood.cloudiness);
        assert!((0.0..=1.0).contains(&mood.rain_amt), "rain {}", mood.rain_amt);
        assert!(mood.sun_x.is_finite(), "sun {}", mood.sun_x);
        if preview == "snow" {
            assert_eq!(mood.kind, weather::WeatherKind::Snow);
        }
    }
}

#[test]
fn full_frame_renders_without_exceptions() {
    let rows = [
        ("hcmc", "snow", "12", "1920x48"),
        ("baria-vungtau", "rain", "18.2", "1920x48"),
        ("hanoi", "storm", "2", "2400x60"),
        ("tokyo", "snow", "23", "2880x72"),
        ("paris", "night", "4", "1366x40"),
        ("default", "live", "9", "1920x48"),
        ("hcmc", "sunny", "12", "300x24"),
    ];
    let live = snap(73, true, "Ho Chi Minh City", 27.0);
    let local = CivilTime::new(2026, 11, 27, 12, 0, 0);
    for (region, preview, hour, size) in rows {
        let (w, h) = size.split_once('x').unwrap();
        let (w, h): (u32, u32) = (w.parse().unwrap(), h.parse().unwrap());
        let mut cfg = AppConfig::fresh();
        cfg.region_mode = region.into();
        cfg.weather_preview = preview.into();
        cfg.normalize();
        let hour: f32 = hour.parse().unwrap();
        let mood = compose(&cfg, local, Some(hour), Some(&live), preview);
        let cuts = cutouts("10-60,700-1200,1500-1900", h as i32);
        let px = render_frames(&cfg, &mood, region, w, h, 4, &cuts);
        assert_frame(&px, w, h);
    }
}

// ---------------- LanguageTests ----------------

#[test]
fn a_new_config_is_vietnamese() {
    assert_eq!(AppConfig::default().language, i18n::VI);
    let mut c = AppConfig::fresh();
    assert_eq!(c.language, i18n::VI);
    c.normalize();
    assert_eq!(c.language, i18n::VI);
}

#[test]
fn a_config_file_loads_its_language_and_anything_else_is_vietnamese() {
    let rows = [
        ("{}", "vi"),
        ("{\"configVersion\": 56, \"hotkey\": \"F8\", \"season\": \"summer\"}", "vi"),
        ("{\"language\": \"en\"}", "en"),
        ("{\"language\": \"ja\"}", "ja"),
        ("{\"language\": \"zh-Hans\"}", "zh-Hans"),
        ("{\"language\": \"EN-us\"}", "en"),
        ("{\"language\": \"ja-JP\"}", "ja"),
        ("{\"language\": \"zh-CN\"}", "zh-Hans"),
        ("{\"language\": \"zh_hans\"}", "zh-Hans"),
        ("{\"language\": \"klingon\"}", "vi"),
        ("{\"language\": \"\"}", "vi"),
        ("{\"language\": null}", "vi"),
    ];
    for (json, expected) in rows {
        let dir = scratch("langload");
        let p = dir.join("config.json");
        std::fs::write(&p, json).unwrap();
        let (cfg, err) = config::load_path(&p);
        assert!(err.is_none(), "{json} err {err:?}");
        assert_eq!(cfg.language, expected, "{json}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_language_is_saved_as_the_language_key_and_survives_a_round_trip() {
    for lang in i18n::IDS {
        let dir = scratch("langsave");
        let p = dir.join("config.json");
        let mut cfg = AppConfig::fresh();
        cfg.language = lang.into();
        cfg.hotkey = "F9".into();
        cfg.normalize();
        config::save_path(&p, &cfg).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains(&format!("\"language\": \"{lang}\"")), "{text}");
        let (back, err) = config::load_path(&p);
        assert!(err.is_none());
        assert_eq!(back.language, lang);
        assert_eq!(back.hotkey, "F9");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn normalize_is_idempotent_and_canonical() {
    for raw in ["vi", "VI", "en", "English", "ja", "JP", "zh", "zh-hans", "ZH-CN", "x"] {
        let mut c = AppConfig::fresh();
        c.language = raw.into();
        c.normalize();
        let once = c.language.clone();
        c.normalize();
        assert_eq!(c.language, once, "{raw}");
        assert!(i18n::IDS.contains(&c.language.as_str()), "{raw} -> {once}");
    }
}

#[test]
fn the_scoped_language_never_leaks_to_the_rest_of_the_process() {
    // Child-thread ExecutionContext flow (`Lang.Use` into an STA thread) is the
    // WinForms harness. Rust thread-locals do not cross `thread::spawn`. The
    // scope itself must not change the language seen after it ends.
    let before = i18n::current();
    {
        let _scope = i18n::use_lang(i18n::JA);
        assert_eq!(i18n::current(), i18n::JA);
        assert!(i18n::set(i18n::EN));
        assert_eq!(i18n::current(), i18n::EN);
    }
    assert_eq!(i18n::current(), before);
}

#[test]
fn every_key_has_a_non_empty_translation_in_all_four_languages() {
    let mut bad = Vec::new();
    let keys = i18n::keys();
    for k in &keys {
        let Some(row) = i18n::translations(k) else {
            bad.push(format!("{k}: missing"));
            continue;
        };
        if row.len() != 4 {
            bad.push(format!("{k}: {} columns", row.len()));
            continue;
        }
        for (i, cell) in row.iter().enumerate() {
            if cell.trim().is_empty() {
                bad.push(format!("{k}: empty {}", i18n::IDS[i]));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(keys.len() >= 150, "keys: {}", keys.len());
}

#[test]
fn every_translation_has_the_same_placeholders_as_the_vietnamese() {
    let mut bad = Vec::new();
    for k in i18n::keys() {
        let row = i18n::translations(&k).unwrap();
        let vi = placeholders(&row[0]);
        for i in 1..4 {
            let other = placeholders(&row[i]);
            if vi != other {
                bad.push(format!("{k} [{}]: {other:?} vs vi {vi:?}", i18n::IDS[i]));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn translations_are_really_in_their_language() {
    let mut bad = Vec::new();
    for k in i18n::keys() {
        let row = i18n::translations(&k).unwrap();
        for i in 1..4 {
            if has_viet(&row[i]) {
                bad.push(format!("{k} [{}] has Vietnamese letters: {}", i18n::IDS[i], row[i]));
            }
        }
        if has_kana(&row[1]) || has_han(&row[1]) {
            bad.push(format!("{k} [en] has CJK: {}", row[1]));
        }
        if !has_kana(&row[2]) && !has_han(&row[2]) && has_ascii_run(&row[2], 2, false) && !row[2].starts_with("{0}") {
            bad.push(format!("{k} [ja] has no Japanese: {}", row[2]));
        }
        if !has_han(&row[3]) && has_ascii_run(&row[3], 2, false) && !row[3].starts_with("{0}") {
            bad.push(format!("{k} [zh] has no Chinese: {}", row[3]));
        }
        if has_kana(&row[3]) {
            bad.push(format!("{k} [zh] has Japanese kana: {}", row[3]));
        }
        if row[1] == row[0] && has_ascii_run(&row[0], 3, true) {
            bad.push(format!("{k} [en] is the Vietnamese text: {}", row[1]));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn every_string_member_resolves_to_its_own_translation() {
    let keys = i18n::keys();
    let plain: Vec<_> = keys.iter().filter(|k| !k.contains('.')).cloned().collect::<Vec<_>>();
    assert!(plain.len() >= 100, "members: {}", plain.len());
    for lang in i18n::IDS {
        i18n::with_lang(lang, || {
            let col = i18n::index(lang);
            let mut bad = Vec::new();
            for k in &plain {
                let row = i18n::translations(k).unwrap();
                let v = i18n::key_in(lang, k);
                if v != row[col] {
                    bad.push(format!("{k} = '{v}', table says '{}'", row[col]));
                }
                let ph = placeholders(&row[col]);
                if ph.is_empty() {
                    continue;
                }
                let max_i = ph.iter().filter_map(|p| p.trim_matches(|c| c == '{' || c == '}').parse::<usize>().ok()).max().unwrap_or(0);
                let args: Vec<String> = (0..=max_i).map(|i| format!("⟨arg{i}⟩")).collect();
                let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                let formatted = i18n::format_key(k, &refs);
                for token in &ph {
                    let idx: usize = token.trim_matches(|c| c == '{' || c == '}').parse().unwrap();
                    if !formatted.contains(&args[idx]) {
                        bad.push(format!("{k} [{lang}] drops {}: {formatted}", args[idx]));
                    }
                }
            }
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        });
    }
}

#[test]
fn every_list_entry_region_sound_and_weather_condition_has_a_row() {
    let wanted = dynamic_keys();
    let table: HashSet<String> = i18n::keys().into_iter().collect();
    let missing: Vec<_> = wanted.iter().filter(|k| !table.contains(*k)).cloned().collect();
    assert!(missing.is_empty(), "missing: {}", missing.join(", "));
    let unused: Vec<_> = table.iter().filter(|k| k.contains('.') && !wanted.contains(*k)).cloned().collect();
    assert!(unused.is_empty(), "unused: {}", unused.join(", "));
}

#[test]
fn the_vietnamese_column_matches_the_catalogs_vietnamese_names() {
    for r in regions::ALL {
        assert_eq!(r.name_vi, i18n::key_in(i18n::VI, &format!("Region.{}", r.id)));
    }
    let sounds = [
        ("rain", "Mưa rơi"),
        ("thunder", "Sấm sét"),
        ("wind", "Gió"),
        ("traffic", "Xe cộ"),
        ("horns", "Còi xe"),
        ("train", "Tàu hỏa (xa / gần)"),
        ("airplane", "Máy bay (cất cánh)"),
        ("birds", "Chim hót"),
        ("insects", "Côn trùng, ve, dế"),
        ("animals", "Ếch, chó, gà gáy"),
        ("waves", "Sóng nước"),
    ];
    assert_eq!(effects::IDS.len(), sounds.len());
    for (id, name) in sounds {
        assert!(effects::IDS.contains(&id));
        assert_eq!(name, i18n::key_in(i18n::VI, &format!("Sound.{id}")));
    }
    let clear = snap(0, true, "x", 20.0);
    let thunder = snap(95, true, "x", 20.0);
    assert_eq!(clear.condition_vi(), "Nắng");
    assert_eq!(thunder.condition_vi(), "Dông");
    i18n::with_lang(i18n::EN, || {
        assert_eq!(clear.condition_vi(), "Nắng");
        assert_eq!(clear.condition(), "Sunny");
    });
}

#[test]
fn tray_menu_lists_and_summaries_follow_the_language() {
    for lang in [i18n::EN, i18n::JA, i18n::ZH] {
        i18n::with_lang(lang, || {
            let mut texts: Vec<String> = tray::top_level(false).into_iter().filter(|e| e.id != tray::SEP).map(|e| e.text).collect();
            texts.extend(tray::seasons().into_iter().map(|(_, l)| l));
            texts.extend(tray::weathers().into_iter().map(|(_, l)| l));
            texts.extend(tray::times().into_iter().map(|(_, l)| l));
            texts.push(i18n::text("Region.auto"));
            for r in regions::ALL {
                if r.id == "default" {
                    texts.push(i18n::text("Region.default.pick"));
                } else {
                    texts.push(r.name());
                }
            }
            for id in effects::IDS {
                texts.push(i18n::text(&format!("Sound.{id}")));
            }
            texts.push(i18n::text("TrayIconPadding"));
            texts.push(i18n::text("ButtonUpdate"));
            let w = snap(61, true, "Tokyo", 12.0);
            let mut cfg = AppConfig::fresh();
            cfg.season = "cycle".into();
            cfg.weather_preview = "random".into();
            cfg.language = lang.into();
            cfg.normalize();
            let (line1, line2) = portal_lines(Some(&w), &cfg, regions::get("tokyo"));
            texts.push(line1);
            texts.push(line2);
            texts.push(portal_lines(None, &cfg, regions::get("default")).0);
            texts.push(scene::cycle_label(30.0));
            texts.push(scene::cycle_label(0.5));
            let bad: Vec<_> = texts.iter().filter(|t| t.trim().is_empty() || has_viet(t)).cloned().collect();
            assert!(bad.is_empty(), "{lang}\n{}", bad.join("\n"));
            assert_eq!(i18n::key_in(lang, "TrayOpen"), tray::top_level(false)[0].text);
        });
    }
}

#[test]
fn interface_code_has_no_hard_coded_vietnamese_text_left() {
    let files = [
        "PortalForm.cs",
        "TrayApp.cs",
        "TrayMenuModel.cs",
        "PortalHost.cs",
        "AutoUpdater.cs",
        "StoreEdition.cs",
        "Program.cs",
        "PortalPreview.cs",
        "WeatherService.cs",
    ];
    let root = repo_root();
    let mut bad = Vec::new();
    for f in files {
        let path = root.join("src").join(f);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for (i, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line.contains("Log(") || line.contains("TallSample") {
                continue;
            }
            let code = if let Some(cmt) = line.find("//") { &line[..cmt] } else { line };
            for lit in csharp_literals(code) {
                if has_viet(&lit) {
                    bad.push(format!("{f}:{}: \"{lit}\"", i + 1));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_panel_opens_in_the_configured_language_with_the_choice_in_the_system_card() {
    // Combo SelectedIndex, CardTitleOf, and AllControls() are the WinForms tree.
    // The strings those controls show are the table.
    let _vi = i18n::use_lang(i18n::VI);
    for (i, (id, _)) in i18n::NATIVES.iter().enumerate() {
        assert_eq!(i18n::index(id), i);
    }
    assert_eq!(i18n::NATIVES.map(|(_, n)| n).to_vec(), vec!["Tiếng Việt", "English", "日本語", "中文（简体）"]);
    for lang in i18n::IDS {
        let mut cfg = AppConfig::fresh();
        cfg.language = lang.into();
        cfg.normalize();
        let _portal = portal::Portal::open(cfg);
        assert_eq!(i18n::current(), lang);
        assert_eq!(i18n::index(lang), i18n::IDS.iter().position(|x| *x == lang).unwrap());
        assert_eq!(i18n::key_in(lang, "SystemTitle"), i18n::text("SystemTitle"));
        assert_eq!(i18n::key_in(lang, "ButtonSave"), i18n::text("ButtonSave"));
        assert_eq!(i18n::key_in(lang, "SettingsTitle"), i18n::text("SettingsTitle"));
        assert!(!i18n::text("SystemTitle").trim().is_empty());
        assert!(!i18n::text("ButtonSave").trim().is_empty());
        if lang == i18n::VI {
            continue;
        }
        for key in ["Region.auto", "Weather.live", "Season.summer", "Time.cycle", "Weather.rain", "Season.autumn", "Time.night"] {
            let s = i18n::text(key);
            assert!(!has_viet(&s), "{lang} {key} '{s}'");
        }
        for r in regions::ALL {
            let s = if r.id == "default" { i18n::text("Region.default.pick") } else { r.name() };
            assert!(!has_viet(&s), "{lang} region '{s}'");
        }
    }
}

#[test]
fn picking_a_language_retranslates_the_open_panel_and_keeps_every_selection() {
    // Expander flags and combo indices are the control tree. The draft keeps
    // the same ids, and the labels follow the new language.
    let _vi = i18n::use_lang(i18n::VI);
    let mut cfg = AppConfig::fresh();
    cfg.weather_preview = "rain".into();
    cfg.season = "autumn".into();
    cfg.region_mode = "tokyo".into();
    cfg.time_mode = "night".into();
    cfg.normalize();
    let mut host = portal::Portal::open(cfg);
    assert_eq!(i18n::text("Weather.rain"), "Mưa rào");
    let kept = (host.draft.weather_preview.clone(), host.draft.season.clone(), host.draft.region_mode.clone(), host.draft.time_mode.clone());
    host.set_language(i18n::EN);
    assert_eq!(host.draft.language, i18n::EN);
    assert_eq!(i18n::current(), i18n::EN);
    assert_eq!(i18n::text("ButtonSave"), "Save settings");
    assert_eq!(i18n::text("Weather.rain"), "Rain showers");
    assert_eq!(i18n::text("Season.autumn"), "Autumn");
    assert_eq!(regions::get("tokyo").name(), "Tokyo / Japan");
    assert_eq!(
        (host.draft.weather_preview.as_str(), host.draft.season.as_str(), host.draft.region_mode.as_str(), host.draft.time_mode.as_str()),
        (kept.0.as_str(), kept.1.as_str(), kept.2.as_str(), kept.3.as_str())
    );
    assert_eq!(host.draft.weather_preview, "rain");
    assert!(host.dirty());
    assert_eq!(i18n::text("Unsaved"), "● Unsaved");
}

#[test]
fn a_saved_language_is_kept_and_discarding_goes_back_to_it() {
    // The save click is WinForms. The host keeps the saved language and
    // discard restores it.
    let _vi = i18n::use_lang(i18n::VI);
    let mut host = portal::Portal::open(AppConfig::fresh());
    host.set_language(i18n::JA);
    assert!(host.dirty());
    host.save();
    assert!(!host.dirty());
    assert_eq!(i18n::current(), i18n::JA);
    assert_eq!(i18n::text("Saved"), "✓ 保存済み");
    host.set_language(i18n::ZH);
    assert_eq!(i18n::current(), i18n::ZH);
    assert_eq!(i18n::text("ButtonSave"), "保存设置");
    assert!(host.close(CloseChoice::Discard));
    assert_eq!(host.draft.language, i18n::JA);
    assert_eq!(i18n::current(), i18n::JA);
    assert_eq!(i18n::text("ButtonSave"), "設定を保存");
    assert_eq!(i18n::index(&host.draft.language), i18n::index(i18n::JA));
}

#[test]
fn japanese_and_chinese_use_a_cjk_ui_font_and_the_others_keep_segoe_ui() {
    // The open panel's Font.Name and InstalledFontCollection are GDI.
    // UiFonts.For with a known installed set is the decision the panel applies.
    let installed = ["Yu Gothic UI", "Yu Gothic UI Semibold", "Microsoft YaHei UI", "Meiryo UI"];
    for lang in i18n::IDS {
        let (body, _) = i18n::ui_font("Segoe UI", false, lang, &installed);
        let (title, title_bold) = i18n::ui_font("Segoe UI Semibold", false, lang, &installed);
        if lang == i18n::VI || lang == i18n::EN {
            assert_eq!(body, "Segoe UI");
            assert_eq!(title, "Segoe UI Semibold");
            assert!(!title_bold);
        }
        if lang == i18n::JA {
            assert_eq!(body, "Yu Gothic UI");
            assert_eq!(title, "Yu Gothic UI Semibold");
        }
        if lang == i18n::ZH {
            assert_eq!(body, "Microsoft YaHei UI");
            assert_eq!(title, "Microsoft YaHei UI");
            assert!(title_bold);
        }
    }
    assert_eq!(i18n::ui_font("Segoe UI Semibold", false, i18n::JA, &["Yu Gothic UI"]), ("Yu Gothic UI".into(), true));
    assert_eq!(i18n::ui_font("Segoe UI", false, i18n::JA, &["Meiryo UI"]), ("Meiryo UI".into(), false));
    assert_eq!(i18n::ui_font("Segoe UI Semibold", false, i18n::JA, &["Meiryo UI"]), ("Meiryo UI".into(), true));
}

#[test]
fn without_any_cjk_font_the_panel_falls_back_to_segoe_ui() {
    let none: &[&str] = &[];
    assert_eq!(i18n::ui_font("Segoe UI", false, i18n::VI, none), ("Segoe UI".into(), false));
    assert_eq!(i18n::ui_font("Segoe UI Semibold", false, i18n::EN, none), ("Segoe UI Semibold".into(), false));
    assert_eq!(i18n::ui_font("Consolas", false, i18n::JA, none), ("Consolas".into(), false));
    let (fam, bold) = i18n::ui_font("Segoe UI", false, i18n::ZH, none);
    assert!(fam == "Segoe UI" || none.iter().any(|f| f.eq_ignore_ascii_case(&fam)), "{fam}");
    assert!(!bold);
    assert_eq!(fam, "Segoe UI");
}

// ---------------- TrayContrastTests (40) ----------------

#[test]
fn setting_values_normalize() {
    // null and "" both go through an empty string.
    for (raw, expected) in [
        ("", "auto"),
        ("", "auto"),
        ("AUTO", "auto"),
        ("white", "auto"),
        ("plate", "plate"),
        (" Scrim ", "plate"),
        ("off", "off"),
        ("system", "off"),
    ] {
        assert_eq!(config::normalize_tray(raw), expected, "{raw}");
    }
}

#[test]
fn default_config_is_auto_and_old_or_odd_values_are_fixed_on_load() {
    assert_eq!(AppConfig::fresh().tray_contrast, "auto");
    let dir = scratch("tray");
    let p = dir.join("config.json");
    std::fs::write(&p, r#"{ "trayContrast": "scrim" }"#).unwrap();
    assert_eq!(config::load_path(&p).0.tray_contrast, "plate");
    std::fs::write(&p, r#"{ "trayContrast": "???" }"#).unwrap();
    assert_eq!(config::load_path(&p).0.tray_contrast, "auto");
    std::fs::write(&p, "{ }").unwrap();
    assert_eq!(config::load_path(&p).0.tray_contrast, "auto");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_auto_in_light_mode_asks_the_tap_for_a_white_tray() {
    for (mode, light, expected) in [("auto", true, true), ("auto", false, false), ("plate", true, false), ("off", true, false)] {
        assert_eq!(tray::wants_white_tray(mode, light), expected, "{mode} {light}");
    }
}

#[test]
fn plate_only_when_opted_in() {
    let rows = [
        ("auto", true, true, TrayAid::None),
        ("auto", false, true, TrayAid::None),
        ("plate", true, true, TrayAid::LightPlate),
        ("plate", false, true, TrayAid::DarkPlate),
        ("off", true, true, TrayAid::None),
        ("auto", true, false, TrayAid::None),
        ("plate", true, false, TrayAid::None),
    ];
    for (mode, light, behind, expected) in rows {
        assert_eq!(tray::decide(mode, light, behind), expected, "{mode} {light} {behind}");
    }
}

#[test]
fn explorer_restart_hint_when_the_loaded_tap_cannot_whiten_the_tray() {
    for (wants, loaded, white, expected) in [(true, true, false, true), (true, true, true, false), (true, false, false, false), (false, true, false, false)] {
        assert_eq!(tray::needs_explorer_restart_for_white_tray(wants, loaded, white), expected);
    }
}

#[test]
fn both_plates_keep_aa_contrast_for_the_tray_glyphs_over_any_scene() {
    let scenes = [
        Rgba::rgb(0, 0, 0),
        Rgba::rgb(255, 255, 255),
        Rgba::rgb(18, 26, 52),
        Rgba::rgb(120, 170, 230),
        Rgba::rgb(40, 90, 40),
        Rgba::rgb(230, 140, 60),
        Rgba::rgb(128, 128, 128),
    ];
    for scene in scenes {
        for aid in [TrayAid::LightPlate, TrayAid::DarkPlate] {
            let under = Rgba::over(tray::plate_color(aid), scene);
            let ratio = Rgba::contrast_ratio(tray::glyph_color(aid), under);
            assert!(ratio >= tray::MIN_CONTRAST, "{aid:?} over {scene:?}: {ratio:.2}");
        }
    }
}

#[test]
fn contrast_math_matches_wcag() {
    near_f64(Rgba::contrast_ratio(Rgba::rgb(0, 0, 0), Rgba::rgb(255, 255, 255)), 21.0, 1);
    near_f64(Rgba::contrast_ratio(Rgba::rgb(255, 0, 0), Rgba::rgb(255, 0, 0)), 1.0, 3);
    let over = Rgba::over(Rgba::new(255, 255, 255, 128), Rgba::rgb(0, 0, 0));
    assert_eq!((over.a, over.r, over.g, over.b), (255, 128, 128, 128));
}

#[test]
fn plate_rect_covers_the_tray_with_a_margin_inside_the_bar() {
    let bar = Rect::new(0, 1032, 1920, 48);
    let tray = Rect::new(1700, 1032, 220, 48);
    let r = tray::plate_rect(tray, bar, 1.0);
    assert_eq!(r, Rect::new(1696, 4, 224, 40));
    assert!(tray::plate_rect(Rect::empty(), bar, 1.0).is_empty());
    let vbar = Rect::new(1872, 0, 48, 1080);
    let vr = tray::plate_rect(Rect::new(1872, 900, 48, 180), vbar, 1.0);
    assert_eq!(vr, Rect::new(4, 896, 40, 184));
}

#[test]
fn rendered_clock_black_sinks_white_reads_without_a_plate() {
    // GDI DrawString of "12:00" (lit glyph pixels) needs an installed Segoe UI
    // rasterizer. The three background samples are the plate composite.
    let scene = Rgba::rgb(18, 26, 52);
    let black = Rgba::rgb(0, 0, 0);
    let white = Rgba::rgb(255, 255, 255);
    let bar = Rect::new(0, 0, 520, 48);
    let plate = tray::plate_rect(Rect::new(380, 0, 140, 48), bar, 1.0);
    assert!(400 >= plate.x && 400 < plate.right() && 24 >= plate.y && 24 < plate.bottom());
    assert_eq!(tray::decide("auto", true, true), TrayAid::None);
    assert!(Rgba::contrast_ratio(black, scene) < 1.5, "black clock should sink into the night scene");
    assert_eq!(tray::decide("plate", true, true), TrayAid::LightPlate);
    let plated = Rgba::over(tray::plate_color(TrayAid::LightPlate), scene);
    assert!(Rgba::contrast_ratio(black, plated) >= tray::MIN_CONTRAST, "plate keeps the black clock readable");
    assert_eq!(tray::decide("auto", true, true), TrayAid::None);
    assert_eq!((scene.r, scene.g, scene.b, scene.a), (18, 26, 52, 255));
    assert!(Rgba::contrast_ratio(white, scene) >= tray::MIN_CONTRAST, "white clock on the night scene");
}

#[test]
fn signal_publishes_only_changes_and_reads_the_tap_report() {
    // Named EventWaitHandle create/open/set is a Windows kernel object.
    // Publish returns true only when the wish changes.
    let mut sig = tray::TrayThemeWish::new();
    assert!(sig.publish(true));
    assert!(!sig.publish(true));
    assert_eq!(sig.wants_white(), Some(true));
    assert!(sig.publish(false));
    assert_eq!(sig.wants_white(), Some(false));
    assert!(!sig.publish(false));
}

#[test]
fn app_and_taskbartap_agree_on_the_tray_names_and_the_tap_saves_before_it_changes() {
    let cpp = std::fs::read_to_string(repo_root().join("src/TaskbarTap/TaskbarTap.cpp")).unwrap();
    let native = |name: &str| format!("L\"{}\"", name.replace('\\', "\\\\"));
    assert!(cpp.contains(&native(halcyon::safety::tap_events::TRAY_DARK)));
    assert!(cpp.contains(&native(halcyon::safety::tap_events::TRAY_THEMED)));
    let read = cpp.find("ReadProperty(r.element, L\"RequestedTheme\"").unwrap();
    let capture = cpp.find("Capture(r, snap, L\"RequestedTheme\")").unwrap();
    let set = cpp[capture..].find("SetProperty(r.element, val, snap.index)").map(|i| i + capture).unwrap();
    assert!(read > 0 && capture > read && set > capture, "tray theme must be captured before it is changed");
    assert!(cpp.contains(&native(halcyon::safety::tap_events::TRAY_WHITE2)));
    let fg_read = cpp.find("ReadProperty(r.element, L\"Foreground\"").unwrap();
    let fg_capture = cpp.find("Capture(r, snap, L\"Foreground\")").unwrap();
    let fg_set = cpp[fg_capture..].find("SetProperty(r.element, val, snap.index)").map(|i| i + fg_capture).unwrap();
    assert!(fg_read > 0 && fg_capture > fg_read && fg_set > fg_capture, "tray text must be captured before it turns white");
    assert!(cpp.contains("L\"#FFFFFFFF\""));
    for t in ["TextBlock", "FontIcon"] {
        assert!(cpp.contains(&format!("L\".Controls.{t}\"")));
    }
    assert!(cpp.contains("IsTrayNode(relation.Parent)"));
}

#[test]
fn menu_lists_three_translated_choices() {
    for lang in i18n::IDS {
        i18n::with_lang(lang, || {
            let items = tray::contrasts();
            let ids: Vec<_> = items.iter().map(|(id, _)| id.as_str()).collect();
            assert_eq!(ids, tray::CONTRAST_IDS);
            for (_, label) in &items {
                assert!(!label.starts_with("TrayContrast."));
            }
            let labels: HashSet<_> = items.iter().map(|(_, l)| l.clone()).collect();
            assert_eq!(labels.len(), 3);
            assert!(!i18n::text("TrayContrastMenu").trim().is_empty());
        });
    }
}

// ---------------- CycleTests rows not previously covered ----------------

#[test]
fn changing_the_length_live_does_not_jump_the_sky() {
    let mut now = CivilTime::new(2026, 11, 27, 15, 52, 17);
    now.millis = 345;
    for (from, to) in [(30.0f32, 1.0), (30.0, 90.0), (30.0, 1440.0), (1440.0, 0.5), (10080.0, 15.0)] {
        let mut c = cycle_cfg(from, 7.25);
        let before = scene::virtual_hour(&c, now, None);
        scene::set_cycle_minutes(&mut c, to, now);
        let after = scene::virtual_hour(&c, now, None);
        let d = (after - before).abs().min(24.0 - (after - before).abs());
        assert!(d < 0.02, "{before} → {after} ({from} → {to})");
        assert!((c.day_cycle_minutes - to).abs() < 1e-3, "{}", c.day_cycle_minutes);
        assert!((0.0..=24.0).contains(&c.day_cycle_offset_hours), "{}", c.day_cycle_offset_hours);
    }
}

#[test]
fn invalid_live_values_fall_back_cleanly() {
    let now = CivilTime::new(2026, 11, 27, 12, 0, 0);
    for bad in [0.0f32, -5.0, f32::NAN] {
        let mut c = cycle_cfg(60.0, 0.0);
        scene::set_cycle_minutes(&mut c, bad, now);
        assert!((c.day_cycle_minutes - 30.0).abs() < 1e-3, "{bad} -> {}", c.day_cycle_minutes);
        assert!(scene::virtual_hour(&c, now, None).is_finite());
    }
}

#[test]
fn custom_length_round_trips_through_config_json() {
    let dir = scratch("cycle");
    let path = dir.join("config.json");
    let c = cycle_cfg(90.0, 0.0);
    config::save_path(&path, &c).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"dayCycleMinutes\": 90"), "{text}");
    let (back, err) = config::load_path(&path);
    assert!(err.is_none());
    assert!((back.day_cycle_minutes - 90.0).abs() < 1e-3);
    std::fs::write(&path, r#"{"configVersion":53,"timeMode":"cycle","dayCycleMinutes":2880}"#).unwrap();
    let (back, err) = config::load_path(&path);
    assert!(err.is_none());
    assert!((back.day_cycle_minutes - 2880.0).abs() < 1e-3);
    std::fs::write(&path, r#"{"configVersion":53,"dayCycleMinutes":-1}"#).unwrap();
    let (back, err) = config::load_path(&path);
    assert!(err.is_none());
    assert!((back.day_cycle_minutes - 30.0).abs() < 1e-3);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------- StarryNightTests rows not previously covered ----------------

#[test]
fn leaving_starry_night_does_not_flip_the_clock_back_or_lock_it() {
    let mut c = with_mode("cycle", "live");
    c.apply_weather_override_selection("night");
    c.apply_weather_override_selection("sunny");
    assert_eq!(c.time_mode, "night");
    c.time_mode = "cycle".into();
    c.normalize();
    assert_eq!(c.time_mode, "cycle");
    c.weather_preview = "night".into();
    c.normalize();
    assert_eq!(c.time_mode, "cycle");
}

#[test]
fn null_selection_is_live_and_harmless() {
    // C# null becomes "live" before normalize. The Rust entry takes &str; ""
    // normalizes to live and does not move the clock.
    let mut c = with_mode("day", "live");
    assert!(!c.apply_weather_override_selection(""));
    assert_eq!(c.weather_preview, "live");
    assert_eq!(c.time_mode, "day");
}

#[test]
fn starry_night_round_trips_through_config_json() {
    let dir = scratch("starry");
    let path = dir.join("config.json");
    let mut c = with_mode("real", "live");
    c.apply_weather_override_selection("Đêm sao");
    config::save_path(&path, &c).unwrap();
    let (back, err) = config::load_path(&path);
    assert!(err.is_none());
    assert_eq!(back.weather_preview, "night");
    assert_eq!(back.time_mode, "night");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_is_at_least_5_3_2() {
    let v = updater::SemVer::parse(halcyon::VERSION).expect(halcyon::VERSION);
    let floor = updater::SemVer { major: 5, minor: 3, patch: 2, pre: String::new() };
    assert!(v >= floor, "{v:?}");
}

#[test]
fn portal_source_keeps_hieus_constraints() {
    let root = repo_root();
    let portal_cs = std::fs::read_to_string(root.join("src/PortalForm.cs")).unwrap();
    let tray_cs = std::fs::read_to_string(root.join("src/TrayApp.cs")).unwrap();
    assert!(!portal_cs.contains("github.com"));
    assert!(!portal_cs.contains("UpdateRepo"));
    assert!(!portal_cs.contains("Mở thư mục cấu hình"));
    assert!(!portal_cs.contains("Hòa nền phía sau icon (TAP)"));
    assert!(!portal_cs.contains("Chặn ảnh nền"));
    assert!(portal_cs.contains("ApplyWeatherOverrideSelection"));
    assert!(tray_cs.contains("ApplyWeatherOverrideSelection"));
    assert!(!tray_cs.contains("Chặn ảnh nền desktop"));

    let rust_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for rel in ["src/portal.rs", "src/portal_view.rs", "src/portal_win.rs", "src/i18n.rs", "assets/i18n.json"] {
        let text = std::fs::read_to_string(rust_root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        for banned in ["Mở thư mục cấu hình", "Hòa nền phía sau icon (TAP)", "Chặn ảnh nền", "Chặn ảnh nền desktop"] {
            assert!(!text.contains(banned), "{rel} reintroduced {banned}");
        }
    }
    let portal_rs = std::fs::read_to_string(rust_root.join("src/portal.rs")).unwrap();
    assert!(portal_rs.contains("apply_weather_override_selection"));
}

// ---------------- ModeTests.Fixed_modes_render ----------------

#[test]
fn fixed_modes_render() {
    let local = CivilTime::new(2026, 11, 27, 12, 0, 0);
    let live = snap(3, true, "Ho Chi Minh City", 27.0);
    let mut luma = Vec::new();
    for mode in ["day", "night"] {
        let mut cfg = AppConfig::fresh();
        cfg.time_mode = mode.into();
        cfg.region_mode = "hcmc".into();
        cfg.normalize();
        let mood = compose(&cfg, local, None, Some(&live), "live");
        let px = render_frames(&cfg, &mood, "hcmc", 1920, 48, 3, &[]);
        assert_frame(&px, 1920, 48);
        luma.push(mean_luma(&px));
    }
    assert!(luma[0] > luma[1], "day {} should be brighter than night {}", luma[0], luma[1]);
}
