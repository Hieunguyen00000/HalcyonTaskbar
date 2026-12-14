//! Behaviour tests for the Rust port. They follow the v5.5.0 contracts
//! (transit, seasons, weather, config, layout, sound, tray, updater) and the
//! resource limits the long-running process has to keep.

use halcyon::config::{self, AppConfig, WEATHER_RANDOM};
use halcyon::cycles::{self, WeatherScheduler};
use halcyon::hotkey;
use halcyon::i18n;
use halcyon::layout::{self, LayoutSnapshot, Rect};
use halcyon::lifecycle::{HotkeyEffect, ShellSession};
use halcyon::portal_view::{self, PortalView, WheelResult, WheelTarget};
use halcyon::lightning::{self, LightningSchedule};
use halcyon::mixer::{self, AmbientMixer, DeviceEvent, DeviceGate, Tone};
use halcyon::pace::{self, PowerFlags, SurfaceSet};
use halcyon::portal::{CloseChoice, Portal};
use halcyon::regions::{self, RegionProfile};
use halcyon::render::Diorama;
use halcyon::safety::{self, EffectCommand, SacTapDecision, TapAttachDecision};
use halcyon::scene::{self, ComposeInput};
use halcyon::seasons::{self, SeasonCycler, SeasonId};
use halcyon::sounds;
use halcyon::store;
use halcyon::time::CivilTime;
use halcyon::transit::{self, PlanePhase, TrainPhase};
use halcyon::tray::{self, TrayAid};
use halcyon::updater::{self, SemVer};
use halcyon::weather::{self, WeatherCache};
use std::time::Instant;

fn scene_mood(weather: &str, hour: f32, season: &str) -> (AppConfig, scene::SceneMood) {
    let mut cfg = AppConfig::fresh();
    cfg.weather_preview = weather.into();
    cfg.season = season.into();
    cfg.time_mode = "real".into();
    cfg.normalize();
    let local = CivilTime::new(2026, 6, 15, hour as u32, 0, 0);
    let season_id = seasons::parse(&cfg.season);
    let preview = cfg.weather_preview.clone();
    let m = scene::compose(ComposeInput {
        cfg: &cfg,
        local,
        hour_override: Some(hour),
        live: None,
        season: season_id,
        weather_preview: &preview,
    });
    (cfg, m)
}

#[test]
fn train_plan_covers_one_period_and_the_v542_split() {
    let sum: f64 = transit::TRAIN_PLAN.iter().map(|(_, f)| *f).sum();
    assert!((sum - 1.0).abs() < 1e-9);
    let order: Vec<_> = transit::TRAIN_PLAN.iter().map(|(p, _)| *p).collect();
    assert_eq!(order, vec![TrainPhase::Away, TrainPhase::Approach, TrainPhase::Alight, TrainPhase::Board, TrainPhase::Depart]);
    let frac = |ph: TrainPhase| transit::TRAIN_PLAN.iter().find(|(p, _)| *p == ph).unwrap().1;
    assert!((frac(TrainPhase::Approach) - 0.42).abs() < 1e-9);
    assert!((frac(TrainPhase::Depart) - 0.42).abs() < 1e-9);
    assert!((frac(TrainPhase::Alight) + frac(TrainPhase::Board) - 0.12).abs() < 1e-9);
    let period = 120.0;
    let stop = transit::train_evaluate(transit::train_stop_start(), 1200.0, 141.0, 700.0);
    assert_eq!(stop.phase, TrainPhase::Alight);
    assert!(stop.visible && stop.speed == 0.0);
    let away = transit::train_evaluate(0.01, 1200.0, 141.0, 700.0);
    assert!(!away.visible);
    let _ = period;
}

#[test]
fn plane_stays_airborne_and_has_no_runway_phase() {
    let sum: f64 = transit::PLANE_PLAN.iter().map(|(_, f)| *f).sum();
    assert!((sum - 1.0).abs() < 1e-9);
    for p in [0.0, 0.25, 0.5, 0.75, 0.99] {
        let st = transit::plane_evaluate(p, 1200.0);
        if st.visible {
            assert!(st.alt >= transit::EDGE_ALT - 0.7, "alt {}", st.alt);
        }
        assert!(st.phase != PlanePhase::Climb || st.alt >= transit::EDGE_ALT - 0.01);
    }
    let climb = transit::plane_evaluate(0.21, 1200.0);
    assert_eq!(climb.phase, PlanePhase::Climb);
    assert!(climb.visible && climb.alt > transit::EDGE_ALT);
    let cruise = transit::plane_evaluate(0.55, 1200.0);
    assert_eq!(cruise.phase, PlanePhase::Cruise);
    assert!(cruise.alt > 20.0);
}

