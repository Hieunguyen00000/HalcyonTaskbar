//! Every row from SeasonWeatherCycleTests, WeatherTests, and V54ConfigTests (C# v5.5.0).

use halcyon::config::{self, AppConfig};
use halcyon::cycles::{self, WeatherScheduler};
use halcyon::effects;
use halcyon::regions;
use halcyon::scene::{self, ComposeInput};
use halcyon::seasons::{self, SeasonCycler, SeasonId};
use halcyon::sounds;
use halcyon::time::CivilTime;
use halcyon::weather::{self, HttpResponse, WeatherKind, WeatherService};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const GOOD_FORECAST: &str =
    r#"{"current":{"temperature_2m":27.5,"weather_code":73,"is_day":1,"precipitation":0.4,"cloud_cover":88}}"#;

fn t0() -> CivilTime {
    CivilTime::new(2026, 11, 28, 12, 0, 0)
}

fn jan() -> CivilTime {
    CivilTime::new(2027, 1, 15, 12, 0, 0)
}

fn scratch(label: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!(
        "halcyon-rows-season-{label}-{n}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

struct Tmp(PathBuf);
impl Tmp {
    fn new(label: &str) -> Self {
        Self(scratch(label))
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn eqf(actual: f32, expected: f32) {
    assert_eq!(actual, expected, "left={actual:?} right={expected:?}");
}

fn near_min(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 5e-5,
        "{actual} != {expected} within 4 decimal places"
    );
}

fn ok_json(_url: &str, _cancel: &AtomicBool) -> Result<HttpResponse, String> {
    Ok(HttpResponse { status: 200, body: GOOD_FORECAST.into() })
}

fn coords_cfg() -> AppConfig {
    let mut c = AppConfig::new_raw();
    c.weather_latitude = Some(10.77);
    c.weather_longitude = Some(106.7);
    c.weather_city = "Ho Chi Minh City".into();
    c
}

fn service(
    dir: &Path,
    timeout: Duration,
    transport: impl Fn(&str, &AtomicBool) -> Result<HttpResponse, String> + Send + Sync + 'static,
) -> WeatherService {
    WeatherService::new(dir, timeout, transport)
}

// --- SeasonWeatherCycleTests (101) ---

#[test]
fn season_advances_every_period_and_wraps() {
    // 9 InlineData rows
    let rows = [
        ("Spring", 0.0, "Spring"),
        ("Spring", 9.99, "Spring"),
        ("Spring", 10.0, "Summer"),
        ("Spring", 25.0, "Autumn"),
        ("Spring", 39.9, "Winter"),
        ("Spring", 30.0, "Winter"),
        ("Spring", 40.0, "Spring"),
        ("Winter", 10.0, "Spring"),
        ("Autumn", 400.0, "Autumn"),
    ];
    for (start, minutes, expected) in rows {
        assert_eq!(
            seasons::at(seasons::parse(start), minutes, 10.0),
            seasons::parse(expected),
            "{start} + {minutes}"
        );
    }
}

#[test]
fn invalid_period_keeps_the_start_season() {
    for period in [0.0, -3.0, f32::NAN] {
        assert_eq!(seasons::at(SeasonId::Autumn, 100.0, period), SeasonId::Autumn);
    }
}

#[test]
fn season_next_order_is_spring_summer_autumn_winter() {
    assert_eq!(SeasonId::Spring.next(), SeasonId::Summer);
    assert_eq!(SeasonId::Summer.next(), SeasonId::Autumn);
    assert_eq!(SeasonId::Autumn.next(), SeasonId::Winter);
    assert_eq!(SeasonId::Winter.next(), SeasonId::Spring);
}

#[test]
fn fixed_season_is_returned_as_is() {
    let mut c = AppConfig::new_raw();
    c.season = "autumn".into();
    c.normalize();
    let mut cy = SeasonCycler::new();
    let paris = 48.86;
    let sydney = -33.87;
    assert_eq!(cy.current(t0(), &c.season, c.season_cycle_minutes, paris), SeasonId::Autumn);
    assert_eq!(
        cy.current(t0().add_minutes(90.0 * 24.0 * 60.0), &c.season, c.season_cycle_minutes, sydney),
        SeasonId::Autumn
    );
}

#[test]
fn auto_cycle_starts_at_the_real_season_and_walks_through_the_year() {
    let mut c = AppConfig::new_raw();
    c.season = "cycle".into();
    c.season_cycle_minutes = 5.0;
    c.normalize();
    assert_eq!(c.season, seasons::CYCLE);
    let paris = 48.86;
    let mut cy = SeasonCycler::new();
    let jan = jan();
    assert_eq!(cy.current(jan, &c.season, c.season_cycle_minutes, paris), SeasonId::Winter);
    assert_eq!(cy.current(jan.add_minutes(4.9), &c.season, c.season_cycle_minutes, paris), SeasonId::Winter);
    assert_eq!(cy.current(jan.add_minutes(5.1), &c.season, c.season_cycle_minutes, paris), SeasonId::Spring);
    assert_eq!(cy.current(jan.add_minutes(10.5), &c.season, c.season_cycle_minutes, paris), SeasonId::Summer);
    assert_eq!(cy.current(jan.add_minutes(20.5), &c.season, c.season_cycle_minutes, paris), SeasonId::Winter);
    c.season_cycle_minutes = 60.0;
    assert_eq!(cy.current(jan.add_minutes(21.0), &c.season, c.season_cycle_minutes, paris), SeasonId::Winter);
    assert_eq!(cy.current(jan.add_minutes(80.0), &c.season, c.season_cycle_minutes, paris), SeasonId::Winter);
    assert_eq!(cy.current(jan.add_minutes(81.5), &c.season, c.season_cycle_minutes, paris), SeasonId::Spring);
}

#[test]
fn real_season_follows_date_and_hemisphere() {
    let hanoi = 21.03;
    let paris = 48.86;
    let sydney = -33.87;
    let hcmc = 10.78;
    let rows = [
        (hanoi, 1u32, "Winter"),
        (hanoi, 3, "Spring"),
        (hanoi, 5, "Spring"),
        (hanoi, 6, "Summer"),
        (hanoi, 8, "Summer"),
        (hanoi, 9, "Autumn"),
        (hanoi, 11, "Autumn"),
        (hanoi, 12, "Winter"),
        (paris, 7, "Summer"),
        (paris, 2, "Winter"),
        (sydney, 1, "Summer"),
        (sydney, 4, "Autumn"),
        (sydney, 7, "Winter"),
        (sydney, 10, "Spring"),
        (hcmc, 1, "Spring"),
        (hcmc, 2, "Spring"),
        (hcmc, 3, "Summer"),
        (hcmc, 7, "Summer"),
        (hcmc, 8, "Autumn"),
        (hcmc, 12, "Autumn"),
        (-6.2, 7, "Spring"),
        (-6.2, 1, "Summer"),
    ];
    assert_eq!(rows.len(), 22);
    for (lat, month, expected) in rows {
        assert_eq!(
            seasons::real_at(CivilTime::new(2027, month, 15, 0, 0, 0), lat),
            seasons::parse(expected),
            "lat {lat} month {month}"
        );
    }
}

#[test]
fn tropics_never_get_winter_and_real_mode_uses_the_scene_latitude() {
    let hcmc = 10.78;
    for m in 1..=12 {
        assert_ne!(seasons::real_at(CivilTime::new(2027, m, 15, 0, 0, 0), hcmc), SeasonId::Winter);
        assert_ne!(seasons::real_at(CivilTime::new(2027, m, 15, 0, 0, 0), -hcmc), SeasonId::Winter);
    }
    assert_eq!(seasons::real_at(CivilTime::new(2027, 1, 15, 0, 0, 0), f64::NAN), SeasonId::Spring);
    let mut c = AppConfig::new_raw();
    c.season = "real".into();
    c.normalize();
    assert_eq!(c.season, seasons::REAL);
    let july = CivilTime::new(2027, 7, 15, 12, 0, 0);
    let mut cy = SeasonCycler::new();
    assert_eq!(cy.current(july, &c.season, c.season_cycle_minutes, 48.86), SeasonId::Summer);
    assert_eq!(cy.current(july, &c.season, c.season_cycle_minutes, -33.87), SeasonId::Winter);
    let sydney = regions::get("sydney");
    assert!((seasons::scene_latitude(sydney, false, 0.0) - -33.8688).abs() < 5e-4);
    assert!((seasons::scene_latitude(regions::get("default"), true, 52.5) - 52.5).abs() < 5e-4);
    assert!((seasons::scene_latitude(regions::get("default"), false, 0.0) - seasons::FALLBACK_LATITUDE).abs() < 5e-4);
}

#[test]
fn season_modes_normalize() {
    let rows: [(&str, &str); 8] = [
        ("cycle", "cycle"),
        ("Tự đổi mùa", "cycle"),
        ("real", "real"),
        ("Thực tế", "real"),
        ("winter", "winter"),
        ("Mùa thu", "autumn"),
        ("rome?", "summer"),
        ("", "summer"),
    ];
    for (input, expected) in rows {
        assert_eq!(seasons::normalize_mode(input), expected, "{input}");
    }
}

#[test]
fn pool_has_snow_only_in_winter() {
    for s in seasons::ALL {
        assert_eq!(cycles::in_pool(s, "snow"), s == SeasonId::Winter);
    }
    for s in seasons::ALL {
        for (_, w) in cycles::pool(s) {
            assert!(*w > 0.0);
        }
    }
}

#[test]
fn a_fixed_weather_is_never_overridden() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "rain".into();
    c.normalize();
    let mut s = WeatherScheduler::new(1);
    assert!(s.current(t0(), &c, SeasonId::Summer).is_none());
    assert!(s.current(t0().add_minutes(5.0 * 60.0), &c, SeasonId::Summer).is_none());
    assert_eq!(c.effective_weather(None), "rain");
}

#[test]
fn random_weather_catches_up_after_a_long_gap_without_looping_forever() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 1.0;
    c.normalize();
    let mut s = WeatherScheduler::new(3);
    let t0 = t0();
    s.current(t0, &c, SeasonId::Summer);
    let later = t0.add_minutes(2.0 * 24.0 * 60.0);
    let r = s.current(later, &c, SeasonId::Summer);
    assert!(r.is_some());
    assert!(s.next_change() > later.unix_seconds());
    let mut bare = AppConfig::new_raw();
    bare.weather_preview = "random".into();
    assert_eq!(bare.effective_weather(None), "live");
}

#[test]
fn random_mode_never_repeats_the_same_weather_twice_in_a_row() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 1.0;
    c.normalize();
    let mut s = WeatherScheduler::new(99);
    let t0 = t0();
    let mut prev: Option<String> = None;
    for i in 0..500 {
        let w = s.current(t0.add_minutes(i as f64), &c, SeasonId::Summer);
        assert!(w.is_some());
        if let Some(p) = &prev {
            if i > 0 {
                assert_ne!(p, w.as_ref().unwrap());
            }
        }
        prev = w;
    }
}

