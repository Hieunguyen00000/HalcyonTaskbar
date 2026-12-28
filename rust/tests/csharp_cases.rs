//! Assertions taken from the C# xUnit suite (the 1261 cases CI ran on
//! Windows for commit 8c3f02c's base workflow). Each table is the same input
//! the C# test used. Pixel-only WinForms checks are not repeated here.

use halcyon::color::Rgba;
use halcyon::config::{self, AppConfig};
use halcyon::hotkey::{self, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN};
use halcyon::i18n;
use halcyon::scene::{self, ComposeInput, DayPhase};
use halcyon::seasons;
use halcyon::time::CivilTime;
use std::path::Path;

fn temp(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("halcyon-case-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn config_corrupt_empty_aliases_and_clamps_match_csharp() {
    for bad in ["{ this is not json", "{\"fps\": \"fast\"}", "{\"hotkey\": 123}", "[1,2,3]", "{\"showTrain\": \"maybe\"}", "\u{0000}\u{0001}garbage"] {
        let dir = temp("bad");
        let path = dir.join("config.json");
        std::fs::write(&path, bad).unwrap();
        let (cfg, err) = config::load_path(&path);
        assert!(err.is_some(), "{bad}");
        assert_eq!(cfg.hotkey, "F8");
        assert_eq!(cfg.fps, 30);
        assert_eq!(cfg.config_version, 56);
        assert!(std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("config.json.corrupt-")));
        let (again, err2) = config::load_path(&path);
        assert!(err2.is_none());
        assert_eq!(again.hotkey, "F8");
        let _ = std::fs::remove_dir_all(&dir);
    }
    for empty in ["", "   ", "null", "{}"] {
        let dir = temp("empty");
        let path = dir.join("config.json");
        std::fs::write(&path, empty).unwrap();
        let (cfg, _) = config::load_path(&path);
        assert_eq!(cfg.hotkey, "F8");
        assert!((cfg.train_crossing_minutes - 2.0).abs() < 1e-4);
        assert!((cfg.day_cycle_minutes - 30.0).abs() < 1e-4);
        assert_eq!(cfg.region_mode, "auto");
        assert_eq!(cfg.weather_preview, "live");
        assert!(cfg.auto_update_enabled);
        assert_eq!(cfg.update_repo, config::OFFICIAL_UPDATE_REPO);
        let _ = std::fs::remove_dir_all(&dir);
    }
    let missing = temp("miss").join("nope.json");
    let (cfg, err) = config::load_path(&missing);
    assert!(err.is_none());
    assert_eq!(cfg.bar_count, 72);

    let dir = temp("cmt");
    let path = dir.join("config.json");
    std::fs::write(&path, "{\n // comment\n \"hotkey\": \"F9\",\n \"configVersion\": 51,\n}").unwrap();
    let (cfg, err) = config::load_path(&path);
    assert!(err.is_none());
    assert_eq!(cfg.hotkey, "F9");
    let _ = std::fs::remove_dir_all(&dir);

    for (input, expected) in [(-5.0, 0.25), (0.0, 0.25), (99999.0, 240.0), (f32::NAN, 2.0), (f32::INFINITY, 2.0), (3.0, 3.0)] {
        let mut c = AppConfig::fresh();
        c.train_crossing_minutes = input;
        c.normalize();
        assert!((c.train_crossing_minutes - expected).abs() < 1e-3, "{input}");
    }
    for (input, expected) in [(0.0, 30.0), (-1.0, 30.0), (0.1, 0.5), (100000.0, 10080.0), (f32::NAN, 30.0), (f32::INFINITY, 30.0), (f32::NEG_INFINITY, 30.0)] {
        let mut c = AppConfig::fresh();
        c.day_cycle_minutes = input;
        c.normalize();
        assert!((c.day_cycle_minutes - expected).abs() < 1e-3, "{input}");
    }
    let mut c = AppConfig::fresh();
    c.bar_count = 100000;
    c.fps = 1;
    c.opacity = 7.0;
    c.bar_opacity = -3.0;
    c.icon_safe_padding = -9;
    c.weather_refresh_minutes = 0;
    c.tap_timeout_seconds = 999.0;
    c.day_cycle_offset_hours = -3.0;
    c.backdrop_opacity = f32::NAN;
    c.intensity = 50.0;
    c.min_freq = 50000.0;
    c.max_freq = 10.0;
    c.normalize();
    assert_eq!(c.bar_count, 256);
    assert_eq!(c.fps, 15);
    assert!((c.opacity - 1.0).abs() < 1e-6);
    assert!((c.bar_opacity).abs() < 1e-6);
    assert_eq!(c.icon_safe_padding, 0);
    assert_eq!(c.weather_refresh_minutes, 5);
    assert!((c.tap_timeout_seconds - 8.0).abs() < 1e-4);
    assert!((c.day_cycle_offset_hours - 21.0).abs() < 1e-3);
    assert!((c.backdrop_opacity - 1.0).abs() < 1e-6);
    assert!((c.intensity - 2.0).abs() < 1e-6);
    assert!(c.max_freq > c.min_freq);
    assert!((0.0..=1.0).contains(&c.effective_opacity));
    let mut c = AppConfig::fresh();
    c.opacity = f32::NAN;
    c.normalize();
    assert!(c.opacity.is_finite() && c.effective_opacity.is_finite());

    for (input, expected) in [("tuyết rơi", "snow"), ("SNOW", "snow"), ("mưa", "rain"), ("đêm", "night"), ("hurricane", "live")] {
        let mut c = AppConfig::fresh();
        c.weather_preview = input.into();
        c.normalize();
        assert_eq!(c.weather_preview, expected);
    }
    for (input, expected) in [("saigon", "hcmc"), ("vung-tau", "baria-vungtau"), ("atlantis", "auto"), ("", "auto")] {
        let mut c = AppConfig::fresh();
        c.region_mode = input.into();
        c.normalize();
        assert_eq!(c.region_mode, expected);
    }
    for (input, expected) in [
        ("", "Hieunguyen00000/HalcyonTaskbar"),
        ("noslash", "Hieunguyen00000/HalcyonTaskbar"),
        ("a/b/c", "Hieunguyen00000/HalcyonTaskbar"),
        ("/me/fork/", "me/fork"),
        ("someone/fork", "someone/fork"),
        ("Hieunguyen00000/AudioTaskbar", "Hieunguyen00000/HalcyonTaskbar"),
        ("hieunguyen00000/audiotaskbar", "Hieunguyen00000/HalcyonTaskbar"),
        ("/Hieunguyen00000/AudioTaskbar/", "Hieunguyen00000/HalcyonTaskbar"),
    ] {
        let mut c = AppConfig::fresh();
        c.update_repo = input.into();
        c.normalize();
        assert_eq!(c.update_repo, expected, "{input}");
    }
    for (input, expected) in [
        ("ftp://example.com/latest.json", ""),
        ("not a url", ""),
        ("file:///C:/latest.json", ""),
        (" https://example.com/latest.json ", "https://example.com/latest.json"),
        ("http://127.0.0.1:8080/latest.json", "http://127.0.0.1:8080/latest.json"),
    ] {
        let mut c = AppConfig::fresh();
        c.update_feed_url = input.into();
        c.normalize();
        assert_eq!(c.update_feed_url, expected);
    }

    let dir = temp("mig");
    let path = dir.join("config.json");
    std::fs::write(&path, "{\"trainCrossingMinutes\": 25, \"configVersion\": 0}").unwrap();
    let (cfg, _) = config::load_path(&path);
    assert!((cfg.train_crossing_minutes - 2.0).abs() < 1e-3);
    assert_eq!(cfg.config_version, 56);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("\"configVersion\": 56"), "{saved}");
    std::fs::write(&path, "{\"trainCrossingMinutes\": 25, \"configVersion\": 51}").unwrap();
    let (cfg, _) = config::load_path(&path);
    assert!((cfg.train_crossing_minutes - 25.0).abs() < 1e-3);
    std::fs::write(&path, "{\"trainCrossingMinutes\": 5, \"configVersion\": 0}").unwrap();
    let (cfg, _) = config::load_path(&path);
    assert!((cfg.train_crossing_minutes - 5.0).abs() < 1e-3);

    let dir = temp("repo");
    let path = dir.join("config.json");
    std::fs::write(&path, "{\n  \"configVersion\": 56,\n  \"hotkey\": \"F9\",\n  \"updateRepo\": \"Hieunguyen00000/AudioTaskbar\"\n}\n").unwrap();
    let (cfg, err) = config::load_path(&path);
    assert!(err.is_none());
    assert_eq!(cfg.update_repo, config::OFFICIAL_UPDATE_REPO);
    assert_eq!(cfg.hotkey, "F9");
    let json = std::fs::read_to_string(&path).unwrap();
    assert!(json.contains("Hieunguyen00000/HalcyonTaskbar"));
    assert!(!json.contains("Hieunguyen00000/AudioTaskbar"));
    std::fs::write(&path, "{\n  \"configVersion\": 56,\n  \"updateRepo\": \"someone/fork\"\n}\n").unwrap();
    let (cfg, _) = config::load_path(&path);
    assert_eq!(cfg.update_repo, "someone/fork");
    let json = std::fs::read_to_string(&path).unwrap();
    assert!(json.contains("someone/fork"));
    assert!(!json.contains("Hieunguyen00000/HalcyonTaskbar"));

    let mut c = AppConfig::fresh();
    c.block_wallpaper = false;
    c.backdrop_opacity = 0.5;
    c.normalize();
    assert!(c.block_wallpaper && (c.backdrop_opacity - 1.0).abs() < 1e-6);
    let dir = temp("wall");
    let path = dir.join("config.json");
    std::fs::write(&path, "{\"configVersion\":51,\"blockWallpaper\":false,\"backdropOpacity\":0.5}").unwrap();
    let (cfg, _) = config::load_path(&path);
    assert!(cfg.block_wallpaper);
    assert!((cfg.backdrop_opacity - 1.0).abs() < 1e-6);
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("\"blockWallpaper\": true"), "{body}");

    let fb = Rgba::rgb(1, 2, 3);
    let c = Rgba::parse("#FF0000", fb);
    assert_eq!((c.r, c.g, c.b, c.a), (255, 0, 0, 255));
    let c = Rgba::parse("80FF0000", fb);
    assert_eq!((c.r, c.g, c.b, c.a), (255, 0, 0, 128));
    let c = Rgba::parse("zzz", fb);
    assert_eq!((c.r, c.g, c.b, c.a), (1, 2, 3, 255));
    let _ = Path::new(".");
}