#[test]
fn real_season_follows_latitude_and_never_winters_the_tropics() {
    let at = |lat: f64, month: u32, expect: SeasonId| {
        assert_eq!(seasons::real_at(CivilTime::new(2027, month, 15, 12, 0, 0), lat), expect);
    };
    at(21.03, 1, SeasonId::Winter);
    at(21.03, 3, SeasonId::Spring);
    at(21.03, 6, SeasonId::Summer);
    at(21.03, 9, SeasonId::Autumn);
    at(48.86, 7, SeasonId::Summer);
    at(-33.87, 1, SeasonId::Summer);
    at(-33.87, 7, SeasonId::Winter);
    at(10.78, 1, SeasonId::Spring);
    at(10.78, 3, SeasonId::Summer);
    at(10.78, 8, SeasonId::Autumn);
    at(10.78, 12, SeasonId::Autumn);
    at(-6.2, 7, SeasonId::Spring);
    at(-6.2, 1, SeasonId::Summer);
    assert_eq!(seasons::normalize_mode("Tự đổi mùa"), "cycle");
    assert_eq!(seasons::normalize_mode("Thực tế"), "real");
    assert_eq!(seasons::normalize_mode("Mùa thu"), "autumn");
    assert_eq!(seasons::at(SeasonId::Spring, 10.0, 10.0), SeasonId::Summer);
    assert_eq!(seasons::at(SeasonId::Autumn, 100.0, f32::NAN), SeasonId::Autumn);
}

#[test]
fn season_cycle_restarts_when_the_period_changes() {
    let mut cfg = AppConfig::fresh();
    cfg.season = "cycle".into();
    cfg.season_cycle_minutes = 5.0;
    cfg.normalize();
    let mut cy = SeasonCycler::new();
    let jan = CivilTime::new(2027, 1, 15, 12, 0, 0);
    assert_eq!(cy.current(jan, &cfg.season, cfg.season_cycle_minutes, 48.86), SeasonId::Winter);
    assert_eq!(cy.current(jan.add_minutes(4.9), &cfg.season, cfg.season_cycle_minutes, 48.86), SeasonId::Winter);
    assert_eq!(cy.current(jan.add_minutes(5.1), &cfg.season, cfg.season_cycle_minutes, 48.86), SeasonId::Spring);
    cfg.season_cycle_minutes = 60.0;
    assert_eq!(cy.current(jan.add_minutes(21.0), &cfg.season, cfg.season_cycle_minutes, 48.86), SeasonId::Winter);
}

#[test]
fn random_weather_respects_the_season_and_the_wait() {
    assert!(cycles::pool(SeasonId::Winter).iter().any(|(id, _)| *id == "snow"));
    for s in seasons::ALL {
        assert_eq!(s == SeasonId::Winter, cycles::in_pool(s, "snow"));
    }
    let mut cfg = AppConfig::fresh();
    cfg.weather_preview = "rain".into();
    cfg.normalize();
    let mut s = WeatherScheduler::new(1);
    let t0 = CivilTime::new(2026, 11, 28, 12, 0, 0);
    assert!(s.current(t0, &cfg, SeasonId::Summer).is_none());
    cfg.weather_preview = WEATHER_RANDOM.into();
    cfg.weather_cycle_random_minutes = 5.5;
    cfg.normalize();
    s.current(t0, &cfg, SeasonId::Autumn);
    let first = s.next_change();
    assert!((first - t0.unix_seconds() - 5.5 * 60.0).abs() < 1.0);
    let mut prev = None;
    for i in 0..40 {
        let w = s.current(t0.add_minutes(i as f64 * 5.5 + 0.01), &cfg, SeasonId::Autumn);
        if let (Some(p), Some(n)) = (prev, w.as_deref()) {
            assert_ne!(p, n);
        }
        prev = w;
    }
    let mut snow = false;
    let mut winter = WeatherScheduler::new(11);
    cfg.weather_cycle_random_minutes = 0.5;
    cfg.normalize();
    for i in 0..80 {
        snow |= winter.current(t0.add_minutes(i as f64 * 0.6), &cfg, SeasonId::Winter).as_deref() == Some("snow");
    }
    assert!(snow);
    let mut spring = WeatherScheduler::new(11);
    for i in 0..80 {
        assert_ne!(spring.current(t0.add_minutes(i as f64 * 0.6), &cfg, SeasonId::Spring).as_deref(), Some("snow"));
    }
}