#[test]
fn random_mode_waits_the_configured_interval_every_time() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 5.5;
    c.normalize();
    let mut s = WeatherScheduler::new(5);
    let t0 = t0();
    s.current(t0, &c, SeasonId::Autumn);
    let mut prev_next = s.next_change();
    let mut waits = vec![(prev_next - t0.unix_seconds()) / 60.0];
    for _ in 0..60 {
        s.current(CivilTime::from_unix_seconds(prev_next + 1.0), &c, SeasonId::Autumn);
        let next = s.next_change();
        waits.push((next - prev_next) / 60.0);
        prev_next = next;
    }
    for w in waits {
        near_min(w, 5.5);
    }
}

#[test]
fn random_mode_only_picks_snow_in_winter() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 0.5;
    c.normalize();
    let t0 = t0();
    for season in seasons::ALL {
        let mut s = WeatherScheduler::new(11);
        let mut snow = false;
        for i in 0..400 {
            snow |= s.current(t0.add_minutes(i as f64 * 0.6), &c, season).as_deref() == Some("snow");
        }
        assert_eq!(snow, season == SeasonId::Winter, "{season:?}");
    }
}

#[test]
fn weather_that_no_longer_fits_the_season_is_replaced_at_once() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 60.0;
    c.normalize();
    let mut s = WeatherScheduler::new(2);
    let t0 = t0();
    let mut w = None;
    for _ in 0..50 {
        if w.as_deref() == Some("snow") {
            break;
        }
        s.reset();
        w = s.current(t0, &c, SeasonId::Winter);
    }
    assert_eq!(w.as_deref(), Some("snow"));
    let r = s.current(t0.add_seconds(5.0), &c, SeasonId::Spring);
    assert_ne!(r.as_deref(), Some("snow"));
    assert!(cycles::in_pool(SeasonId::Spring, r.as_deref().unwrap()));
}