#[test]
fn hotkeys_match_the_csharp_table() {
    let norep = MOD_NOREPEAT;
    let cases = [
        ("F8", 0x77u32, 0u32, "F8"),
        ("F9", 0x78, 0, "F9"),
        ("Ctrl+Alt+F8", 0x77, MOD_CONTROL | MOD_ALT, "Ctrl+Alt+F8"),
        ("Ctrl+Shift+F8", 0x77, MOD_CONTROL | MOD_SHIFT, "Ctrl+Shift+F8"),
        ("ctrl + alt + f9", 0x78, MOD_CONTROL | MOD_ALT, "Ctrl+Alt+F9"),
        ("Alt+Ctrl+F8", 0x77, MOD_CONTROL | MOD_ALT, "Ctrl+Alt+F8"),
        ("Control+Shift+A", 0x41, MOD_CONTROL | MOD_SHIFT, "Ctrl+Shift+A"),
        ("Win+Space", 0x20, MOD_WIN, "Win+Space"),
        ("F24", 0x87, 0, "F24"),
        ("Ctrl+1", 0x31, MOD_CONTROL, "Ctrl+1"),
    ];
    for (text, vk, mods, display) in cases {
        let hk = hotkey::try_parse(text).unwrap();
        assert_eq!(hk.vk, vk);
        assert_eq!(hk.modifiers, mods | norep);
        assert_eq!(hk.display, display);
    }
    for text in ["Ctrl+Foo", "Ctrl+Alt", "Shift", "F0", "F25", "F-1", "++", "Ctrl++", "Hyper+F8", "F8F9", "Ctrl+F99999999999999999999", "é"] {
        assert!(hotkey::try_parse(text).is_none(), "{text}");
    }
    for text in ["", "   "] {
        let hk = hotkey::try_parse(text).unwrap();
        assert_eq!(hk.vk, 0x77);
        assert_eq!(hk.display, "F8");
    }
    for p in ["F8", "F9", "Ctrl+Alt+F8", "Ctrl+Shift+F8"] {
        let hk = hotkey::try_parse(p).unwrap();
        assert_eq!(hk.display, p);
    }
    let alphabet = "+ FfCtrlAltShiftWin0123456789!@#$%^&*()é\t\n";
    let chars: Vec<char> = alphabet.chars().collect();
    let mut state = 42u64;
    for _ in 0..3000 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let len = (state % 24) as usize;
        let mut s = String::new();
        for i in 0..len {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            s.push(chars[(state as usize) % chars.len()]);
            let _ = i;
        }
        let _ = hotkey::try_parse(&s);
    }
}