#[test]
fn config_example_and_migrations_match_v55() {
    let example = include_str!("../../config.example.json");
    let cfg = config::parse_config_str(example).expect("example");
    assert_eq!(cfg.language, "vi");
    assert_eq!(cfg.fps, 30);
    assert_eq!(cfg.update_repo, config::OFFICIAL_UPDATE_REPO);
    assert!(cfg.block_wallpaper);
    assert_eq!(cfg.backdrop_opacity, 1.0);
    assert_eq!(cfg.config_version, 56);
    assert!((cfg.weather_cycle_random_minutes - 12.5).abs() < 0.05);

    let old = r#"{ "configVersion": 0, "trainCrossingMinutes": 25, "updateRepo": "Hieunguyen00000/AudioTaskbar", "regionMode": "rome", "soundMasterVolume": 40 }"#;
    let cfg = config::parse_config_str(old).unwrap();
    assert!((cfg.train_crossing_minutes - 2.0).abs() < 0.01);
    assert_eq!(cfg.update_repo, config::OFFICIAL_UPDATE_REPO);
    assert_eq!(cfg.region_mode, "auto");
    assert_eq!(cfg.season, "summer");
    assert_eq!(cfg.sound_master_volume, 0);
    assert!(cfg.sound_volumes.values().all(|v| *v == 0));

    let mut night = AppConfig::fresh();
    night.apply_weather_override_selection("đêm sao");
    assert_eq!(night.weather_preview, "night");
    assert_eq!(night.time_mode, "night");
    night.apply_weather_override_selection("tuyet");
    assert_eq!(night.weather_preview, "snow");
    assert_eq!(night.season, "winter");
    night.apply_season_selection("summer");
    assert_eq!(night.weather_preview, "live");

    assert!(config::parse_config_str("{ not json").is_err());
    assert!(config::parse_config_str("{ \"fps\": \"fast\" }").is_err());
}

#[test]
fn hotkey_layout_hold_and_tray_contrast() {
    let hk = hotkey::try_parse("Ctrl+Alt+F8").unwrap();
    assert_eq!(hk.display, "Ctrl+Alt+F8");
    assert_eq!(hk.vk, 0x77);
    assert!(hotkey::try_parse("").unwrap().display == "F8");
    assert!(hotkey::try_parse("Ctrl+Nope").is_none());

    let bounds = Rect::new(0, 1000, 1920, 48);
    let icon = Rect::new(400, 1000, 48, 48);
    let vis = layout::column_visibility(&[icon], bounds, 1920, 2, 6);
    assert_eq!(vis[410], 0.0);
    assert!(vis[10] > 0.9);
    let spans = layout::free_spans(&[icon], bounds, 1920, 2, 8);
    assert!(spans.iter().all(|s| s.1 <= 400 || s.0 >= 448), "{spans:?}");

    let good = LayoutSnapshot {
        bounds,
        items: vec![icon],
        task_area: icon,
        tray_area: Rect::new(1700, 1000, 200, 48),
        source: "uia(12)+legacy(0)".into(),
        uia_count: 12,
    };
    let bad = LayoutSnapshot {
        bounds,
        items: vec![layout::fallback_conservative_cutout(bounds)],
        task_area: Rect::empty(),
        tray_area: Rect::empty(),
        source: "fallback-conservative(legacy=0)".into(),
        uia_count: 0,
    };
    assert!(layout::should_retain(Some(&good), Some(&bad)));
    assert!(layout::should_keep_existing_overlay_layout(&bad.source, true));
    assert!(!layout::should_expand_collapsed_spans(&bad.source, 10.0, 1920.0));
    assert_eq!(layout::decide_overlay_retention(false, true), layout::OverlayRetention::Park);
    assert_eq!(layout::decide_overlay_retention(false, false), layout::OverlayRetention::Dispose);

    assert!(tray::wants_white_tray("auto", true));
    assert!(!tray::wants_white_tray("auto", false));
    assert_eq!(tray::decide("plate", true, true), TrayAid::LightPlate);
    assert_eq!(tray::decide("auto", true, true), TrayAid::None);
    assert!(tray::needs_explorer_restart_for_white_tray(true, true, false));
    let plate = tray::plate_color(TrayAid::LightPlate);
    let ratio = halcyon::color::Rgba::contrast_ratio(halcyon::color::Rgba::over(plate, halcyon::color::Rgba::rgb(0, 0, 0)), tray::glyph_color(TrayAid::LightPlate));
    assert!(ratio >= tray::MIN_CONTRAST, "contrast {ratio}");
}