#[test]
fn picking_a_fixed_weather_stops_the_random_weather() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.normalize();
    let mut s = WeatherScheduler::new(4);
    let t0 = t0();
    assert!(s.current(t0, &c, SeasonId::Summer).is_some());
    c.apply_weather_override_selection("storm");
    assert!(s.current(t0.add_minutes(1.0), &c, SeasonId::Summer).is_none());
    assert_eq!(c.effective_weather(None), "storm");
    c.apply_weather_override_selection("Ngẫu nhiên");
    assert_eq!(c.weather_preview, "random");
    assert!(s.current(t0.add_minutes(2.0), &c, SeasonId::Summer).is_some());
}

#[test]
fn legacy_weather_cycle_migrates_to_the_random_entry() {
    let rows = [("interval", 7.0f32, 7.0f32), ("random", 0.0, 6.5)];
    for (mode, interval, expected) in rows {
        let d = Tmp::new("legacy-wx");
        let p = d.file("config.json");
        let body = format!(
            "{{ \"configVersion\": 55, \"weatherPreview\": \"rain\", \"weatherCycleMode\": \"{mode}\", \"weatherCycleMinutes\": {interval}, \"weatherCycleRandomMinMinutes\": 4, \"weatherCycleRandomMaxMinutes\": 9 }}"
        );
        std::fs::write(&p, body).unwrap();
        let (c, err) = config::load_path(&p);
        assert!(err.is_none());
        assert_eq!(c.weather_preview, "random");
        eqf(c.weather_cycle_random_minutes, expected);
        eqf(c.weather_cycle_random_min_minutes, 0.0);
        eqf(c.weather_cycle_random_max_minutes, 0.0);
        let json = std::fs::read_to_string(&p).unwrap();
        assert!(!json.contains("weatherCycleMode"), "{json}");
        assert!(!json.contains("seasonCycleEnabled"), "{json}");
        assert!(!json.contains("weatherCycleRandomMinMinutes"), "{json}");
        assert!(!json.contains("weatherCycleRandomMaxMinutes"), "{json}");
        assert!(json.contains("weatherCycleRandomMinutes"), "{json}");
        let off = d.file("off.json");
        std::fs::write(&off, "{ \"configVersion\": 55, \"weatherPreview\": \"rain\", \"weatherCycleMode\": \"off\" }").unwrap();
        assert_eq!(config::load_path(&off).0.weather_preview, "rain");
    }
}

#[test]
fn old_min_max_range_migrates_to_the_rounded_average() {
    let rows = [
        (3.0f32, 8.0f32, 5.5f32),
        (5.0, 20.0, 12.5),
        (10.0, 10.0, 10.0),
        (30.0, 2.0, 16.0),
        (0.0, 9.0, 9.0),
        (4.0, 0.0, 4.0),
        (f32::NAN, f32::INFINITY, 12.5),
    ];
    for (min, max, expected) in rows {
        let mut c = AppConfig::new_raw();
        c.weather_cycle_random_min_minutes = min;
        c.weather_cycle_random_max_minutes = max;
        c.normalize();
        eqf(c.weather_cycle_random_minutes, expected);
        eqf(c.weather_cycle_random_min_minutes, 0.0);
        eqf(c.weather_cycle_random_max_minutes, 0.0);
        c.normalize();
        eqf(c.weather_cycle_random_minutes, expected);
    }
}

#[test]
fn existing_single_interval_is_kept_even_when_old_min_max_are_also_present() {
    let mut c = AppConfig::new_raw();
    c.weather_cycle_random_minutes = 7.0;
    c.weather_cycle_random_min_minutes = 4.0;
    c.weather_cycle_random_max_minutes = 9.0;
    c.normalize();
    eqf(c.weather_cycle_random_minutes, 7.0);
}

#[test]
fn fresh_config_uses_the_midpoint_default() {
    let mut c = AppConfig::new_raw();
    c.normalize();
    eqf(c.weather_cycle_random_minutes, config::DEFAULT_WEATHER_CYCLE_MINUTES);
    eqf(c.weather_cycle_random_minutes, 12.5);
}

#[test]
fn saving_a_migrated_config_writes_only_the_single_interval() {
    let d = Tmp::new("save-migrated");
    let p = d.file("config.json");
    std::fs::write(&p, "{ \"configVersion\": 56, \"weatherCycleRandomMinMinutes\": 5, \"weatherCycleRandomMaxMinutes\": 20 }").unwrap();
    let (c, err) = config::load_path(&p);
    assert!(err.is_none());
    eqf(c.weather_cycle_random_minutes, 12.5);
    config::save_path(&p, &c).unwrap();
    let json = std::fs::read_to_string(&p).unwrap();
    assert!(json.contains("\"weatherCycleRandomMinutes\": 12.5"), "{json}");
    assert!(!json.contains("weatherCycleRandomMinMinutes"), "{json}");
    assert!(!json.contains("weatherCycleRandomMaxMinutes"), "{json}");
    eqf(config::load_path(&p).0.weather_cycle_random_minutes, 12.5);
}

#[test]
fn weather_interval_is_clamped_to_the_legal_range() {
    let rows = [
        (0.5f32, 0.5f32),
        (1440.0, 1440.0),
        (0.1, 0.5),
        (1440.4, 1440.0),
        (99999.0, 1440.0),
        (0.0, 12.5),
        (-3.0, 12.5),
        (f32::NAN, 12.5),
        (f32::INFINITY, 12.5),
        (f32::NEG_INFINITY, 12.5),
    ];
    assert_eq!(rows.len(), 10);
    for (input, expected) in rows {
        let mut c = AppConfig::new_raw();
        c.weather_cycle_random_minutes = input;
        c.normalize();
        eqf(c.weather_cycle_random_minutes, expected);
    }
}

#[test]
fn weather_interval_rounds_to_one_decimal() {
    let rows = [
        (7.24f32, 7.2f32),
        (7.25, 7.3),
        (7.26, 7.3),
        (12.5, 12.5),
        (0.54, 0.5),
        (0.55, 0.6),
        (99.94, 99.9),
        (100.06, 100.1),
    ];
    for (input, expected) in rows {
        let mut c = AppConfig::new_raw();
        c.weather_cycle_random_minutes = input;
        c.normalize();
        eqf(c.weather_cycle_random_minutes, expected);
    }
}

