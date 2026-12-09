//! Row-level assertions taken from the v5.5.0 C# suite (portable `dotnet test`).
//! Each test names the C# class it follows. WinForms pixel measurement is not
//! repeated here: those cases need a Windows Forms window and installed fonts.

use halcyon::color::Rgba;
use halcyon::config::{self, AppConfig};
use halcyon::effects;
use halcyon::i18n;
use halcyon::layout::{self, LayoutSnapshot, OverlayRetention, Rect};
use halcyon::lightning;
use halcyon::portal_view;
use halcyon::regions;
use halcyon::safety::{self, SacTapDecision, TapAttachDecision};
use halcyon::scene::{self, ComposeInput};
use halcyon::seasons::{self, SeasonId};
use halcyon::sounds;
use halcyon::store;
use halcyon::time::CivilTime;

fn mood(weather: &str, hour: f32, season: &str) -> scene::SceneMood {
    let mut cfg = AppConfig::fresh();
    cfg.weather_preview = weather.into();
    cfg.season = season.into();
    cfg.time_mode = "real".into();
    cfg.normalize();
    let season_id = seasons::parse(&cfg.season);
    let preview = cfg.weather_preview.clone();
    scene::compose(ComposeInput {
        cfg: &cfg,
        local: CivilTime::new(2026, 6, 15, hour as u32, 0, 0),
        hour_override: Some(hour),
        live: None,
        season: season_id,
        weather_preview: &preview,
    })
}

fn snap(bounds: Rect, source: &str, uia: i32, tray: Rect, items: Vec<Rect>) -> LayoutSnapshot {
    LayoutSnapshot {
        bounds,
        items,
        task_area: Rect::new(452, 1032, 1017, 48),
        tray_area: tray,
        source: source.into(),
        uia_count: uia,
    }
}

#[test]
fn tap_attach_and_crash_loop_match_csharp() {
    let rows = [
        (true, true, false, TapAttachDecision::Reuse),
        (true, false, false, TapAttachDecision::Reuse),
        (true, true, true, TapAttachDecision::Reuse),
        (true, false, true, TapAttachDecision::Reuse),
        (false, false, true, TapAttachDecision::RefuseLegacy),
        (false, true, true, TapAttachDecision::Inject),
        (false, true, false, TapAttachDecision::Inject),
        (false, false, false, TapAttachDecision::Inject),
    ];
    for (alive, loaded, module, expect) in rows {
        assert_eq!(safety::tap_attach_decision(alive, loaded, module), expect);
    }
    for loaded in [false, true] {
        for module in [false, true] {
            assert_eq!(safety::tap_attach_decision(true, loaded, module), TapAttachDecision::Reuse);
        }
    }
    let t0 = CivilTime::new(2026, 11, 27, 15, 0, 0);
    let mut b = safety::CrashLoopBreaker::new();
    b.record_attach(t0);
    assert!(!b.on_explorer_exited(t0.add_seconds(30.0)));
    assert!(!b.tripped && b.allows_attach());
    let mut b = safety::CrashLoopBreaker::new();
    b.record_attach(t0);
    assert!(!b.on_explorer_exited(t0.add_seconds(20.0)));
    assert!(b.on_explorer_exited(t0.add_seconds(40.0)));
    assert!(b.tripped && !b.allows_attach());
    assert!(b.reason.as_deref().unwrap_or("").len() > 0);
    for seconds in [90.0, 91.0, 3600.0, -5.0] {
        let mut b = safety::CrashLoopBreaker::new();
        b.record_attach(t0);
        assert!(!b.on_explorer_exited(t0.add_seconds(seconds)));
        assert!(b.allows_attach());
    }
    let mut bare = safety::CrashLoopBreaker::new();
    assert!(!bare.on_explorer_exited(t0));
    assert!(bare.allows_attach());
    let mut stuck = safety::CrashLoopBreaker::new();
    stuck.record_attach(t0);
    stuck.on_explorer_exited(t0.add_seconds(10.0));
    stuck.on_explorer_exited(t0.add_seconds(20.0));
    stuck.record_attach(t0.add_seconds(600.0));
    stuck.on_explorer_exited(t0.add_seconds(1800.0));
    assert!(stuck.tripped && !stuck.allows_attach());
    assert!((safety::CrashLoopBreaker::WINDOW_SECS - 90.0).abs() < f64::EPSILON);
    assert_eq!(safety::CrashLoopBreaker::EXITS_TO_TRIP, 2);
}