#[test]
fn sound_mix_follows_the_scene_and_leaves_the_master_alone() {
    let (_, calm) = scene_mood("sunny", 14.0, "summer");
    let (_, storm) = scene_mood("storm", 14.0, "summer");
    let hanoi = regions::get("hanoi");
    let c = sounds::preset(hanoi, &calm, SeasonId::Summer);
    let s = sounds::preset(hanoi, &storm, SeasonId::Summer);
    assert!(s["rain"] > c["rain"]);
    assert!(s["thunder"] > c["thunder"]);
    assert!(s["birds"] < c["birds"]);
    let (_, day) = scene_mood("sunny", 13.0, "summer");
    let (_, night) = scene_mood("sunny", 23.0, "summer");
    let def = regions::get("default");
    let d = sounds::preset(def, &day, SeasonId::Summer);
    let n = sounds::preset(def, &night, SeasonId::Summer);
    assert!(n["insects"] > d["insects"]);
    assert!(n["birds"] < d["birds"]);
    let coast = sounds::preset(regions::get("baria-vungtau"), &day, SeasonId::Summer);
    let inland = sounds::preset(hanoi, &day, SeasonId::Summer);
    assert!(coast["waves"] >= inland["waves"] + 20);
    let mut cfg = AppConfig::fresh();
    cfg.sound_master_volume = 37;
    cfg.normalize();
    let master = cfg.sound_master_volume;
    let preset = sounds::preset(hanoi, &storm, SeasonId::Summer);
    sounds::set_manual(&mut cfg, "rain", 12);
    let eff = sounds::effective(&cfg, Some(&preset));
    assert_eq!(eff["rain"], 12);
    assert_eq!(eff["thunder"], preset["thunder"]);
    assert_eq!(cfg.sound_master_volume, master);
    assert!((sounds::gain(0, 100) - 0.0).abs() < 1e-6);
}

#[test]
fn scene_clock_day_night_and_cycle_length_does_not_jump() {
    let mut cfg = AppConfig::fresh();
    cfg.time_mode = "cycle".into();
    cfg.day_cycle_minutes = 30.0;
    cfg.day_cycle_offset_hours = 0.0;
    cfg.normalize();
    let t = CivilTime::from_unix_seconds(0.0);
    assert!(scene::virtual_hour(&cfg, t, None).abs() < 0.001);
    let before = scene::virtual_hour(&cfg, CivilTime::new(2026, 6, 15, 8, 0, 0), None);
    scene::set_cycle_minutes(&mut cfg, 120.0, CivilTime::new(2026, 6, 15, 8, 0, 0));
    let after = scene::virtual_hour(&cfg, CivilTime::new(2026, 6, 15, 8, 0, 0), None);
    assert!((before - after).abs() < 0.02, "{before} vs {after}");
    let (_, noon) = scene_mood("sunny", 12.0, "summer");
    let (_, midnight) = scene_mood("sunny", 1.0, "summer");
    assert!(noon.day_k > 0.9);
    assert!(midnight.day_k < 0.05);
    assert!(midnight.stars_k > 0.8);
    assert!(noon.sky_top.b > noon.sky_top.r);
    let (_, snow) = scene_mood("snow", 12.0, "winter");
    assert!(snow.is_snow && snow.snow_cover > 0.5);
}

#[test]
fn weather_codes_cache_and_forecast_shape() {
    assert!((weather::snow_amount(71) - 0.45).abs() < 1e-6);
    assert_eq!(weather::kind_of(95, true), weather::WeatherKind::Storm);
    assert_eq!(weather::kind_of(0, false), weather::WeatherKind::Night);
    let json = r#"{"current":{"temperature_2m":27.4,"weather_code":61,"is_day":1,"precipitation":1.2,"cloud_cover":80}}"#;
    let snap = weather::parse_forecast(json, "test", "Vung Tau", "VN", 10.34, 107.08, CivilTime::new(2026, 6, 1, 12, 0, 0)).unwrap();
    assert!(snap.ok && snap.kind() == weather::WeatherKind::Rain);
    let mut cache = WeatherCache::default();
    for _ in 0..50 {
        cache.store(snap.clone());
    }
    assert!(cache.latest.is_some());
    assert_eq!(cache.writes, 50);
    let url = weather::forecast_url(10.5, 107.1);
    assert!(url.contains("api.open-meteo.com") && url.contains("weather_code"));
    let mut stab = weather::LocationStabilizer::new();
    let (p, kept) = stab.apply(10.3, 107.0, "Vung Tau", "VN", None);
    assert!(!kept && p.name == "Vung Tau");
    let (_p2, kept2) = stab.apply(16.0, 108.2, "Da Nang", "VN", None);
    assert!(kept2);
}