#[test]
fn scheduler_switches_weather_after_exactly_n_minutes() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 10.0;
    c.normalize();
    let mut s = WeatherScheduler::new(1);
    let t0 = t0();
    let first = s.current(t0, &c, SeasonId::Summer);
    assert!(first.is_some());
    near_min((s.next_change() - t0.unix_seconds()) / 60.0, 10.0);
    // Civil time stores milliseconds. One DateTime tick (100 ns) is below that
    // resolution; 1 ms before the deadline is still strictly before it.
    let just_before = t0.add_minutes(10.0).add_seconds(-0.001);
    assert_eq!(s.current(just_before, &c, SeasonId::Summer), first);
    let second = s.current(t0.add_minutes(10.0), &c, SeasonId::Summer);
    assert!(second.is_some());
    assert_ne!(first, second);
    near_min((s.next_change() - t0.unix_seconds()) / 60.0, 20.0);
}

#[test]
fn changing_the_interval_live_restarts_the_wait_and_keeps_the_current_weather() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 10.0;
    c.normalize();
    let mut s = WeatherScheduler::new(6);
    let t0 = t0();
    let first = s.current(t0, &c, SeasonId::Summer);
    near_min((s.next_change() - t0.unix_seconds()) / 60.0, 10.0);
    c.weather_cycle_random_minutes = 3.0;
    c.normalize();
    let mid = t0.add_minutes(1.0);
    assert_eq!(s.current(mid, &c, SeasonId::Summer), first);
    near_min((s.next_change() - mid.unix_seconds()) / 60.0, 3.0);
    let at = mid.add_minutes(3.0);
    let second = s.current(at, &c, SeasonId::Summer);
    assert_ne!(first, second);
    near_min((s.next_change() - at.unix_seconds()) / 60.0, 3.0);
}

#[test]
fn switching_between_random_fixed_and_live_starts_and_stops_the_scheduler() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 5.0;
    c.normalize();
    let mut s = WeatherScheduler::new(8);
    let t0 = t0();
    assert!(s.current(t0, &c, SeasonId::Summer).is_some());
    c.apply_weather_override_selection("sunny");
    assert!(s.current(t0.add_minutes(1.0), &c, SeasonId::Summer).is_none());
    assert_eq!(c.effective_weather(None), "sunny");
    c.apply_weather_override_selection("live");
    assert!(s.current(t0.add_minutes(2.0), &c, SeasonId::Summer).is_none());
    assert_eq!(c.effective_weather(None), "live");
    c.apply_weather_override_selection("random");
    let again_at = t0.add_minutes(3.0);
    let again = s.current(again_at, &c, SeasonId::Summer);
    assert!(again.is_some());
    near_min((s.next_change() - again_at.unix_seconds()) / 60.0, 5.0);
}

#[test]
fn single_interval_round_trips_through_save_and_reload() {
    let d = Tmp::new("roundtrip");
    let p = d.file("config.json");
    let mut c = AppConfig::new_raw();
    c.weather_preview = "random".into();
    c.weather_cycle_random_minutes = 7.5;
    config::save_path(&p, &c).unwrap();
    let json = std::fs::read_to_string(&p).unwrap();
    assert!(json.contains("\"weatherCycleRandomMinutes\": 7.5"), "{json}");
    assert!(!json.contains("weatherCycleRandomMinMinutes"));
    assert!(!json.contains("weatherCycleRandomMaxMinutes"));
    let (loaded, err) = config::load_path(&p);
    assert!(err.is_none());
    eqf(loaded.weather_cycle_random_minutes, 7.5);
    assert_eq!(loaded.weather_preview, "random");
    config::save_path(&p, &loaded).unwrap();
    eqf(config::load_path(&p).0.weather_cycle_random_minutes, 7.5);
}

#[test]
fn legacy_file_with_only_one_end_of_the_old_range_still_migrates() {
    let rows = [
        ("{ \"configVersion\": 56, \"weatherCycleRandomMaxMinutes\": 9 }", 9.0f32),
        ("{ \"configVersion\": 56, \"weatherCycleRandomMinMinutes\": 4 }", 4.0f32),
    ];
    for (json, expected) in rows {
        let d = Tmp::new("one-end");
        let p = d.file("config.json");
        std::fs::write(&p, json).unwrap();
        let (c, err) = config::load_path(&p);
        assert!(err.is_none());
        eqf(c.weather_cycle_random_minutes, expected);
    }
}

#[test]
fn a_corrupt_weather_interval_type_does_not_crash() {
    for literal in ["\"nope\"", "\"12.5\"", "true"] {
        let d = Tmp::new("corrupt-interval");
        let p = d.file("config.json");
        std::fs::write(
            &p,
            format!("{{ \"configVersion\": 56, \"weatherPreview\": \"random\", \"weatherCycleRandomMinutes\": {literal} }}"),
        )
        .unwrap();
        let (c, err) = config::load_path(&p);
        assert!(err.is_some(), "{literal}");
        eqf(c.weather_cycle_random_minutes, config::DEFAULT_WEATHER_CYCLE_MINUTES);
        assert_eq!(c.weather_preview, "live");
        let names: Vec<_> = std::fs::read_dir(&d.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().any(|n| n.starts_with("config.json.corrupt-")), "{names:?}");
        let (again, err2) = config::load_path(&p);
        assert!(err2.is_none());
        eqf(again.weather_cycle_random_minutes, config::DEFAULT_WEATHER_CYCLE_MINUTES);
    }
}

#[test]
fn legacy_season_checkbox_migrates_to_the_cycle_entry() {
    let enabled = false;
    let season = "winter";
    let expected = "winter";
    let d = Tmp::new("season-flag");
    let p = d.file("config.json");
    let flag = if enabled { "true" } else { "false" };
    std::fs::write(
        &p,
        format!("{{ \"configVersion\": 55, \"season\": \"{season}\", \"seasonCycleEnabled\": {flag}, \"seasonCycleMinutes\": 12 }}"),
    )
    .unwrap();
    let (c, err) = config::load_path(&p);
    assert!(err.is_none());
    assert_eq!(c.season, expected);
    assert!(!c.season_cycle_enabled);
    eqf(c.season_cycle_minutes, 12.0);
}