#[test]
fn taskbar_geometry_matches_personalize_cases() {
    let monitor = Rect::new(0, 0, 1920, 1080);
    assert!(!layout::is_vertical(Rect::new(0, 1032, 1920, 48)));
    assert!(!layout::is_vertical(Rect::new(0, 0, 1920, 48)));
    assert!(layout::is_vertical(Rect::new(0, 0, 48, 1080)));
    assert!(layout::is_vertical(Rect::new(1872, 0, 48, 1080)));
    assert_eq!(layout::thickness(Rect::new(0, 1032, 1920, 48)), 48);
    assert_eq!(layout::thickness(Rect::new(0, 0, 48, 1080)), 48);
    assert_eq!(layout::length(Rect::new(0, 0, 48, 1080)), 1080);
    assert!(!layout::is_usable(Rect::empty()));
    assert!(!layout::is_usable(Rect::new(0, 0, 0, 0)));
    assert!(!layout::is_usable(Rect::new(2, 1032, 148, 4)));
    assert!(layout::is_usable(Rect::new(0, 1032, 1920, 32)));
    assert!(layout::is_usable(Rect::new(0, 0, 48, 1080)));
    assert!(layout::is_usable(Rect::new(0, 0, 1920, 48)));
    assert!(layout::is_usable(Rect::new(0, 1048, 1920, 32)));
    assert!(layout::is_auto_hidden(Rect::new(0, 1078, 1920, 2), monitor));
    assert!(layout::is_auto_hidden(Rect::new(0, 1078, 1920, 48), monitor));
    assert!(!layout::is_auto_hidden(Rect::new(0, 1032, 1920, 48), monitor));
    assert!(!layout::is_auto_hidden(Rect::new(0, 0, 1920, 48), monitor));
    assert!(!layout::is_auto_hidden(Rect::new(0, 0, 48, 1080), monitor));
    assert!(!layout::is_auto_hidden(Rect::new(1872, 0, 48, 1080), monitor));
    assert!(layout::is_auto_hidden(Rect::new(-46, 0, 48, 1080), monitor));
    assert_eq!(layout::along_span(Rect::new(0, 200, 48, 40), Rect::new(0, 0, 48, 1080)), (200, 240));
    assert_eq!(layout::along_span(Rect::new(430, 1032, 48, 48), Rect::new(0, 1032, 1920, 48)), (430, 478));
    assert!(layout::is_left_side(Rect::new(0, 0, 48, 1080), monitor));
    assert!(!layout::is_left_side(Rect::new(1872, 0, 48, 1080), monitor));
    let secondary = Rect::new(-1920, 0, 1920, 1080);
    assert!(layout::is_left_side(Rect::new(-1920, 0, 48, 1080), secondary));
    assert!(!layout::is_left_side(Rect::new(-48, 0, 48, 1080), secondary));
    let vbar = Rect::new(0, 0, 48, 1080);
    let spans = layout::free_spans(&[Rect::new(0, 0, 48, 80), Rect::new(0, 200, 48, 80)], vbar, 1080, 4, 8);
    assert!(spans.iter().any(|s| *s == (84, 196)));
    assert!(!spans.iter().any(|s| s.0 < 80 && s.1 > 0 && s.0 < 84));
    let h = Rect::new(0, 1032, 1920, 48);
    let hf = layout::fallback_conservative_cutout(h);
    assert_eq!(hf.x - h.x, 144);
    assert_eq!(hf.right(), h.right());
    let v = Rect::new(0, 0, 48, 1080);
    let vf = layout::fallback_conservative_cutout(v);
    assert_eq!(vf.x, v.x);
    assert_eq!(vf.right(), v.right());
    assert!(vf.y - v.y >= 8);
    assert_eq!(vf.bottom(), v.bottom());
    assert_eq!(layout::decide_overlay_retention(false, true), OverlayRetention::Park);
    assert_eq!(layout::decide_overlay_retention(true, true), OverlayRetention::Keep);
    assert_eq!(layout::decide_overlay_retention(false, false), OverlayRetention::Dispose);
}