#[test]
fn updater_policy_does_not_install_the_csharp_asset_and_store_identity_is_unchanged() {
    assert!(updater::should_check_on_launch(true, false));
    assert!(!updater::should_check_on_launch(true, true));
    assert!(updater::should_install(false, false, true, false));
    assert!(!updater::should_install(false, false, true, true));
    let cur = SemVer::parse("5.5.0").unwrap();
    let pre = SemVer::parse("v5.5.0-beta").unwrap();
    assert!(cur > SemVer::parse("5.4.3").unwrap());
    assert!(cur > pre);
    assert!(SemVer::parse("5.6.0").unwrap() > cur);
    let info = updater::parse_latest_json(r#"{"version":"5.6.0","fileName":"AudioTaskbar-Setup-5.6.0.exe","downloadUrl":"https://example.invalid/a","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#).unwrap();
    assert!(!info.compatible_with_rust_build());
    assert_eq!(updater::classify(&cur, Some(&info), false, true), updater::UpdateStatus::NoCompatibleAsset);
    assert!(updater::verify_sha256(b"abc", &updater::sha256_hex(b"abc")));
    assert!(!updater::verify_sha256(b"abc", "00"));
    assert_eq!(store::PACKAGE_FAMILY_NAME, "HubertNguyen.AudioTaskbar_z52jp6qfzprfp");
    assert_eq!(store::STORE_ID, "9PMQLC03S8Z6");
    assert_eq!(store::PACKAGE_NAME, "HubertNguyen.AudioTaskbar");
    assert!(!store::uses_store_updates(false));
}

#[test]
fn languages_cover_the_four_ui_locales() {
    assert!(i18n::key_count() >= 150);
    for key in ["TrayOpen", "ButtonSave", "Weather.rain", "Season.autumn", "Region.tokyo", "Wx.clear"] {
        let row = i18n::translations(key).unwrap();
        assert_eq!(row.len(), 4, "{key}");
        assert!(row.iter().all(|s| !s.is_empty()));
    }
    i18n::with_lang("en", || {
        assert_eq!(i18n::text("ButtonSave"), "Save settings");
        assert_eq!(tray::top_level(false)[0].text, i18n::text("TrayOpen"));
        assert!(tray::top_level(true).iter().all(|e| e.id != tray::UPDATE));
    });
    i18n::with_lang("ja", || assert_eq!(i18n::text("ButtonSave"), "設定を保存"));
    i18n::with_lang("zh-Hans", || assert_eq!(i18n::text("ButtonSave"), "保存设置"));
    assert_eq!(i18n::normalize("jp"), "ja");
    assert_eq!(i18n::normalize("zh_CN"), "zh-Hans");
    assert_eq!(i18n::normalize("nope"), "vi");
    assert_eq!(i18n::key_in("vi", "Wx.clear"), "Nắng");
}

#[test]
fn tap_safety_and_f8_do_not_detach() {
    assert_eq!(safety::tap_attach_decision(true, false, true), TapAttachDecision::Reuse);
    assert_eq!(safety::tap_attach_decision(false, false, true), TapAttachDecision::RefuseLegacy);
    assert_eq!(safety::tap_attach_decision(false, true, true), TapAttachDecision::Inject);
    assert_eq!(safety::sac_decision(true, Some(false)), SacTapDecision::SkipUnsigned);
    assert_eq!(safety::sac_decision(true, Some(true)), SacTapDecision::TrySigned);
    assert!(safety::is_integrity_or_trust_failure(0x80070241u32 as i32));
    let gate = safety::EffectGate { overlay_visible: true, tap_applied: true };
    let hidden = gate.apply(EffectCommand::ToggleOverlay);
    assert!(!hidden.overlay_visible && hidden.tap_applied);
    let exited = hidden.apply(EffectCommand::Exit);
    assert!(!exited.tap_applied);
    let mut shell = ShellSession::new();
    shell.note_attached(100);
    assert_eq!(shell.toggle_hotkey(), HotkeyEffect::HiddenRestore);
    assert!(shell.gate.tap_applied);
    assert!(!shell.gate.overlay_visible);
    assert!(shell.on_taskbar_created());
    assert_eq!(shell.toggle_at(shell_now_blocked()), HotkeyEffect::Debounced);

    shell.exit();
    assert!(!shell.on_taskbar_created());
}

#[test]
fn portal_language_applies_immediately_and_close_can_cancel() {
    let mut portal = Portal::open(AppConfig::fresh());
    portal.set_language("en");
    assert_eq!(i18n::current(), "en");
    assert!(portal.dirty());
    assert!(!portal.close(CloseChoice::Cancel));
    assert!(portal.dirty());
    portal.close(CloseChoice::Discard);
    assert_eq!(portal.draft.language, "vi");
    assert!(!portal.dirty());
}

#[test]
fn renderer_reuses_one_buffer_and_drops_the_static_cache() {
    let (cfg, mood) = scene_mood("storm", 15.0, "summer");
    let mut d = Diorama::new();
    let bar = Rect::new(0, 0, 800, 48);
    for i in 0..40 {
        let w = if i % 17 == 0 { 1200 } else { 800 };
        d.render(&cfg, &mood, "hcmc", i as f64 * 0.2, w, 48, &[], Rect::new(0, 0, w as i32, 48));
    }
    let allocs_after_warmup = d.buffer_allocs;
    let cap = d.buffer_capacity();
    for i in 0..80 {
        d.render(&cfg, &mood, "hcmc", 10.0 + i as f64 * 0.05, 800, 48, &[], bar);
    }
    assert_eq!(d.buffer_allocs, allocs_after_warmup, "steady frames must not allocate a new buffer");
    assert!(d.static_rebuilds < 10, "static sky rebuilt {} times", d.static_rebuilds);
    assert!(d.buffer_capacity() <= cap);
    assert!(d.static_bytes() > 0);
    d.release_static();
    assert_eq!(d.static_bytes(), 0);
    let storm_px = d.pixels().to_vec();
    assert_eq!(storm_px.len(), 800 * 48 * 4);
    let (sunny_cfg, sunny) = scene_mood("sunny", 12.0, "summer");
    d.render(&sunny_cfg, &sunny, "hcmc", 3.0, 800, 48, &[], bar);
    let sunny_top = d.pixels()[0] as u32 + d.pixels()[1] as u32 + d.pixels()[2] as u32;
    let storm_top = storm_px[0] as u32 + storm_px[1] as u32 + storm_px[2] as u32;
    assert!(storm_top < sunny_top, "storm sky {storm_top} should be darker than noon {sunny_top}");
}

#[test]
fn surfaces_drop_when_a_monitor_leaves_and_pause_releases_caches() {
    let mut set = SurfaceSet::new();
    set.sync(&[1, 2]);
    let (cfg, mood) = scene_mood("sunny", 12.0, "summer");
    for s in &mut set.surfaces {
        s.diorama.render(&cfg, &mood, "default", 1.0, 400, 40, &[], Rect::new(0, 0, 400, 40));
    }
    assert_eq!(set.surfaces.len(), 2);
    set.sync(&[1]);
    assert_eq!(set.surfaces.len(), 1);
    set.set_paused(true);
    assert_eq!(set.static_bytes(), 0);
    assert!(PowerFlags { overlay_visible: false, locked: false, fullscreen: false }.paused());
    assert!(PowerFlags { overlay_visible: true, locked: true, fullscreen: false }.paused());
    assert!(pace::next_delay_ms(30, 0.02, true).is_none());
    assert_eq!(pace::next_delay_ms(30, 0.05, false).unwrap(), 33);
    assert_eq!(pace::next_delay_ms(30, 1.0, false).unwrap(), 33);
    assert_eq!(pace::next_delay_ms(60, 0.0, false).unwrap(), 16);
}

#[test]
fn lightning_list_and_audio_device_stay_bounded() {
    let mut sched = LightningSchedule::new(7);
    for t in 0..5000 {
        sched.advance(t as f64, true);
    }
    assert!(sched.len() <= LightningSchedule::CAP);
    assert!(lightning::thunder_delay_for(0.0) < lightning::thunder_delay_for(1.0));
    let mut gate = DeviceGate::new();
    assert_eq!(gate.update(true, true, 0.0), DeviceEvent::Opened);
    assert_eq!(gate.update(false, true, 1.0), DeviceEvent::None);
    assert_eq!(gate.update(false, false, 1.1), DeviceEvent::None);
    assert_eq!(gate.update(false, false, 4.0), DeviceEvent::Closed);
    gate.fail();
    assert_eq!(gate.update(true, true, 10.0), DeviceEvent::None);
    assert!(!gate.open);

    let mut mix = AmbientMixer::new(vec![
        ("rain", Box::new(Tone::new(440.0))),
        ("wind", Box::new(Tone::new(80.0))),
    ]);
    mix.set_volumes(&[("rain", 0.0), ("wind", 0.5)]);
    mix.set_scene(&[("wind", 1.0, 0.0)]);
    let mut a = vec![0.0; 1000];
    mix.read(&mut a);
    let mut mix2 = AmbientMixer::new(vec![
        ("rain", Box::new(Tone::new(440.0))),
        ("wind", Box::new(Tone::new(80.0))),
    ]);
    mix2.set_volumes(&[("rain", 0.0), ("wind", 0.5)]);
    mix2.set_scene(&[("wind", 1.0, 0.0)]);
    // Two reads of 200 then the rest, versus one read, must match because of the 256-block.
    let mut chunked = vec![0.0; 1000];
    mix2.read(&mut chunked[..400]);
    mix2.read(&mut chunked[400..]);
    // `mix` already consumed 500 frames. Compare a fresh pair instead.
    let sample = |chunks: &[usize]| {
        let mut m = AmbientMixer::new(vec![("wind", Box::new(Tone::new(220.0)))]);
        m.set_volumes(&[("wind", 0.8)]);
        m.set_scene(&[("wind", 1.0, 0.0)]);
        let mut buf = vec![0.0; 2048];
        let mut at = 0;
        for c in chunks {
            let n = (*c).min(buf.len() - at);
            m.read(&mut buf[at..at + n]);
            at += n;
        }
        buf
    };
    let one = sample(&[2048]);
    let many = sample(&[100, 300, 256, 1392]);
    assert_eq!(one, many);
    assert_eq!(mix.render_calls("rain"), 0);
}

#[test]
fn fft_of_a_sine_peaks_in_a_low_band_without_reallocating() {
    let mut cfg = AppConfig::fresh();
    cfg.fft_size = 1024;
    cfg.bar_count = 32;
    cfg.normalize();
    let mut az = halcyon::analyzer::Analyzer::new();
    az.configure(&cfg, 48000.0);
    let mut mono = vec![0.0; 1024];
    for (i, s) in mono.iter_mut().enumerate() {
        *s = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48000.0).sin() * 0.5;
    }
    let reallocs = az.reallocs;
    for _ in 0..30 {
        az.process(&mono, &cfg);
    }
    assert_eq!(az.reallocs, reallocs);
    let bars = az.bars();
    let (idx, peak) = bars.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).unwrap();
    assert!(*peak > 0.05, "sine should move a bar");
    assert!(idx < bars.len() - 1, "440 Hz is not the Nyquist bar, got {idx}");
    assert!(az.wave_peak > 0.2);
}