#[test]
fn mode_names_normalize() {
    let rows = [
        ("interval", "interval"),
        ("Theo khoảng thời gian", "interval"),
        ("random", "random"),
        ("Ngẫu nhiên", "random"),
        ("whatever", "off"),
        ("", "off"),
    ];
    for (input, expected) in rows {
        assert_eq!(cycles::normalize_mode(input), expected, "{input}");
    }
}

#[test]
fn compose_uses_the_runtime_weather_and_season_when_set() {
    let mut c = AppConfig::new_raw();
    c.weather_preview = "sunny".into();
    c.season = "summer".into();
    c.normalize();
    let now = CivilTime::new(2026, 6, 1, 12, 0, 0);
    let sunny = scene::compose(ComposeInput {
        cfg: &c,
        local: now,
        hour_override: Some(12.0),
        live: None,
        season: seasons::parse(&c.effective_season(None)),
        weather_preview: c.effective_weather(None),
    });
    assert_eq!(sunny.kind, WeatherKind::Clear);
    assert_eq!(sunny.season, SeasonId::Summer);
    c.runtime_weather = Some("storm".into());
    c.runtime_season = Some("winter".into());
    let stormy = scene::compose(ComposeInput {
        cfg: &c,
        local: now,
        hour_override: Some(12.0),
        live: None,
        season: seasons::parse(&c.effective_season(None)),
        weather_preview: c.effective_weather(None),
    });
    assert!(stormy.is_storm);
    assert_eq!(stormy.season, SeasonId::Winter);
}

// --- WeatherTests (76) ---

#[test]
fn wmo_codes_map_to_kind_by_day() {
    let rows = [
        (71, WeatherKind::Snow),
        (73, WeatherKind::Snow),
        (75, WeatherKind::Snow),
        (77, WeatherKind::Snow),
        (85, WeatherKind::Snow),
        (86, WeatherKind::Snow),
        (51, WeatherKind::Rain),
        (61, WeatherKind::Rain),
        (65, WeatherKind::Rain),
        (80, WeatherKind::Rain),
        (82, WeatherKind::Rain),
        (95, WeatherKind::Storm),
        (96, WeatherKind::Storm),
        (99, WeatherKind::Storm),
        (45, WeatherKind::Fog),
        (2, WeatherKind::Cloudy),
        (0, WeatherKind::Clear),
        (-1, WeatherKind::Clear),
        (1234, WeatherKind::Clear),
    ];
    assert_eq!(rows.len(), 19);
    for (code, kind) in rows {
        assert_eq!(weather::kind_of(code, true), kind, "{code}");
    }
}

#[test]
fn clear_or_unknown_codes_at_night_are_night() {
    for code in [0, 1234] {
        assert_eq!(weather::kind_of(code, false), WeatherKind::Night);
    }
}

#[test]
fn snow_codes_have_vietnamese_labels() {
    let rows = [
        (71, "Tuyết nhẹ"),
        (77, "Tuyết nhẹ"),
        (85, "Tuyết nhẹ"),
        (73, "Tuyết rơi"),
        (75, "Tuyết dày"),
        (86, "Tuyết dày"),
    ];
    for (code, vi) in rows {
        assert_eq!(weather::describe_vi(code, true), vi, "{code}");
    }
}

#[test]
fn every_code_has_a_label_and_no_snow_outside_snow_codes() {
    for code in [0, 3, 61, 95, 9999, -7] {
        assert!(!weather::describe_vi(code, true).trim().is_empty(), "{code}");
        assert!(!weather::describe_en(code, false).trim().is_empty(), "{code}");
        eqf(weather::snow_amount(code), 0.0);
    }
}

#[test]
fn snow_amount_grows_with_intensity() {
    assert!(weather::snow_amount(71) < weather::snow_amount(73));
    assert!(weather::snow_amount(73) < weather::snow_amount(75));
    for c in [71, 73, 75, 77, 85, 86] {
        let a = weather::snow_amount(c);
        assert!((0.01..=1.0).contains(&a), "{c} -> {a}");
    }
}

#[test]
fn good_response_is_parsed() {
    let d = Tmp::new("good");
    let ws = service(&d.0, Duration::from_secs(8), ok_json);
    let s = ws.fetch_safe(&weather::WeatherQuery::from_config(&coords_cfg()), t0());
    assert!(s.ok);
    assert!(s.error.is_none());
    assert_eq!(s.weather_code, 73);
    eqf(s.temperature_c, 27.5);
    assert_eq!(s.kind(), WeatherKind::Snow);
}

#[test]
fn http_errors_never_throw() {
    for code in [500u16, 502, 429, 404] {
        let d = Tmp::new("http");
        let ws = service(&d.0, Duration::from_secs(8), move |_u, _c| {
            Ok(HttpResponse { status: code, body: String::new() })
        });
        let s = ws.fetch_safe(&weather::WeatherQuery::from_config(&coords_cfg()), t0());
        assert!(!s.ok, "{code}");
        assert!(s.error.is_some(), "{code}");
    }
}

#[test]
fn offline_never_throws() {
    let d = Tmp::new("offline");
    let ws = service(&d.0, Duration::from_secs(8), |_u, _c| Err("No such host is known.".into()));
    let s = ws.fetch_safe(&weather::WeatherQuery::from_config(&coords_cfg()), t0());
    assert!(!s.ok);
    assert!(s.error.as_deref().unwrap_or("").contains("host"));
}