#[test]
fn start_menu_hold_matches_csharp() {
    let bar = Rect::new(0, 1032, 1920, 48);
    let tray = Rect::new(1706, 1032, 214, 48);
    let good = snap(bar, "uia(27)+legacy(2)", 27, tray, vec![Rect::new(0, 1032, 48, 48), Rect::new(452, 1032, 1017, 48), tray]);
    let fallback = snap(bar, "fallback-conservative(legacy=1)", 0, Rect::empty(), vec![Rect::new(0, 1032, 48, 48)]);
    assert!(layout::is_reliable(&good));
    assert!(!layout::is_reliable(&fallback));
    let hidden = snap(bar, "autohidden", 0, Rect::empty(), vec![]);
    assert!(!layout::is_reliable(&hidden));
    assert!(layout::should_retain(Some(&good), Some(&fallback)));
    assert!(!layout::should_retain(None, Some(&fallback)));
    let mut next = good.clone();
    next.uia_count = 28;
    next.source = "uia(28)+legacy(2)".into();
    next.items.push(Rect::new(200, 1032, 48, 48));
    assert!(!layout::should_retain(Some(&good), Some(&next)));
    let mut moved = fallback.clone();
    moved.bounds = Rect::new(0, 1032, 2560, 48);
    assert!(!layout::should_retain(Some(&good), Some(&moved)));
    let mut partial = good.clone();
    partial.source = "uia(8)+legacy(1)".into();
    partial.uia_count = 8;
    partial.tray_area = Rect::empty();
    partial.items = vec![Rect::new(0, 1032, 48, 48)];
    assert!(layout::should_retain(Some(&good), Some(&partial)));
    let mut slight = good.clone();
    slight.uia_count = 24;
    slight.source = "uia(24)+legacy(2)".into();
    assert!(!layout::should_retain(Some(&good), Some(&slight)));
    assert!(!layout::should_retain(Some(&fallback), Some(&fallback)));
    assert!(!layout::should_retain(Some(&good), Some(&hidden)));
    let good_spans = layout::free_spans(
        &[Rect::new(452, 1032, 1017, 48), Rect::new(1706, 1032, 214, 48)],
        bar,
        1920,
        10,
        1,
    );
    let fb_spans = layout::free_spans(&[Rect::new(144, 1032, 1920 - 144, 48)], bar, 1920, 10, 1);
    assert_ne!(good_spans, fb_spans);
    let fb_free: i32 = fb_spans.iter().map(|s| s.1 - s.0).sum();
    assert!(fb_free < (1920.0 * 0.08) as i32, "fallback free {fb_free}");
    assert!(!layout::should_expand_collapsed_spans("fallback-conservative(legacy=1)", fb_free as f32, 1920.0));
    assert!(layout::should_expand_collapsed_spans("uia(28)+legacy(2)", fb_free as f32, 1920.0));
    assert!(layout::should_keep_existing_overlay_layout("fallback-conservative(legacy=1)", true));
    assert!(!layout::should_keep_existing_overlay_layout("fallback-conservative(legacy=1)", false));
    assert!(!layout::should_keep_existing_overlay_layout("uia(28)+legacy(2)", true));
    assert!(!layout::should_keep_existing_overlay_layout("autohidden", true));
}