#[test]
fn cc0_rain_ogg_decodes_and_the_cache_can_be_dropped() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/Sounds/rain.ogg");
    let bytes = std::fs::read(path).expect("repo rain.ogg");
    let mut cache = mixer::SampleCache::new();
    let n = cache.decode_ogg("rain", &bytes).expect("vorbis");
    assert!(n > 1000);
    assert_eq!(cache.len(), 1);
    cache.clear();
    assert!(cache.is_empty());
}

#[test]
fn region_names_and_removed_regions_fall_back() {
    assert_eq!(regions::normalize_mode("rome"), "auto");
    assert_eq!(regions::normalize_mode("santorini"), "auto");
    assert_eq!(regions::normalize_mode("giza"), "auto");
    assert_eq!(regions::match_name("Thành phố Hồ Chí Minh").unwrap().id, "hcmc");
    assert_eq!(regions::match_coords(35.68, 139.7).unwrap().id, "tokyo");
    assert_eq!(regions::resolve("auto", "Paris", None, 0.0, 0.0, false).id, "paris");
    let _: &RegionProfile = regions::get("sydney");
    assert_eq!(regions::ALL.len(), 9);
}

fn shell_now_blocked() -> u64 {
    1000
}

#[test]
fn portal_wheel_collapse_dpi_and_scrollbar() {
    let mut view = PortalView::open(halcyon::portal::Portal::open(AppConfig::fresh()), 220, 120);
    assert!(view.scrolling());
    view.scroll_y = view.scroll_max() / 2;
    let mid = view.scroll_y;
    let sel = view.selection("weather").unwrap();
    let closed = view.wheel(WheelTarget::Combo(1), -120);
    assert_eq!(closed, WheelResult::PanelScrolled);
    assert!(view.scroll_y > mid);
    assert_eq!(view.selection("weather"), Some(sel));
    view.click_combo(1);
    assert!(view.combos[1].open);
    let y = view.scroll_y;
    assert_eq!(view.wheel(WheelTarget::Combo(1), -120), WheelResult::ListScrolled);
    assert_eq!(view.scroll_y, y);
    assert_eq!(view.selection("weather"), Some(sel));
    let before = view.scroll_y.max(1);
    view.scroll_y = before;
    view.set_settings_expanded(false);
    assert!(view.scroll_y > 0 || view.scroll_max() == 0);
    assert_eq!(view.scroll_y, before.min(view.scroll_max()));
    let bar = portal_view::dark_scrollbar();
    assert!(!portal_view::is_system_light(bar.track));
    assert!(halcyon::color::Rgba::contrast_ratio(bar.idle, bar.track) >= 1.2);
    assert!(portal_view::scrollbar_width(144) >= 12);
    assert!(portal_view::text_fits("Lưu cấu hình", portal_view::row_width_for("Lưu cấu hình", 192), portal_view::px(13, 192)));
    view.choose(4, 1);
    assert_eq!(view.portal.draft.language, "en");
    assert_eq!(i18n::current(), "en");
}