#[test]
fn timeout_never_throws() {
    let d = Tmp::new("timeout");
    let ws = service(&d.0, Duration::from_millis(200), |_u, cancel| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(30) {
            if cancel.load(Ordering::SeqCst) {
                return Err("A task was canceled.".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(HttpResponse { status: 200, body: GOOD_FORECAST.into() })
    });
    let sw = Instant::now();
    let s = ws.fetch_safe(&weather::WeatherQuery::from_config(&coords_cfg()), t0());
    assert!(!s.ok);
    assert!(s.error.is_some());
    assert!(sw.elapsed() < Duration::from_secs(10));
}

#[test]
fn invalid_json_never_throws() {
    let bodies = [
        "<html>Bad gateway</html>",
        "{}",
        "{\"current\":{}}",
        "{\"current\":{\"temperature_2m\":\"hot\",\"weather_code\":1}}",
        "",
    ];
    for body in bodies {
        let d = Tmp::new("badjson");
        let owned = body.to_string();
        let ws = service(&d.0, Duration::from_secs(8), move |_u, _c| {
            Ok(HttpResponse { status: 200, body: owned.clone() })
        });
        let s = ws.fetch_safe(&weather::WeatherQuery::from_config(&coords_cfg()), t0());
        assert!(!s.ok, "{body}");
        assert!(s.error.is_some(), "{body}");
    }
}

#[test]
fn failure_after_success_keeps_last_good_weather() {
    let d = Tmp::new("stale");
    let fail = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&fail);
    let ws = service(&d.0, Duration::from_secs(8), move |_u, _c| {
        if flag.load(Ordering::SeqCst) {
            Ok(HttpResponse { status: 500, body: String::new() })
        } else {
            Ok(HttpResponse { status: 200, body: GOOD_FORECAST.into() })
        }
    });
    let good = ws.fetch_safe(&weather::WeatherQuery::from_config(&coords_cfg()), t0());
    ws.set_latest(good);
    fail.store(true, Ordering::SeqCst);
    let s = ws.fetch_safe(&weather::WeatherQuery::from_config(&coords_cfg()), t0());
    assert!(s.ok);
    assert_eq!(s.weather_code, 73);
    assert!(s.error.is_some());
}

#[test]
fn corrupted_weather_cache_is_ignored() {
    let d = Tmp::new("cache");
    std::fs::write(d.file("weather-cache.json"), "{{{ broken").unwrap();
    let ws = service(&d.0, Duration::from_secs(8), ok_json);
    assert!(ws.latest().is_none());
}

#[test]
fn first_location_is_accepted() {
    let mut s = weather::LocationStabilizer::new();
    let (p, kept) = s.apply(10.82, 106.63, "HCMC", "VN", None);
    assert!(!kept);
    assert_eq!(p.name, "HCMC");
}

#[test]
fn small_move_is_accepted_immediately() {
    let mut s = weather::LocationStabilizer::new();
    s.apply(10.82, 106.63, "HCMC", "VN", None);
    let (p, kept) = s.apply(10.73, 106.72, "Quan 7", "VN", None);
    assert!(!kept);
    assert_eq!(p.name, "Quan 7");
}

#[test]
fn single_far_jump_is_ignored() {
    let mut s = weather::LocationStabilizer::new();
    s.apply(10.50, 107.17, "Ba Ria", "VN", None);
    let (p, kept) = s.apply(16.05, 108.20, "Da Nang", "VN", None);
    assert!(kept);
    assert_eq!(p.name, "Ba Ria");
}

#[test]
fn two_consecutive_far_hits_switch_location() {
    let mut s = weather::LocationStabilizer::new();
    s.apply(10.50, 107.17, "Ba Ria", "VN", None);
    s.apply(16.05, 108.20, "Da Nang", "VN", None);
    let (p, kept) = s.apply(16.05 + 0.01, 108.20, "Da Nang", "VN", None);
    assert!(!kept);
    assert_eq!(p.name, "Da Nang");
}

#[test]
fn flapping_far_hits_never_switch() {
    let mut s = weather::LocationStabilizer::new();
    s.apply(10.50, 107.17, "Ba Ria", "VN", None);
    for _ in 0..5 {
        let (p1, _) = s.apply(16.05, 108.20, "Da Nang", "VN", None);
        assert_eq!(p1.name, "Ba Ria");
        let (p2, _) = s.apply(21.03, 105.85, "Ha Noi", "VN", None);
        assert_eq!(p2.name, "Ba Ria");
    }
}

#[test]
fn seed_from_cache_is_respected() {
    let mut s = weather::LocationStabilizer::new();
    let seed = weather::Place { lat: 10.50, lon: 107.17, name: "Ba Ria".into(), country: "VN".into() };
    let (p, kept) = s.apply(16.05, 108.20, "Da Nang", "VN", Some(seed));
    assert!(kept);
    assert_eq!(p.name, "Ba Ria");
}

#[test]
fn distance_with_bad_coordinates_is_huge_not_nan() {
    let rows = [(f64::NAN, 0.0, 0.0, 0.0), (0.0, f64::INFINITY, 0.0, 0.0)];
    for (a, b, c, e) in rows {
        assert_eq!(weather::distance_km(a, b, c, e), f64::MAX);
    }
}

#[test]
fn distance_hcmc_to_vungtau_is_about_80km() {
    let d = weather::distance_km(10.82, 106.63, 10.35, 107.08);
    assert!((60.0..=80.0).contains(&d), "{d}");
}

#[test]
fn region_names_match() {
    let rows = [
        ("Ho Chi Minh City", "hcmc"),
        ("Thành phố Hồ Chí Minh", "hcmc"),
        ("Sài Gòn", "hcmc"),
        ("Thu Duc", "hcmc"),
        ("Ba Ria", "baria-vungtau"),
        ("Bà Rịa - Vũng Tàu", "baria-vungtau"),
        ("Vung Tau", "baria-vungtau"),
        ("Hà Nội", "hanoi"),
        ("Đà Nẵng", "danang-hoian"),
        ("Hoi An", "danang-hoian"),
        ("Tokyo", "tokyo"),
        ("Paris, France", "paris"),
    ];
    assert_eq!(rows.len(), 12);
    for (name, id) in rows {
        assert_eq!(regions::match_name(name).map(|r| r.id), Some(id), "{name}");
    }
}

#[test]
fn unknown_names_do_not_match() {
    for name in ["Atlantis", "", "   "] {
        assert!(regions::match_name(name).is_none(), "{name:?}");
    }
    // C# null is the same as an empty name.
    assert!(regions::match_name("").is_none());
}

#[test]
fn unknown_place_resolves_to_default_region() {
    let cfg = AppConfig::fresh();
    assert_eq!(
        regions::resolve(&cfg.region_mode, &cfg.weather_city, Some("Reykjavik"), 64.1, -21.9, true).id,
        regions::DEFAULT.id
    );
    assert_eq!(regions::resolve(&cfg.region_mode, &cfg.weather_city, None, 0.0, 0.0, false).id, regions::DEFAULT.id);
    assert_eq!(
        regions::resolve(&cfg.region_mode, &cfg.weather_city, Some("Ho Chi Minh City"), 10.8, 106.7, false).id,
        regions::DEFAULT.id
    );
}

#[test]
fn coordinates_resolve_when_name_is_unknown() {
    let cfg = AppConfig::fresh();
    assert_eq!(
        regions::resolve(&cfg.region_mode, &cfg.weather_city, Some("Phuong 12"), 10.80, 106.65, true).id,
        "hcmc"
    );
    assert_eq!(
        regions::resolve(&cfg.region_mode, &cfg.weather_city, Some("?"), 10.50, 107.17, true).id,
        "baria-vungtau"
    );
}

#[test]
fn manual_region_overrides_detected_place() {
    let mut cfg = AppConfig::new_raw();
    cfg.region_mode = "tokyo".into();
    cfg.normalize();
    assert_eq!(
        regions::resolve(&cfg.region_mode, &cfg.weather_city, Some("Ho Chi Minh City"), 10.8, 106.7, true).id,
        "tokyo"
    );
}

// --- V54ConfigTests (22) ---

const EFFECT_IDS: [&str; 11] = [
    "rain", "thunder", "wind", "traffic", "horns", "train", "airplane", "birds", "insects", "animals", "waves",
];

const OLD_CONFIG: &str = r#"{
  "configVersion": 51,
  "hotkey": "Ctrl+Alt+F8",
  "regionMode": "tokyo",
  "weatherPreview": "rain",
  "timeMode": "real",
  "trainCrossingMinutes": 2.5,
  "showWeatherHud": true,
  "autoUpdateEnabled": false,
  "startMinimized": true
}"#;