#[test]
fn time_modes_cycles_and_starry_night_match_csharp() {
    for (input, expected) in [
        ("cycle", "cycle"), ("real", "real"), ("day", "day"), ("Cố định ban ngày", "day"), ("ngay", "day"),
        ("night", "night"), ("Cố định ban đêm", "night"), ("dem", "night"), ("clock", "real"), ("whatever", "cycle"),
    ] {
        let mut c = AppConfig::fresh();
        c.time_mode = input.into();
        c.normalize();
        assert_eq!(c.time_mode, expected);
    }
    let t = CivilTime::new(2026, 11, 27, 22, 0, 0);
    let mut day = AppConfig::fresh();
    day.time_mode = "day".into();
    day.normalize();
    for i in 0..200 {
        let h = scene::virtual_hour(&day, t.add_seconds(i as f64 * 13.7), None);
        assert!((scene::FIXED_DAY_FROM..=scene::FIXED_DAY_TO).contains(&h), "{h}");
        assert_eq!(scene::phase_at_hour(h), DayPhase::Day);
        let sun = scene::sun_arc_t(h);
        assert!((0.3..=0.6).contains(&sun), "{sun}");
    }
    let mut night = AppConfig::fresh();
    night.time_mode = "night".into();
    night.normalize();
    for i in 0..200 {
        let h = scene::virtual_hour(&night, t.add_seconds(i as f64 * 13.7), None);
        assert!(h >= scene::FIXED_NIGHT_FROM && h < 24.0);
        assert_eq!(scene::phase_at_hour(h), DayPhase::Night);
        let moon = scene::moon_arc_t(h);
        assert!((0.4..=0.55).contains(&moon), "{moon}");
    }
    for minutes in [0.5f32, 1.0, 15.0, 30.0, 45.5, 90.0, 1440.0, 10080.0] {
        let mut c = AppConfig::fresh();
        c.time_mode = "cycle".into();
        c.day_cycle_minutes = minutes;
        c.normalize();
        assert!((c.day_cycle_minutes - minutes).abs() < 1e-3);
        assert!((scene::cycle_period_seconds(&c) - minutes as f64 * 60.0).abs() < 1e-2);
        let t0 = CivilTime::new(2026, 11, 27, 8, 0, 0);
        let h0 = scene::virtual_hour(&c, t0, None);
        let h1 = scene::virtual_hour(&c, t0.add_minutes(minutes as f64), None);
        let mut dh = (h1 - h0).abs();
        dh = dh.min(24.0 - dh);
        assert!(dh < 0.02, "{minutes}: {h0} -> {h1}");
    }
    let t0 = CivilTime::new(2026, 11, 27, 8, 0, 0);
    let speed = |m: f32| {
        let mut c = AppConfig::fresh();
        c.time_mode = "cycle".into();
        c.day_cycle_minutes = m;
        c.normalize();
        let a = scene::virtual_hour(&c, t0, None);
        let b = scene::virtual_hour(&c, t0.add_seconds(10.0), None);
        ((b - a) % 24.0 + 24.0) % 24.0
    };
    assert!(speed(15.0) > speed(30.0) && speed(30.0) > speed(90.0) && speed(90.0) > speed(1440.0));
    assert_eq!(scene::cycle_label(30.0), "30 phút");
    assert_eq!(scene::cycle_label(60.0), "60 phút");
    assert_eq!(scene::cycle_label(1.5), "1.5 phút");
    assert_eq!(scene::cycle_label(0.5), "30 giây");
    assert_eq!(scene::cycle_label(1440.0), "1440 phút");

    for prior in ["cycle", "real", "day", "night"] {
        let mut c = AppConfig::fresh();
        c.time_mode = prior.into();
        c.day_cycle_minutes = 45.0;
        c.normalize();
        let changed = c.apply_weather_override_selection("night");
        assert_eq!(c.weather_preview, "night");
        assert_eq!(c.time_mode, "night");
        assert_eq!(changed, prior != "night");
        assert!((c.day_cycle_minutes - 45.0).abs() < 1e-3);
        let preview = c.weather_preview.clone();
        let mood = scene::compose(ComposeInput {
            cfg: &c,
            local: CivilTime::new(2026, 11, 27, 12, 7, 0),
            hour_override: None,
            live: None,
            season: seasons::SeasonId::Summer,
            weather_preview: &preview,
        });
        assert!(mood.stars_k > 0.5 && mood.day_k < 0.1);
    }
    for weather in ["live", "sunny", "cloudy", "rain", "storm", "snow", "garbage"] {
        let mut c = AppConfig::fresh();
        c.time_mode = "day".into();
        c.normalize();
        let changed = c.apply_weather_override_selection(weather);
        assert!(!changed);
        assert_eq!(c.time_mode, "day");
        assert_ne!(c.weather_preview, "night");
    }
}