#[test]
fn uia_filter_keeps_start_and_tray_and_drops_the_frame() {
    let bounds = Rect::new(0, 0, 1920, 48);
    assert!(halcyon::layout::accept_uia_item("Taskbar.TaskListButtonAutomationPeer", "StartButton", 50000, Rect::new(8, 4, 40, 40), bounds, false));
    assert!(halcyon::layout::accept_uia_item("SystemTray.Clock", "SystemTrayIcon", 50000, Rect::new(1700, 4, 80, 40), bounds, false));
    assert!(!halcyon::layout::accept_uia_item("TaskbarFrame", "Frame", 50033, Rect::new(0, 0, 1800, 48), bounds, false));
    assert!(halcyon::layout::is_legacy_taskbar_class("MSTaskListWClass"));
    let good = LayoutSnapshot {
        bounds,
        items: vec![Rect::new(8, 0, 40, 48)],
        task_area: Rect::new(8, 0, 400, 48),
        tray_area: Rect::new(1600, 0, 200, 48),
        source: "uia(12)+legacy(1)".into(),
        uia_count: 12,
    };
    let start_open = LayoutSnapshot {
        bounds,
        items: vec![halcyon::layout::fallback_conservative_cutout(bounds)],
        task_area: Rect::empty(),
        tray_area: Rect::empty(),
        source: "fallback-conservative(legacy=0)".into(),
        uia_count: 0,
    };
    assert!(halcyon::layout::should_retain(Some(&good), Some(&start_open)));
}