#[test]
fn old_config_migrates_keeps_user_choices_and_starts_silent() {
    let d = Tmp::new("old");
    let path = d.file("config.json");
    std::fs::write(&path, OLD_CONFIG).unwrap();
    let (cfg, err) = config::load_path(&path);
    assert!(err.is_none());
    assert_eq!(cfg.config_version, config::CURRENT_CONFIG_VERSION);
    assert_eq!(cfg.hotkey, "Ctrl+Alt+F8");
    assert_eq!(cfg.region_mode, "tokyo");
    assert_eq!(cfg.weather_preview, "rain");
    assert_eq!(cfg.time_mode, "real");
    eqf(cfg.train_crossing_minutes, 2.5);
    assert!(!cfg.auto_update_enabled);
    assert!(cfg.start_minimized);
    assert_eq!(cfg.sound_master_volume, 0);
    assert_eq!(cfg.sound_volumes.len(), EFFECT_IDS.len());
    for id in EFFECT_IDS {
        assert_eq!(cfg.sound_volumes[id], 0, "{id}");
    }
    assert_eq!(cfg.season, "summer");
    assert!(!cfg.season_cycle_enabled);
    assert!(cfg.weather_cycle_mode.is_none());
    assert!(cfg.sound_auto_mix);
    assert!(cfg.sound_manual.is_empty());
    assert!(cfg.show_icon_padding);
    assert!(!cfg.show_weather_hud);
    let json = std::fs::read_to_string(&path).unwrap();
    assert!(json.contains("soundVolumes"));
    assert!(json.contains(&format!("\"configVersion\": {}", config::CURRENT_CONFIG_VERSION)));
    let (again, err2) = config::load_path(&path);
    assert!(err2.is_none());
    assert_eq!(again.sound_master_volume, 0);
    assert_eq!(again.hotkey, "Ctrl+Alt+F8");
}

#[test]
fn migration_zeroes_stray_sound_values_in_an_older_file() {
    let d = Tmp::new("zero-sound");
    let path = d.file("config.json");
    std::fs::write(&path, "{ \"configVersion\": 51, \"soundMasterVolume\": 80, \"soundVolumes\": { \"rain\": 90, \"birds\": 40 } }").unwrap();
    let (cfg, _) = config::load_path(&path);
    assert_eq!(cfg.sound_master_volume, 0);
    for id in EFFECT_IDS {
        assert_eq!(cfg.sound_volumes[id], 0, "{id}");
    }
}

#[test]
fn config_without_a_version_number_also_migrates() {
    let d = Tmp::new("no-ver");
    let path = d.file("config.json");
    std::fs::write(&path, "{ \"fps\": 45 }").unwrap();
    let (cfg, err) = config::load_path(&path);
    assert!(err.is_none());
    assert_eq!(cfg.fps, 45);
    assert_eq!(cfg.config_version, config::CURRENT_CONFIG_VERSION);
    assert_eq!(cfg.sound_master_volume, 0);
}

#[test]
fn current_version_keeps_the_volumes_the_user_saved() {
    let d = Tmp::new("keep-vol");
    let path = d.file("config.json");
    let mut c = AppConfig::new_raw();
    c.config_version = config::CURRENT_CONFIG_VERSION;
    c.sound_master_volume = 60;
    c.season = "autumn".into();
    c.season_cycle_minutes = 12.0;
    c.weather_preview = "random".into();
    c.show_icon_padding = false;
    c.sound_auto_mix = false;
    c.sound_volumes.insert("rain".into(), 35);
    c.sound_volumes.insert("birds".into(), 70);
    config::save_path(&path, &c).unwrap();
    let (back, err) = config::load_path(&path);
    assert!(err.is_none());
    assert_eq!(back.sound_master_volume, 60);
    assert_eq!(back.sound_volumes["rain"], 35);
    assert_eq!(back.sound_volumes["birds"], 70);
    assert_eq!(back.sound_volumes["thunder"], 0);
    assert_eq!(back.season, "autumn");
    eqf(back.season_cycle_minutes, 12.0);
    assert_eq!(back.weather_preview, "random");
    assert!(!back.sound_auto_mix);
    assert!(!back.show_icon_padding);
}

#[test]
fn train_crossing_25_to_default_migration_only_applies_below_v51() {
    let d = Tmp::new("train25");
    let p1 = d.file("a.json");
    std::fs::write(&p1, "{ \"configVersion\": 0, \"trainCrossingMinutes\": 25 }").unwrap();
    eqf(config::load_path(&p1).0.train_crossing_minutes, 2.0);
    let p2 = d.file("b.json");
    std::fs::write(&p2, "{ \"configVersion\": 51, \"trainCrossingMinutes\": 25 }").unwrap();
    eqf(config::load_path(&p2).0.train_crossing_minutes, 25.0);
}