#[test]
fn every_ui_string_exists_in_four_languages_and_the_product_name_stays() {
    assert_eq!(i18n::APP_NAME, "Halcyon Taskbar");
    assert!(i18n::key_count() >= 150);
    let keys: Vec<String> = {
        let raw: serde_json::Value = serde_json::from_str(include_str!("../assets/i18n.json")).unwrap();
        raw.as_object().unwrap().keys().cloned().collect()
    };
    for lang in ["vi", "en", "ja", "zh-Hans"] {
        i18n::set(lang);
        for key in &keys {
            let s = i18n::key_in(lang, key);
            assert!(!s.is_empty() && s != *key, "{lang} {key}");
        }
        assert_eq!(halcyon::tray::top_level(false)[0].text, i18n::text("TrayOpen"));
        assert!(halcyon::tray::top_level(true).iter().all(|e| e.id != "update"));
    }
    i18n::set("vi");
}

#[test]
fn tray_contrast_holds_over_black_and_white_scenes() {
    use halcyon::tray::{self, TrayAid};
    for under in [Rgba::rgb(0, 0, 0), Rgba::rgb(255, 255, 255), Rgba::rgb(20, 80, 40), Rgba::rgb(240, 200, 80)] {
        for aid in [TrayAid::LightPlate, TrayAid::DarkPlate] {
            let plate = tray::plate_color(aid);
            let blended = Rgba::over(plate, under);
            let ratio = Rgba::contrast_ratio(blended, tray::glyph_color(aid));
            assert!(ratio >= tray::MIN_CONTRAST, "contrast {ratio}");
        }
    }
    assert!(!tray::wants_white_tray("plate", true));
    assert_eq!(tray::decide("off", true, true), TrayAid::None);
}