#[test]
fn sound_mix_and_schema_56_match_csharp() {
    for region in regions::ALL {
        for weather in ["sunny", "rain", "storm", "snow", "cloudy"] {
            for hour in [3.0, 12.0, 21.0] {
                for season in [SeasonId::Spring, SeasonId::Summer, SeasonId::Autumn, SeasonId::Winter] {
                    let p = sounds::preset(region, &mood(weather, hour, season.id()), season);
                    assert_eq!(p.len(), effects::IDS.len());
                    for id in effects::IDS {
                        let v = p[id];
                        assert!((0..=100).contains(&v), "{id}={v}");
                    }
                }
            }
        }
    }
    let calm = sounds::preset(regions::get("hanoi"), &mood("sunny", 14.0, "summer"), SeasonId::Summer);
    let storm = sounds::preset(regions::get("hanoi"), &mood("storm", 14.0, "summer"), SeasonId::Summer);
    assert!(storm["rain"] > calm["rain"]);
    assert!(storm["thunder"] > calm["thunder"]);
    assert!(storm["wind"] > calm["wind"]);
    assert!(storm["birds"] < calm["birds"]);
    let day = sounds::preset(regions::get("default"), &mood("sunny", 13.0, "summer"), SeasonId::Summer);
    let night = sounds::preset(regions::get("default"), &mood("sunny", 23.0, "summer"), SeasonId::Summer);
    assert!(night["insects"] > day["insects"]);
    assert!(night["birds"] < day["birds"]);
    assert!(night["traffic"] < day["traffic"]);
    let winter_night = sounds::preset(regions::get("default"), &mood("sunny", 23.0, "winter"), SeasonId::Winter);
    assert!(winter_night["insects"] < night["insects"]);
    let noon = mood("sunny", 11.0, "summer");
    let coast = sounds::preset(regions::get("baria-vungtau"), &noon, SeasonId::Summer);
    let inland = sounds::preset(regions::get("hanoi"), &noon, SeasonId::Summer);
    assert!(coast["waves"] >= inland["waves"] + 20);
    let city = sounds::preset(regions::get("newyork"), &noon, SeasonId::Summer);
    let country = sounds::preset(regions::get("default"), &noon, SeasonId::Summer);
    assert!(city["traffic"] >= country["traffic"] + 15);
    assert!(city["horns"] > country["horns"]);

    let mut cfg = AppConfig::fresh();
    cfg.sound_master_volume = 37;
    cfg.normalize();
    assert!(cfg.sound_auto_mix);
    let preset = sounds::preset(regions::get("hanoi"), &mood("storm", 14.0, "summer"), SeasonId::Summer);
    assert_eq!(sounds::effective(&cfg, Some(&preset)), preset);
    sounds::set_manual(&mut cfg, "rain", 12);
    let eff = sounds::effective(&cfg, Some(&preset));
    assert_eq!(eff["rain"], 12);
    assert_eq!(eff["thunder"], preset["thunder"]);
    let calm_p = sounds::preset(regions::get("hanoi"), &mood("sunny", 14.0, "summer"), SeasonId::Summer);
    assert_eq!(sounds::effective(&cfg, Some(&calm_p))["rain"], 12);
    assert_eq!(sounds::effective(&cfg, Some(&calm_p))["thunder"], calm_p["thunder"]);
    sounds::set_auto_mix(&mut cfg, false, Some(&calm_p));
    assert_eq!(sounds::effective(&cfg, Some(&preset)), sounds::effective(&cfg, Some(&calm_p)));
    assert_eq!(cfg.sound_volumes["birds"], calm_p["birds"]);
    sounds::reset_to_scene(&mut cfg);
    assert_eq!(sounds::effective(&cfg, Some(&calm_p)), calm_p);
    assert_eq!(cfg.sound_master_volume, 37);

    let dir = std::env::temp_dir().join(format!("halcyon-v56-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cases = [
        (0, "", ""),
        (0, r#", "soundVolumes": { "rain": 0, "thunder": 40 }"#, "thunder"),
        (65, r#", "soundVolumes": { "rain": 0, "thunder": 0 }"#, "*"),
    ];
    for (master, vols, expect) in cases {
        let path = dir.join(format!("c{master}.json"));
        std::fs::write(&path, format!(r#"{{ "configVersion": 55, "soundMasterVolume": {master}{vols} }}"#)).unwrap();
        let (c, err) = config::load_path(&path);
        assert!(err.is_none(), "{err:?}");
        assert_eq!(c.config_version, 56);
        assert_eq!(c.sound_master_volume, master);
        assert!(c.sound_auto_mix);
        if expect == "*" {
            let mut got = c.sound_manual.clone();
            got.sort();
            let mut all: Vec<_> = effects::IDS.iter().map(|s| s.to_string()).collect();
            all.sort();
            assert_eq!(got, all);
        } else if expect.is_empty() {
            assert!(c.sound_manual.is_empty());
        } else {
            assert_eq!(c.sound_manual, vec![expect.to_string()]);
        }
        let (again, _) = config::load_path(&path);
        let mut a = again.sound_manual.clone();
        let mut b = c.sound_manual.clone();
        a.sort();
        b.sort();
        assert_eq!(a, b);
        assert_eq!(again.sound_master_volume, master);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lightning_delay_is_monotonic_with_distance() {
    assert!((0.0..=0.1).contains(&lightning::thunder_delay_for(0.0)));
    assert!((0.0..=0.3).contains(&lightning::thunder_delay_for(0.1)));
    assert!((2.5..=3.0).contains(&lightning::thunder_delay_for(1.0)));
    let mut pd = -1.0;
    let mut pg = 2.0;
    let mut pc = 1.0e9;
    let mut pf = 2.0;
    let mut d = 0.0;
    while d <= 1.0001 {
        let delay = lightning::thunder_delay_for(d);
        let gain = lightning::thunder_gain_for(d);
        let cut = lightning::thunder_cutoff_for(d);
        let flash = lightning::flash_power_for(d);
        assert!(delay > pd, "delay {delay} at {d}");
        assert!(gain < pg);
        assert!(cut < pc);
        assert!(flash < pf);
        pd = delay;
        pg = gain;
        pc = cut;
        pf = flash;
        d += 0.05;
    }
    assert!(lightning::thunder_gain_for(1.0) > 0.2);
    assert!(lightning::thunder_cutoff_for(1.0) >= 1000.0);
    let mut s = lightning::LightningSchedule::new(7);
    for i in 0..600 {
        s.advance(100.0 + i as f64 * 0.1, false);
    }
    assert_eq!(s.len(), 0);
}

#[test]
fn sac_and_store_identity_and_tap_event_names_match() {
    let sac = [
        (false, Some(false), SacTapDecision::Proceed),
        (false, Some(true), SacTapDecision::Proceed),
        (false, None, SacTapDecision::Proceed),
        (true, Some(false), SacTapDecision::SkipUnsigned),
        (true, Some(true), SacTapDecision::TrySigned),
        (true, None, SacTapDecision::TrySigned),
    ];
    for (on, signed, expect) in sac {
        assert_eq!(safety::sac_decision(on, signed), expect);
    }
    assert_eq!(safety::sac_decision(true, Some(false)), SacTapDecision::SkipUnsigned);
    for (hr, expect) in [
        (0x80070241u32 as i32, true),
        (577, true),
        (0x80070005u32 as i32, true),
        (5, true),
        (0x800B0100u32 as i32, true),
        (0x800B0109u32 as i32, true),
        (0x80004005u32 as i32, false),
        (0, false),
        (1, false),
    ] {
        assert_eq!(safety::is_integrity_or_trust_failure(hr), expect, "{hr:#x}");
    }
    for (loaded, exact, expect) in [(false, false, false), (true, true, false), (true, false, true), (false, true, false)] {
        assert_eq!(safety::needs_explorer_restart_for_exact_restore(loaded, exact), expect);
    }
    let cpp = include_str!("../../src/TaskbarTap/TaskbarTap.cpp");
    for name in [
        safety::tap_events::HOST_LEASE,
        safety::tap_events::EXACT_RESTORE,
        safety::tap_events::RESTORE,
        safety::tap_events::APPLY,
        safety::tap_events::ALIVE3,
        safety::tap_events::LOADED3,
        safety::tap_events::TRAY_WHITE2,
    ] {
        let escaped = name.replace('\\', "\\\\");
        assert!(cpp.contains(&format!("L\"{escaped}\"")), "{name} missing from TaskbarTap.cpp");
    }
    assert_eq!(store::PACKAGE_NAME, "HubertNguyen.AudioTaskbar");
    assert_eq!(store::PACKAGE_FAMILY_NAME, "HubertNguyen.AudioTaskbar_z52jp6qfzprfp");
    assert_eq!(store::STORE_ID, "9PMQLC03S8Z6");
    assert_eq!(store::PUBLISHER, "CN=826CBF8C-383C-4259-B039-4075F5205C32");
    assert_eq!(store::STARTUP_TASK_ID, "AudioTaskbarStartup");
    assert_eq!(store::DISPLAY_NAME, "Halcyon Taskbar");
    assert!(!store::uses_store_updates(false));
    assert!(store::uses_store_updates(true));
}

#[test]
fn dpi_scale_is_from_96_and_every_string_fits_its_row() {
    for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
        let dpi = (96.0_f32 * scale).round() as i32;
        for logical in [12, 13, 28, 80, 230] {
            let once = portal_view::px(logical, dpi);
            let from_base = ((logical as f32) * scale).round() as i32;
            assert_eq!(once, from_base, "scale {scale} logical {logical}");
        }
        let bar = portal_view::scrollbar_width(dpi);
        assert_eq!(bar, portal_view::px(12, dpi).max(8));
        assert!(bar >= 8);
    }
    let at_150 = portal_view::px(230, (96.0_f32 * 1.5).round() as i32);
    let _at_200 = portal_view::px(230, (96.0_f32 * 2.0).round() as i32);
    let back = portal_view::px(230, (96.0_f32 * 1.5).round() as i32);
    assert_eq!(at_150, back);
    assert!(portal_view::px(230, 96) < at_150);
    let table: serde_json::Value = serde_json::from_str(include_str!("../assets/i18n.json")).unwrap();
    let obj = table.as_object().unwrap();
    for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
        let dpi = (96.0_f32 * scale).round() as i32;
        let font = portal_view::px(13, dpi).max(12);
        for (key, row) in obj {
            for text in row.as_array().unwrap() {
                let text = text.as_str().unwrap();
                if text.is_empty() {
                    continue;
                }
                let width = portal_view::row_width_for(text, dpi);
                assert!(portal_view::text_fits(text, width, font), "{key} @ {scale}");
            }
        }
    }
    let cjk = portal_view::text_width_px("設定", portal_view::px(13, 96));
    let ascii = portal_view::text_width_px("ok", portal_view::px(13, 96));
    assert!(cjk > ascii);
    let bar = portal_view::dark_scrollbar();
    assert_eq!((bar.track.r, bar.track.g, bar.track.b), (32, 33, 38));
    assert!(Rgba::contrast_ratio(bar.idle, bar.track) >= 1.2);
    let _ = i18n::APP_NAME;
}

fn repo(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn png_size(rel: &str) -> (u32, u32) {
    let bytes = std::fs::read(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10], "{rel} is not a PNG");
    assert_eq!(&bytes[12..16], b"IHDR");
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    (w, h)
}

#[test]
fn store_manifest_assets_and_restore_strings_match_csharp() {
    let manifest = std::fs::read_to_string(repo("packaging/msix/AppxManifest.xml")).unwrap();
    for needle in [
        "HubertNguyen.AudioTaskbar",
        "CN=826CBF8C-383C-4259-B039-4075F5205C32",
        "Version=\"5.5.0.0\"",
        "ProcessorArchitecture=\"x64\"",
        "Hubert Nguyen",
        "Halcyon Taskbar",
        "Windows.Desktop",
        "MinVersion=\"10.0.22000.0\"",
        "MaxVersionTested=\"10.0.26100.0\"",
        "Executable=\"AudioTaskbar.exe\"",
        "TrustLevel=\"mediumIL\"",
        "RuntimeBehavior=\"packagedClassicApp\"",
        "Name=\"runFullTrust\"",
        "TaskId=\"AudioTaskbarStartup\"",
        "Enabled=\"false\"",
    ] {
        assert!(manifest.contains(needle), "manifest missing {needle}");
    }
    let csproj = std::fs::read_to_string(repo("src/AudioTaskbar.csproj")).unwrap();
    assert!(csproj.contains("<Version>5.5.0</Version>"));
    let privacy = std::fs::read_to_string(repo("PRIVACY.md")).unwrap();
    assert!(privacy.contains("Microsoft Store"));
    assert!(privacy.contains("does **not** contact GitHub"));
    assert!(privacy.contains("exclusively through the Microsoft Store"));
    assert!(repo("scripts/build-msix.ps1").is_file());
    for (name, w, h) in [
        ("packaging/msix/Assets/StoreLogo.png", 50, 50),
        ("packaging/msix/Assets/StoreLogo.scale-200.png", 100, 100),
        ("packaging/msix/Assets/Square44x44Logo.png", 44, 44),
        ("packaging/msix/Assets/Square44x44Logo.scale-200.png", 88, 88),
        ("packaging/msix/Assets/Square44x44Logo.targetsize-48.png", 48, 48),
        ("packaging/msix/Assets/Square150x150Logo.png", 150, 150),
        ("packaging/msix/Assets/Square150x150Logo.scale-200.png", 300, 300),
        ("packaging/msix/Assets/Wide310x150Logo.png", 310, 150),
        ("packaging/msix/StoreListing/StoreTile300x300.png", 300, 300),
    ] {
        assert_eq!(png_size(name), (w, h), "{name}");
    }
    assert_eq!(i18n::key_in("vi", "StoreUpdates"), "Cập nhật tự động qua Microsoft Store");
    let mut seen = std::collections::HashSet::new();
    for lang in i18n::IDS {
        let text = i18n::key_in(lang, "BalloonRestartExplorerOnce");
        assert!(!text.trim().is_empty());
        assert!(text.chars().count() <= 255, "{lang} balloon is {} chars", text.chars().count());
        assert!(seen.insert(text));
    }
    let cpp = include_str!("../../src/TaskbarTap/TaskbarTap.cpp");
    assert!(!cpp.contains("rec.originalWasNull = true"));
    assert!(cpp.contains("ReadProperty(r.element, L\"Opacity\""));
    assert!(cpp.contains("RestoreHandle"));
    assert!(cpp.contains("RestoreText"));
    assert!(!store::uses_store_updates(false));
}