#[test]
fn fresh_defaults_have_every_volume_at_zero() {
    let mut cfg = AppConfig::new_raw();
    cfg.normalize();
    assert_eq!(cfg.sound_master_volume, 0);
    let mut keys: Vec<_> = cfg.sound_volumes.keys().cloned().collect();
    keys.sort();
    let mut ids: Vec<_> = EFFECT_IDS.iter().map(|s| (*s).to_string()).collect();
    ids.sort();
    assert_eq!(keys, ids);
    assert!(cfg.sound_volumes.values().all(|v| *v == 0));
    let mut effect_ids: Vec<_> = effects::IDS.iter().map(|s| (*s).to_string()).collect();
    effect_ids.sort();
    assert_eq!(ids, effect_ids);
    eqf(sounds::gain(0, 100), 0.0);
    eqf(sounds::gain(100, 0), 0.0);
    eqf(sounds::gain(100, 100), 1.0);
    let d = Tmp::new("none");
    let (loaded, err) = config::load_path(&d.file("none.json"));
    assert!(err.is_none());
    assert_eq!(loaded.sound_master_volume, 0);
}

#[test]
fn volumes_are_clamped_and_unknown_effects_dropped() {
    let mut cfg = AppConfig::new_raw();
    cfg.sound_master_volume = 250;
    cfg.sound_volumes.insert("rain".into(), 999);
    cfg.sound_volumes.insert("birds".into(), -20);
    cfg.sound_volumes.insert("kazoo".into(), 50);
    cfg.normalize();
    assert_eq!(cfg.sound_master_volume, 100);
    assert_eq!(cfg.sound_volumes["rain"], 100);
    assert_eq!(cfg.sound_volumes["birds"], 0);
    assert!(!cfg.sound_volumes.contains_key("kazoo"));
    assert_eq!(cfg.sound_volumes["wind"], 0);
}

#[test]
fn null_sound_dictionary_in_json_does_not_crash() {
    let d = Tmp::new("null-sound");
    let path = d.file("config.json");
    std::fs::write(&path, "{ \"configVersion\": 54, \"soundVolumes\": null, \"season\": null }").unwrap();
    let (cfg, err) = config::load_path(&path);
    assert!(err.is_none());
    assert!(cfg.sound_volumes.values().all(|v| *v == 0));
    assert_eq!(cfg.season, "summer");
}

#[test]
fn season_names_normalize() {
    let rows = [
        ("spring", "spring"),
        ("Mùa xuân", "spring"),
        ("mua thu", "autumn"),
        ("FALL", "autumn"),
        ("đông", "winter"),
        ("hè", "summer"),
        ("nonsense", "summer"),
        ("", "summer"),
    ];
    assert_eq!(rows.len(), 8);
    for (input, expected) in rows {
        assert_eq!(seasons::normalize(input), expected, "{input}");
    }
}

#[test]
fn choosing_snow_switches_the_season_to_winter() {
    let mut c = AppConfig::new_raw();
    c.season = "summer".into();
    c.normalize();
    c.apply_weather_override_selection("snow");
    assert_eq!(c.weather_preview, "snow");
    assert_eq!(c.season, "winter");
}

#[test]
fn other_weathers_do_not_touch_the_season() {
    for w in ["sunny", "cloudy", "rain", "storm", "night", "live"] {
        let mut c = AppConfig::new_raw();
        c.season = "autumn".into();
        c.normalize();
        c.apply_weather_override_selection(w);
        assert_eq!(c.season, "autumn", "{w}");
    }
}

#[test]
fn leaving_winter_while_snow_is_chosen_puts_the_weather_back_to_live() {
    let mut c = AppConfig::new_raw();
    c.normalize();
    c.apply_weather_override_selection("snow");
    c.apply_season_selection("summer");
    assert_eq!(c.season, "summer");
    assert_eq!(c.weather_preview, "live");
    c.apply_weather_override_selection("snow");
    c.apply_season_selection("winter");
    assert_eq!(c.weather_preview, "snow");
    c.apply_weather_override_selection("rain");
    c.apply_season_selection("spring");
    assert_eq!(c.weather_preview, "rain");
}

#[test]
fn cycle_settings_are_clamped() {
    let mut c = AppConfig::new_raw();
    c.season_cycle_minutes = -5.0;
    c.weather_cycle_minutes = f32::NAN;
    c.weather_cycle_random_min_minutes = 30.0;
    c.weather_cycle_random_max_minutes = 2.0;
    c.weather_cycle_mode = Some("RANDOM".into());
    c.normalize();
    eqf(c.season_cycle_minutes, 30.0);
    eqf(c.weather_cycle_random_minutes, 16.0);
    eqf(c.weather_cycle_random_min_minutes, 0.0);
    eqf(c.weather_cycle_random_max_minutes, 0.0);
    assert_eq!(c.weather_preview, "random");
    assert!(c.weather_cycle_mode.is_none());
    let mut d = AppConfig::new_raw();
    d.season_cycle_minutes = 99999.0;
    d.weather_cycle_mode = Some("weird".into());
    d.weather_preview = "rain".into();
    d.weather_cycle_random_minutes = 99999.0;
    d.normalize();
    eqf(d.season_cycle_minutes, config::MAX_SEASON_CYCLE_MINUTES);
    eqf(d.weather_cycle_random_minutes, config::MAX_WEATHER_CYCLE_MINUTES);
    assert_eq!(d.weather_preview, "rain");
    assert!(d.weather_cycle_mode.is_none());
}

#[test]
fn runtime_overrides_are_never_serialized() {
    let mut c = AppConfig::new_raw();
    c.runtime_weather = Some("storm".into());
    c.runtime_season = Some("winter".into());
    let json = config::to_pretty_json(&c);
    assert!(!json.to_ascii_lowercase().contains("runtime"), "{json}");
    assert_eq!(c.effective_weather(None), "storm");
    assert_eq!(c.effective_season(None), "winter");
    c.runtime_weather = None;
    c.runtime_season = None;
    assert_eq!(c.effective_weather(None), c.weather_preview.as_str());
    assert_eq!(c.effective_season(None), c.season);
}

#[test]
fn config_example_json_still_loads() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../config.example.json");
    assert!(example.exists(), "config.example.json is in the repo");
    let d = Tmp::new("example");
    let p = d.file("config.json");
    std::fs::copy(example, &p).unwrap();
    let (cfg, err) = config::load_path(&p);
    assert!(err.is_none());
    assert_eq!(cfg.sound_master_volume, 0);
}