fn rss_kb() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/self/status") else { return 0 };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest.split_whitespace().next().unwrap_or("0").parse().unwrap_or(0);
        }
    }
    0
}

#[test]
fn long_simulated_run_does_not_grow_rss_without_bound() {
    let before = rss_kb();
    let (cfg, mood) = {
        let mut c = AppConfig::fresh();
        c.weather_preview = "rain".into();
        c.normalize();
        let local = CivilTime::new(2026, 6, 15, 18, 0, 0);
        let m = scene::compose(ComposeInput {
            cfg: &c,
            local,
            hour_override: Some(18.0),
            live: None,
            season: seasons::SeasonId::Autumn,
            weather_preview: "rain",
        });
        (c, m)
    };
    let mut d = halcyon::render::Diorama::new();
    let bar = halcyon::layout::Rect::new(0, 0, 960, 48);
    for i in 0..400 {
        d.render(&cfg, &mood, "tokyo", i as f64 * 0.05, 960, 48, &[], bar);
    }
    let warmed = rss_kb();
    for i in 400..4000 {
        let hidden = i % 800 > 700;
        if hidden {
            d.release_static();
        } else {
            d.render(&cfg, &mood, "tokyo", i as f64 * 0.05, 960, 48, &[], bar);
        }
    }
    for n in 0..100 {
        let dir = std::env::temp_dir().join(format!("halcyon-rss-{n}"));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        std::fs::write(&path, "{\"configVersion\":56,\"hotkey\":\"F8\"}").unwrap();
        let _ = config::load_path(&path);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = halcyon::portal_view::PortalView::open(halcyon::portal::Portal::open(AppConfig::fresh()), 400, 144);
    }
    let after = rss_kb();
    let growth = after.saturating_sub(before);
    let after_warmup = after.saturating_sub(warmed);
    assert!(growth < 32_000, "RSS grew {growth} KiB ({before} -> {after}); buffers {}", d.buffer_allocs);
    assert!(after_warmup < 8_000, "RSS kept growing after warmup by {after_warmup} KiB");
    assert!(d.buffer_allocs <= 3);
}