#[test]
fn updater_refuses_the_csharp_binary_and_store_packages() {
    let cur = SemVer::parse("5.5.0").unwrap();
    let rust = updater::parse_latest_json(r#"{"version":"5.6.0","fileName":"halcyon-taskbar.exe","downloadUrl":"https://example.invalid/h.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#).unwrap();
    assert_eq!(updater::decide_install(false, &cur, &rust, None), updater::InstallDecision::InstallRustBinary);
    assert_eq!(updater::decide_install(true, &cur, &rust, None), updater::InstallDecision::RefuseStore);
    let csharp = updater::parse_latest_json(r#"{"version":"5.6.0","fileName":"AudioTaskbar.exe","downloadUrl":"https://example.invalid/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#).unwrap();
    assert_eq!(updater::decide_install(false, &cur, &csharp, None), updater::InstallDecision::RefuseCsharpAsset);
    let dir = std::env::temp_dir().join("halcyon-rust-stage-test");
    let _ = std::fs::remove_dir_all(&dir);
    let body = b"halcyon-binary";
    let sha = updater::sha256_hex(body);
    let staged = updater::commit_download(&dir, "halcyon-taskbar.exe", body, &sha).unwrap();
    assert!(staged.ends_with("halcyon-taskbar.exe.download"));
    assert!(updater::commit_download(&dir, "AudioTaskbar.exe", body, &sha).is_err());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(updater::stage_name("halcyon-taskbar.exe").is_some());
    assert!(updater::stage_name("AudioTaskbar-Setup-5.6.0.exe").is_none());
    assert!(safety::restore_on_effect_off(true, false, false));
    assert!(!safety::restore_on_effect_off(false, false, false));
    assert_eq!(safety::diag_endpoint(1), "VisualDiagConnection1");
    assert_eq!(safety::diag_endpoint_count(), 12);
    assert_eq!(safety::tap_clsid_fields().0, 0xE8A3_1B2C);
}

#[test]
fn detailed_train_draws_passengers_the_simple_pass_does_not() {
    let (cfg, mood) = scene_mood("sunny", 12.0, "summer");
    let bar = Rect::new(0, 0, 960, 48);
    let mut full = Diorama::new();
    full.full_detail = true;
    full.render(&cfg, &mood, "hanoi", 2.0, 960, 48, &[], bar);
    let mut simple = Diorama::new();
    simple.full_detail = false;
    simple.render(&cfg, &mood, "hanoi", 2.0, 960, 48, &[], bar);
    let warm = |px: &[u8]| px.chunks(4).filter(|p| p[2] > 180 && p[1] > 60 && p[1] < 160 && p[0] < 120).count();
    assert!(warm(full.pixels()) > warm(simple.pixels()), "passengers add warm shirt pixels");
}

#[test]
fn soak_frames_do_not_grow_the_buffer() {
    let (cfg, mood) = scene_mood("rain", 18.0, "autumn");
    let mut d = Diorama::new();
    let start = Instant::now();
    for i in 0..1500 {
        let w = 640 + (i % 3) * 0; // stable size
        d.render(&cfg, &mood, "tokyo", i as f64 * 0.016, w, 48, &[Rect::new(80, 0, 40, 48)], Rect::new(0, 0, w as i32, 48));
    }
    assert!(d.buffer_allocs <= 2, "allocs {}", d.buffer_allocs);
    assert!(d.static_rebuilds < 8, "rebuilds {}", d.static_rebuilds);
    assert!(d.buffer_capacity() <= 640 * 48 * 4 + 64);
    // 1500 rain frames. The bound only rejects a hang; a busy runner can take
    // a little over 30 s without the buffers growing.
    assert!(start.elapsed().as_secs() < 60, "soak took {}s", start.elapsed().as_secs());
    let mut ledger = pace::ResourceLedger::default();
    ledger.frame_buffers = 1;
    ledger.static_caches = 1;
    ledger.audio_devices = 1;
    ledger.worker_threads = 1;
    ledger.weather_snapshots = 1;
    ledger.lightning_strikes = 64;
    assert!(ledger.bounded());
}
