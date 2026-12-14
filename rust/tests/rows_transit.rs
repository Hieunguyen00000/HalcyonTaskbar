//! Row-for-row port of the v5.5.0 C# transit, ambient, lightning, and scenery tests.
//!
//! Not asserted here (no Windows audio device and no GDI+ bitmap to compare):
//! - `WaveOutEvent` / WASAPI handle. The open/close *decision* is asserted on `DeviceGate`.
//! - Pixel-identical match against the C# GDI+ frame. Diffs, cut-out alpha, coverage, and
//!   distinct hashes are asserted on the Rust buffer.
//! - The STA thread System.Drawing required. Rendering is the software diorama.

use halcyon::config::{self, AppConfig};
use halcyon::effects;
use halcyon::layout::{self, Rect};
use halcyon::lightning::{self, LightningSchedule, LightningStrike};
use halcyon::mixer::{self, AirplaneSource, AmbientEngine, AmbientMixer, SoundSource};
use halcyon::regions::{self, RegionProfile};
use halcyon::render::Diorama;
use halcyon::scene::{self, ComposeInput, SceneMood};
use halcyon::seasons::{self, SeasonId};
use halcyon::sounds;
use halcyon::time::CivilTime;
use halcyon::transit::{self, PlanePhase, TrainPhase};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const BAR_W: f32 = 1200.0;
const TRAIN_W: f32 = 141.0;
const STOP_LEFT: f32 = 700.0;
const RATE: f64 = 44100.0;

fn near(actual: f64, expected: f64, tol: f64) {
    assert!((actual - expected).abs() <= tol, "{actual} != {expected} (±{tol})");
}

fn train_table() -> [(i32, f64); 5] {
    transit::TRAIN_PLAN.map(|(p, f)| (p as i32, f))
}

fn train_frac(ph: TrainPhase) -> f64 {
    transit::TRAIN_PLAN.iter().find(|(p, _)| *p == ph).unwrap().1
}

fn train_start(ph: TrainPhase) -> f64 {
    transit::start_of(&train_table(), ph as usize)
}

fn mid_train(ph: TrainPhase) -> f64 {
    let mut acc = 0.0;
    for (id, fr) in train_table() {
        if id == ph as i32 {
            return acc + fr / 2.0;
        }
        acc += fr;
    }
    panic!("missing train phase");
}

fn plane_start(ph: PlanePhase) -> f64 {
    let mut acc = 0.0;
    for (p, f) in transit::PLANE_PLAN {
        if p == ph {
            return acc;
        }
        acc += f;
    }
    0.0
}

fn plane_frac(ph: PlanePhase) -> f64 {
    transit::PLANE_PLAN.iter().find(|(p, _)| *p == ph).unwrap().1
}

fn mood_of(cfg: &AppConfig, hour: f32) -> SceneMood {
    let season = seasons::parse(&cfg.season);
    let preview = cfg.weather_preview.clone();
    let minute = ((hour.fract() * 60.0).round() as u32).min(59);
    scene::compose(ComposeInput {
        cfg,
        local: CivilTime::new(2026, 6, 15, hour as u32, minute, 0),
        hour_override: Some(hour),
        live: None,
        season,
        weather_preview: &preview,
    })
}

fn fresh_mood(weather: &str, hour: f32, season: &str) -> (AppConfig, SceneMood) {
    let mut cfg = AppConfig::fresh();
    cfg.weather_preview = weather.into();
    cfg.season = season.into();
    cfg.time_mode = "real".into();
    cfg.normalize();
    let mood = mood_of(&cfg, hour);
    (cfg, mood)
}

fn region(id: &str) -> &'static RegionProfile {
    regions::ALL.iter().copied().find(|r| r.id == id).unwrap()
}

// ───────────────────────────── TransitCycleTests (16) ─────────────────────────────

#[test]
fn train_plan_covers_exactly_one_period_in_the_documented_order() {
    let sum: f64 = transit::TRAIN_PLAN.iter().map(|(_, f)| *f).sum();
    near(sum, 1.0, 1e-9);
    let order: Vec<_> = transit::TRAIN_PLAN.iter().map(|(p, _)| *p).collect();
    assert_eq!(
        order,
        vec![TrainPhase::Away, TrainPhase::Approach, TrainPhase::Alight, TrainPhase::Board, TrainPhase::Depart]
    );
    let mut seen = Vec::new();
    let mut p = 0.0;
    while p < 1.0 {
        let ph = transit::train_phase_at(p).0;
        if seen.last().copied() != Some(ph) {
            seen.push(ph);
        }
        p += 0.001;
    }
    assert_eq!(
        seen,
        vec![TrainPhase::Away, TrainPhase::Approach, TrainPhase::Alight, TrainPhase::Board, TrainPhase::Depart]
    );
}

#[test]
fn train_phase_durations_are_fractions_of_the_configured_period() {
    // InlineData 60 and 150.
    for period in [60.0_f64, 150.0] {
        let seconds = |ph: TrainPhase| train_frac(ph) * period;
        near(seconds(TrainPhase::Approach), 0.42 * period, 1e-6);
        near(seconds(TrainPhase::Alight) + seconds(TrainPhase::Board), 0.12 * period, 1e-6);
        near(seconds(TrainPhase::Depart), 0.42 * period, 1e-6);
        let mut p = transit::cycle(0.0, 0.04 * period + 0.5, period);
        assert_eq!(transit::train_phase_at(p).0, TrainPhase::Approach);
        p = transit::cycle(0.0, (0.46 + 0.01) * period, period);
        assert_eq!(transit::train_phase_at(p).0, TrainPhase::Alight);
        p = transit::cycle(0.0, (0.58 + 0.01) * period, period);
        assert_eq!(transit::train_phase_at(p).0, TrainPhase::Depart);
    }
}

#[test]
fn train_runs_longer_and_stops_shorter_than_in_v541() {
    let period = 120.0;
    let running = (train_frac(TrainPhase::Approach) + train_frac(TrainPhase::Depart)) * period;
    let standing = (train_frac(TrainPhase::Alight) + train_frac(TrainPhase::Board)) * period;
    near(running, 100.8, 1e-6);
    near(standing, 14.4, 1e-6);
    assert!(running > 91.2);
    assert!(standing < 24.0);
}

#[test]
fn train_slows_down_stops_at_the_platform_and_then_speeds_up() {
    let a0 = transit::start_of(&train_table(), 1);
    let a1 = a0 + transit::TRAIN_PLAN[1].1;
    let mut last_x = f32::MIN;
    let mut last_speed = f32::MAX;
    let mut p = a0 + 1e-6;
    while p < a1 {
        let s = transit::train_evaluate(p, BAR_W, TRAIN_W, STOP_LEFT);
        assert_eq!(s.phase, TrainPhase::Approach);
        assert!(s.x >= last_x);
        assert!(s.speed <= last_speed + 1e-6);
        assert!(s.x <= STOP_LEFT + 0.01);
        last_x = s.x;
        last_speed = s.speed;
        p += 0.002;
    }
    assert!(last_speed < 0.02);
    assert!(last_x >= STOP_LEFT - 3.0 && last_x <= STOP_LEFT + 0.01);

    for ph in [TrainPhase::Alight, TrainPhase::Board] {
        let mut t = 0.05_f32;
        while t < 1.0 {
            let p = transit::start_of(&train_table(), ph as usize) + train_frac(ph) * t as f64;
            let s = transit::train_evaluate(p, BAR_W, TRAIN_W, STOP_LEFT);
            assert_eq!(s.phase, ph);
            assert_eq!(s.x, STOP_LEFT);
            assert_eq!(s.speed, 0.0);
            t += 0.2;
        }
    }

    let d0 = transit::start_of(&train_table(), 4);
    let mut prev_x = STOP_LEFT;
    let mut prev_v = 0.0_f32;
    let mut prev_step = 0.0_f32;
    let mut p = d0 + 1e-6;
    while p < 1.0 {
        let s = transit::train_evaluate(p, BAR_W, TRAIN_W, STOP_LEFT);
        assert_eq!(s.phase, TrainPhase::Depart);
        assert!(s.x >= prev_x);
        assert!(s.speed >= prev_v);
        let step = s.x - prev_x;
        assert!(step >= prev_step - 0.01, "step {step} < {prev_step}");
        prev_x = s.x;
        prev_v = s.speed;
        prev_step = step;
        p += 0.004;
    }
    assert!(prev_x > BAR_W - 15.0);
    assert!(!transit::train_evaluate(0.01, BAR_W, TRAIN_W, STOP_LEFT).visible);
}

#[test]
fn train_doors_open_while_stopped_and_passengers_get_off_before_others_get_on() {
    let approach = transit::train_evaluate(mid_train(TrainPhase::Approach), BAR_W, TRAIN_W, STOP_LEFT);
    assert_eq!(approach.doors, 0.0);
    assert_eq!(approach.alighting, 0.0);
    assert_eq!(approach.boarding, 0.0);
    let alight = transit::train_evaluate(mid_train(TrainPhase::Alight), BAR_W, TRAIN_W, STOP_LEFT);
    assert_eq!(alight.doors, 1.0);
    assert!(alight.alighting >= 0.4 && alight.alighting <= 0.6);
    assert_eq!(alight.boarding, 0.0);
    let board = transit::train_evaluate(mid_train(TrainPhase::Board), BAR_W, TRAIN_W, STOP_LEFT);
    assert_eq!(board.doors, 1.0);
    assert_eq!(board.alighting, 1.0);
    assert!(board.boarding >= 0.4 && board.boarding <= 0.6);
    let depart = transit::train_evaluate(mid_train(TrainPhase::Depart), BAR_W, TRAIN_W, STOP_LEFT);
    assert_eq!(depart.doors, 0.0);
    assert_eq!(depart.boarding, 1.0);
    let b0 = train_start(TrainPhase::Board);
    let late = transit::train_evaluate(b0 + train_frac(TrainPhase::Board) * 0.99, BAR_W, TRAIN_W, STOP_LEFT);
    assert!(late.doors < 0.2);
    let opening = transit::train_evaluate(transit::train_stop_start() + 0.0005, BAR_W, TRAIN_W, STOP_LEFT);
    assert!(opening.doors < 0.2);
}

#[test]
fn passengers_walk_one_after_another_and_every_walk_finishes() {
    for n in 1..=6 {
        assert_eq!(transit::passenger_walk(0.0, 0, n), 0.0);
        for i in 0..n {
            assert_eq!(transit::passenger_walk(1.0, i, n), 1.0);
        }
    }
    assert!(transit::passenger_walk(0.2, 0, 6) > transit::passenger_walk(0.2, 5, 6));
}

#[test]
fn airplane_plan_has_only_three_airborne_phases_after_the_gap() {
    let order = [PlanePhase::Away, PlanePhase::Climb, PlanePhase::Cruise, PlanePhase::Descent];
    let sum: f64 = transit::PLANE_PLAN.iter().map(|(_, f)| *f).sum();
    near(sum, 1.0, 1e-9);
    let got: Vec<_> = transit::PLANE_PLAN.iter().map(|(p, _)| *p).collect();
    assert_eq!(got, order);
    let mut seen = Vec::new();
    let mut p = 0.0;
    while p < 1.0 {
        let ph = transit::plane_phase_at(p).0;
        if seen.last().copied() != Some(ph) {
            seen.push(ph);
        }
        p += 0.0005;
    }
    assert_eq!(seen, order);
}

#[test]
fn airplane_phase_timing_follows_the_configured_period() {
    for minutes in [1.0_f64, 3.0, 10.0] {
        let period = minutes * 60.0;
        let seconds = |ph: PlanePhase| plane_frac(ph) * period;
        near(seconds(PlanePhase::Climb), 0.28 * period, 1e-6);
        near(seconds(PlanePhase::Cruise), 0.24 * period, 1e-6);
        near(seconds(PlanePhase::Descent), 0.28 * period, 1e-6);
        near(period - seconds(PlanePhase::Away), 0.80 * period, 1e-6);
        near(transit::cycle(0.25, 0.25 * period, period), 0.5, 1e-9);
    }
}

#[test]
fn the_plane_appears_low_at_the_left_climbs_holds_and_descends_out_at_the_right() {
    let order = [PlanePhase::Away, PlanePhase::Climb, PlanePhase::Cruise, PlanePhase::Descent];
    for bar_w in [1200.0_f32, 700.0, 3840.0] {
        let mut seen = Vec::new();
        let mut prev_x = f32::MIN;
        let mut max_cruise = 0.0_f32;
        let mut min_cruise = f32::MAX;
        let mut first = None;
        let mut last = transit::plane_evaluate(0.0, bar_w);
        let mut p = 0.0;
        while p < 1.0 {
            let s = transit::plane_evaluate(p, bar_w);
            if seen.last().copied() != Some(s.phase) {
                seen.push(s.phase);
            }
            if !s.visible {
                assert_eq!(s.phase, PlanePhase::Away);
                p += 0.0005;
                continue;
            }
            if first.is_none() {
                first = Some(s);
            }
            last = s;
            assert!(s.alt > 0.0, "the plane never touches the ground");
            assert!(s.x >= prev_x - 0.001, "it never moves backwards");
            if prev_x > f32::MIN {
                assert!(s.x - prev_x < bar_w * 0.01, "no jumps");
            }
            prev_x = s.x;
            if s.phase == PlanePhase::Cruise {
                max_cruise = max_cruise.max(s.alt);
                min_cruise = min_cruise.min(s.alt);
            }
            p += 0.0005;
        }
        assert_eq!(seen, order);
        let first = first.unwrap();
        assert_eq!(first.phase, PlanePhase::Climb);
        assert!(first.x <= 0.0 && first.x >= -transit::PLANE_LEN);
        assert!(first.alt >= 3.0 && first.alt <= 7.0);
        assert!(min_cruise > transit::CRUISE_ALT - 1.0 && max_cruise < transit::CRUISE_ALT + 1.0);
        assert_eq!(last.phase, PlanePhase::Descent);
        assert!(last.x >= bar_w);
        assert!(last.alt >= 3.0 && last.alt <= 7.0);
    }
}

#[test]
fn climb_rises_and_descent_sinks_slowly_and_monotonically() {
    let mut prev = 0.0_f32;
    let mut t = 0.01_f32;
    while t < 1.0 {
        let s = transit::plane_evaluate(plane_start(PlanePhase::Climb) + 0.28 * t as f64, 1200.0);
        assert!(s.alt >= prev - 1e-4);
        prev = s.alt;
        assert!(s.pitch_deg >= 0.0 && s.pitch_deg <= 8.0);
        t += 0.01;
    }
    prev = f32::MAX;
    t = 0.01;
    while t < 1.0 {
        let s = transit::plane_evaluate(plane_start(PlanePhase::Descent) + 0.28 * t as f64, 1200.0);
        assert!(s.alt <= prev + 1e-4);
        prev = s.alt;
        assert!(s.pitch_deg >= -6.0 && s.pitch_deg <= 0.01);
        t += 0.01;
    }
    let (enter, cruise_start, descent_start, exit) = transit::plane_marks(1200.0);
    assert!(cruise_start > 1200.0 * 0.25 && descent_start < 1200.0 * 0.75 && descent_start > cruise_start);
    assert!(enter < 0.0 && exit > 1200.0);
}

#[test]
fn evaluate_survives_odd_input() {
    for p in [f64::NAN, f64::INFINITY, -3.7, 5.25] {
        let s = transit::plane_evaluate(p, BAR_W);
        assert!(s.x.is_finite());
        let t = transit::train_evaluate(p, BAR_W, TRAIN_W, STOP_LEFT);
        assert!(t.x.is_finite());
    }
    near(transit::cycle(f64::NAN, f64::NAN, f64::NAN), 0.0, 1e-9);
    let wrapped = transit::cycle(0.0, 12345.6, 0.0);
    assert!((0.0..0.999999).contains(&wrapped) || wrapped == 0.0);
    assert!(wrapped >= 0.0 && wrapped <= 0.999999);
}

// ───────────────────────────── TransitConfigTests (12) ─────────────────────────────

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("halcyon-rows-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn train_default_is_two_minutes_and_a_saved_value_is_never_overwritten() {
    assert!((AppConfig::fresh().train_crossing_minutes - 2.0).abs() < 1e-6);
    assert!((config::DEFAULT_TRAIN_CYCLE_MINUTES - 2.0).abs() < 1e-6);
    let dir = temp_dir("train-default");
    let (missing, err) = config::load_path(&dir.join("none.json"));
    assert!(err.is_none());
    assert!((missing.train_crossing_minutes - 2.0).abs() < 1e-6);
    let p0 = dir.join("a.json");
    std::fs::write(&p0, r#"{ "configVersion": 54 }"#).unwrap();
    assert!((config::load_path(&p0).0.train_crossing_minutes - 2.0).abs() < 1e-6);
    let rows = [
        ("b.json", 54, 1.0_f32),
        ("c.json", 55, 1.0),
        ("d.json", 53, 1.0),
        ("e.json", 54, 0.5),
        ("f.json", 55, 7.5),
        ("g.json", 51, 25.0),
    ];
    for (name, ver, val) in rows {
        let p = dir.join(name);
        std::fs::write(&p, format!(r#"{{ "configVersion": {ver}, "trainCrossingMinutes": {val} }}"#)).unwrap();
        assert!((config::load_path(&p).0.train_crossing_minutes - val).abs() < 1e-4, "{name}");
        assert!((config::load_path(&p).0.train_crossing_minutes - val).abs() < 1e-4, "{name} again");
    }
    let po = dir.join("old.json");
    std::fs::write(&po, r#"{ "configVersion": 0, "trainCrossingMinutes": 25 }"#).unwrap();
    assert!((config::load_path(&po).0.train_crossing_minutes - 2.0).abs() < 1e-4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn defaults_airplane_on_three_minutes_silent() {
    let mut c = AppConfig::fresh();
    c.normalize();
    assert!(c.show_airplane);
    assert!((c.airplane_cycle_minutes - 3.0).abs() < 1e-6);
    assert_eq!(config::CURRENT_CONFIG_VERSION, 56);
    assert_eq!(c.config_version, 56);
    assert!(effects::IDS.contains(&"airplane"));
    assert_eq!(c.sound_volumes["airplane"], 0);
    assert!(c.sound_volumes.values().all(|v| *v == 0));
}

#[test]
fn cycle_minutes_are_clamped() {
    let rows = [
        (0.0_f32, 3.0_f32),
        (-5.0, 3.0),
        (f32::NAN, 3.0),
        (0.1, 0.5),
        (2.0, 2.0),
        (9999.0, 240.0),
    ];
    for (input, expected) in rows {
        let mut c = AppConfig::fresh();
        c.airplane_cycle_minutes = input;
        c.normalize();
        assert!((c.airplane_cycle_minutes - expected).abs() < 1e-5, "{input} -> {}", c.airplane_cycle_minutes);
    }
}

#[test]
fn a_v54_file_from_before_the_airplane_gets_it_on_and_keeps_everything_else() {
    let dir = temp_dir("v54");
    let p = dir.join("config.json");
    std::fs::write(
        &p,
        r#"{ "configVersion": 54, "regionMode": "paris", "trainCrossingMinutes": 2, "soundMasterVolume": 70, "soundVolumes": { "rain": 40, "train": 25 }, "season": "autumn" }"#,
    )
    .unwrap();
    let c = config::load_path(&p).0;
    assert_eq!(c.config_version, config::CURRENT_CONFIG_VERSION);
    assert!(c.show_airplane);
    assert!((c.airplane_cycle_minutes - 3.0).abs() < 1e-4);
    assert_eq!(c.region_mode, "paris");
    assert!((c.train_crossing_minutes - 2.0).abs() < 1e-4);
    assert_eq!(c.season, "autumn");
    assert_eq!(c.sound_master_volume, 70);
    assert_eq!(c.sound_volumes["rain"], 40);
    assert_eq!(c.sound_volumes["train"], 25);
    assert_eq!(c.sound_volumes["airplane"], 0);
    let json = std::fs::read_to_string(&p).unwrap();
    assert!(json.contains("showAirplane"));
    assert!(json.contains("airplaneCycleMinutes"));
    assert!(json.contains("\"airplane\": 0"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pre_v54_file_is_silent_and_gets_the_airplane() {
    let dir = temp_dir("pre54");
    let p = dir.join("config.json");
    std::fs::write(&p, r#"{ "configVersion": 51, "trainCrossingMinutes": 4 }"#).unwrap();
    let c = config::load_path(&p).0;
    assert!(c.show_airplane);
    assert!((c.airplane_cycle_minutes - 3.0).abs() < 1e-4);
    assert!((c.train_crossing_minutes - 4.0).abs() < 1e-4);
    assert_eq!(c.sound_master_volume, 0);
    assert!(c.sound_volumes.values().all(|v| *v == 0));
    assert!(c.sound_volumes.contains_key("airplane"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_user_who_switched_the_airplane_off_keeps_it_off_after_a_later_load() {
    let dir = temp_dir("plane-off");
    let p = dir.join("config.json");
    let mut c = AppConfig::fresh();
    c.show_airplane = false;
    c.airplane_cycle_minutes = 7.5;
    c.config_version = config::CURRENT_CONFIG_VERSION;
    c.normalize();
    config::save_path(&p, &c).unwrap();
    let (back, err) = config::load_path(&p);
    assert!(err.is_none(), "{err:?}");
    assert!(!back.show_airplane);
    assert!((back.airplane_cycle_minutes - 7.5).abs() < 1e-4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn airplane_sound_is_silent_when_far_and_swells_with_thrust_and_proximity() {
    fn rms(prox: f32, thrust: f32) -> f64 {
        let mut src = AirplaneSource::standalone();
        src.proximity = prox;
        src.thrust = thrust;
        src.pan = 0.0;
        let mut l = vec![0.0_f32; 512];
        let mut r = vec![0.0_f32; 512];
        let mut e = 0.0_f64;
        let mut n = 0_i64;
        for k in 0..400 {
            l.fill(0.0);
            r.fill(0.0);
            src.render(&mut l, &mut r, 1.0, 0.0);
            if k >= 200 {
                for v in &l {
                    e += (*v as f64) * (*v as f64);
                    n += 1;
                }
            }
        }
        (e / n as f64).sqrt()
    }
    assert!(rms(0.0, 1.0) < 1e-6);
    assert!(rms(1.0, 1.0) > rms(1.0, 0.1));
    assert!(rms(1.0, 0.6) > rms(0.4, 0.6));
    let full = rms(1.0, 1.0);
    assert!(full > 0.001 && full < 1.5, "rms {full}");
    let (_, storm) = fresh_mood("storm", 12.0, "summer");
    let keys: Vec<_> = sounds::targets(&regions::DEFAULT, &storm, SeasonId::Summer).into_keys().collect();
    assert!(keys.contains(&"airplane"));
}

// ───────────────────────────── TransitRenderTests (18) ─────────────────────────────

fn cuts(spec: &str, h: i32) -> Vec<Rect> {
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

fn paint(cfg: &AppConfig, mood: &SceneMood, w: u32, h: u32, cut: &str, frames: i32, t0: f64, plane: Option<f64>, train: Option<f64>) -> Vec<u8> {
    let mut d = Diorama::new();
    d.debug_plane_cycle = plane;
    d.debug_train_cycle = train;
    let rects = cuts(cut, h as i32);
    let bar = Rect::new(0, 0, w as i32, h as i32);
    for i in 0..frames.max(1) {
        d.render(cfg, mood, "hcmc", t0 + i as f64 / 30.0, w, h, &rects, bar);
    }
    d.pixels().to_vec()
}

fn diff(a: &[u8], b: &[u8], h: usize, x0: usize, x1: usize) -> usize {
    let stride = a.len() / h;
    let mut n = 0;
    for y in 0..h {
        for x in x0..x1 {
            let i = y * stride + x * 4;
            let d = (a[i] as i32 - b[i] as i32).abs() + (a[i + 1] as i32 - b[i + 1] as i32).abs() + (a[i + 2] as i32 - b[i + 2] as i32).abs();
            if d > 24 {
                n += 1;
            }
        }
    }
    n
}

fn transit_cfg(plane: bool, train: bool, weather: &str, hour: f32) -> (AppConfig, SceneMood) {
    let mut cfg = AppConfig::fresh();
    cfg.region_mode = "hcmc".into();
    cfg.weather_preview = weather.into();
    cfg.time_mode = "real".into();
    cfg.show_airplane = plane;
    cfg.show_train = train;
    cfg.show_cyclist = false;
    cfg.show_ambient_details = false;
    cfg.normalize();
    let mood = mood_of(&cfg, hour);
    (cfg, mood)
}

fn plane_phases() -> Vec<(&'static str, f64)> {
    let rows = [
        (PlanePhase::Climb, 0.08_f64),
        (PlanePhase::Climb, 0.6),
        (PlanePhase::Cruise, 0.5),
        (PlanePhase::Descent, 0.4),
        (PlanePhase::Descent, 0.85),
    ];
    rows.iter()
        .map(|(ph, t)| {
            let name = match ph {
                PlanePhase::Climb if *t < 0.5 => "Climb0.08",
                PlanePhase::Climb => "Climb0.6",
                PlanePhase::Cruise => "Cruise0.5",
                PlanePhase::Descent if *t < 0.5 => "Descent0.4",
                _ => "Descent0.85",
            };
            let p = plane_start(*ph) + plane_frac(*ph) * t;
            (name, p)
        })
        .collect()
}

#[test]
fn every_airplane_phase_draws_the_plane_and_keeps_icon_cutouts_clear() {
    const W: u32 = 1200;
    const H: u32 = 48;
    const CUT: &str = "1180-1200";
    let (cfg_on, mood) = transit_cfg(true, false, "sunny", 12.0);
    for (name, p) in plane_phases() {
        let without = paint(&cfg_on, &mood, W, H, CUT, 3, 30.0, Some(0.05), None);
        let with = paint(&cfg_on, &mood, W, H, CUT, 3, 30.0, Some(p), None);
        assert!(diff(&without, &with, H as usize, 0, 1180) > 8, "{name}: nothing drawn for the airplane");
        let stride = with.len() / H as usize;
        for y in 0..H as usize {
            for x in 1180..W as usize {
                assert_eq!(with[y * stride + x * 4 + 3], 0, "{name} cutout {x},{y}");
            }
        }
    }
}

#[test]
fn the_airplane_is_hidden_in_the_away_phase_and_when_switched_off() {
    const W: u32 = 1200;
    const H: u32 = 48;
    const CUT: &str = "1180-1200";
    let (off_cfg, mood_off) = transit_cfg(false, false, "sunny", 12.0);
    let (on_cfg, mood_on) = transit_cfg(true, false, "sunny", 12.0);
    // Same clock and weather, so the only possible difference is the airplane.
    let off = paint(&off_cfg, &mood_off, W, H, CUT, 3, 30.0, None, None);
    let away = paint(&on_cfg, &mood_on, W, H, CUT, 3, 30.0, Some(0.05), None);
    assert_eq!(diff(&off, &away, H as usize, 0, W as usize), 0);
    let climbing = paint(&on_cfg, &mood_on, W, H, CUT, 3, 30.0, Some(plane_start(PlanePhase::Climb) + 0.1), None);
    assert!(diff(&away, &climbing, H as usize, 0, W as usize) > 20);
}

fn train_phase_rows() -> Vec<(&'static str, f64)> {
    let rows = [
        (TrainPhase::Approach, 0.35, "Approach0.35"),
        (TrainPhase::Approach, 0.95, "Approach0.95"),
        (TrainPhase::Alight, 0.4, "Alight0.4"),
        (TrainPhase::Alight, 0.8, "Alight0.8"),
        (TrainPhase::Board, 0.4, "Board0.4"),
        (TrainPhase::Board, 0.8, "Board0.8"),
        (TrainPhase::Depart, 0.2, "Depart0.2"),
        (TrainPhase::Depart, 0.55, "Depart0.55"),
    ];
    rows.iter().map(|(ph, t, name)| (*name, train_start(*ph) + train_frac(*ph) * t)).collect()
}

#[test]
fn every_train_phase_draws_the_train_and_keeps_icon_cutouts_clear() {
    const W: u32 = 1200;
    const H: u32 = 48;
    const CUT: &str = "0-90,420-760,980-1200";
    let (off_cfg, mood) = transit_cfg(false, false, "sunny", 12.0);
    let (on_cfg, _) = transit_cfg(false, true, "sunny", 12.0);
    for (name, p) in train_phase_rows() {
        let without = paint(&off_cfg, &mood, W, H, CUT, 3, 30.0, None, None);
        let with = paint(&on_cfg, &mood, W, H, CUT, 3, 30.0, None, Some(p));
        assert!(diff(&without, &with, H as usize, 0, W as usize) > 30, "{name}: nothing drawn for the train");
        let stride = with.len() / H as usize;
        for (a, b) in [(0, 90), (420, 760), (980, 1200)] {
            for y in 0..H as usize {
                for x in a..b {
                    assert_eq!(with[y * stride + x * 4 + 3], 0, "{name} cutout {x}");
                }
            }
        }
    }
}

#[test]
fn the_train_stands_at_a_platform_with_passengers_that_move() {
    const W: u32 = 1200;
    const H: u32 = 48;
    const CUT: &str = "0-90,420-760,980-1200";
    let (cfg, mood) = transit_cfg(false, true, "sunny", 12.0);
    let a0 = train_start(TrainPhase::Alight);
    let fr = train_frac(TrainPhase::Alight);
    let early = paint(&cfg, &mood, W, H, CUT, 3, 30.0, None, Some(a0 + fr * 0.2));
    let mid = paint(&cfg, &mood, W, H, CUT, 3, 30.0, None, Some(a0 + fr * 0.5));
    let late = paint(&cfg, &mood, W, H, CUT, 3, 30.0, None, Some(a0 + fr * 0.9));
    assert!(diff(&early, &mid, H as usize, 0, W as usize) > 3);
    assert!(diff(&mid, &late, H as usize, 0, W as usize) > 3);
    let closed = paint(&cfg, &mood, W, H, CUT, 3, 30.0, None, Some(train_start(TrainPhase::Depart) + 0.01));
    assert!(diff(&mid, &closed, H as usize, 0, W as usize) > 40);
}

#[test]
fn the_station_stays_drawn_across_the_whole_train_cycle_including_when_the_train_is_off_screen() {
    const W: u32 = 1200;
    const H: u32 = 48;
    const CUT: &str = "0-90,420-760,980-1200";
    let (off_cfg, mood) = transit_cfg(false, false, "sunny", 12.0);
    let (on_cfg, _) = transit_cfg(false, true, "sunny", 12.0);
    let off = paint(&off_cfg, &mood, W, H, CUT, 3, 30.0, None, None);
    let away_p = train_start(TrainPhase::Away) + train_frac(TrainPhase::Away) * 0.5;
    let away = paint(&on_cfg, &mood, W, H, CUT, 3, 30.0, None, Some(away_p));
    assert!(diff(&off, &away, H as usize, 0, W as usize) > 30, "station missing while the train is away");

    let phases = [TrainPhase::Away, TrainPhase::Approach, TrainPhase::Alight, TrainPhase::Board, TrainPhase::Depart];
    let mut points = Vec::new();
    for ph in phases {
        for t in [0.05_f64, 0.5, 0.95] {
            points.push((format!("{ph:?}@{t}"), train_start(ph) + train_frac(ph) * t));
        }
    }
    points.push(("Depart@end".into(), train_start(TrainPhase::Depart) + train_frac(TrainPhase::Depart) * 0.995));
    for (name, p) in &points {
        let frame = paint(&on_cfg, &mood, W, H, CUT, 3, 30.0, None, Some(*p));
        assert!(diff(&off, &frame, H as usize, 0, W as usize) > 30, "{name}: station missing at p={p:.4}");
    }
    const PLAT_L: usize = 171;
    const PLAT_R: usize = 339;
    let late_depart = train_start(TrainPhase::Depart) + train_frac(TrainPhase::Depart) * 0.85;
    let departed = paint(&on_cfg, &mood, W, H, CUT, 3, 30.0, None, Some(late_depart));
    assert!(
        diff(&away, &departed, H as usize, PLAT_L, PLAT_R) < 8,
        "station moved or vanished after the train left the platform"
    );
}

#[test]
fn a_narrow_bar_with_small_gaps_still_shows_the_plane() {
    const W: u32 = 700;
    const H: u32 = 48;
    const CUT: &str = "0-80,130-280,330-700";
    let (off_cfg, mood) = transit_cfg(false, false, "sunny", 12.0);
    let (on_cfg, _) = transit_cfg(true, false, "sunny", 12.0);
    let off = paint(&off_cfg, &mood, W, H, CUT, 3, 30.0, None, None);
    let mut p_vis = -1.0;
    let mut p = 0.0;
    while p < 1.0 {
        let s = transit::plane_evaluate(p, W as f32);
        if s.visible && ((s.x > 95.0 && s.x < 115.0) || (s.x > 295.0 && s.x < 315.0)) {
            p_vis = p;
            break;
        }
        p += 0.002;
    }
    assert!(p_vis > 0.0, "the flight path never crosses a free gap");
    let on = paint(&on_cfg, &mood, W, H, CUT, 3, 30.0, Some(p_vis), None);
    assert!(diff(&off, &on, H as usize, 0, W as usize) > 10);
    let away_on = paint(&on_cfg, &mood, W, H, CUT, 3, 30.0, Some(0.05), None);
    assert_eq!(diff(&off, &away_on, H as usize, 0, W as usize), 0);
}

#[test]
fn night_scenes_light_up_the_plane_and_the_train() {
    const W: u32 = 1200;
    const H: u32 = 48;
    const CUT: &str = "0-90,420-760,980-1200";
    let plane_p = plane_start(PlanePhase::Cruise) + 0.4;
    let train_p = transit::train_stop_start() + 0.02;
    let (day_cfg, day_mood) = transit_cfg(true, true, "sunny", 12.0);
    let (night_cfg, night_mood) = transit_cfg(true, true, "night", 22.0);
    let day = paint(&day_cfg, &day_mood, W, H, CUT, 3, 30.0, Some(plane_p), Some(train_p));
    let night = paint(&night_cfg, &night_mood, W, H, CUT, 3, 30.0, Some(plane_p), Some(train_p));
    assert!(diff(&day, &night, H as usize, 0, W as usize) > 2000);
}

// ───────────────────────────── NoRunwayRoadTests (4) ─────────────────────────────

fn run_road(region_id: &str, airplane: bool) -> (Vec<(f32, f32, i32)>, usize) {
    let mut cfg = AppConfig::fresh();
    cfg.region_mode = region_id.into();
    cfg.weather_preview = "sunny".into();
    cfg.time_mode = "real".into();
    cfg.show_airplane = airplane;
    cfg.show_cyclist = true;
    cfg.normalize();
    let mood = mood_of(&cfg, 12.0);
    let mut d = Diorama::new();
    let w = 1200_u32;
    let h = 48_u32;
    let bar = Rect::new(0, 0, w as i32, h as i32);
    let mut seen = Vec::new();
    let mut n = 0_usize;
    let mut t = 10.0_f64;
    while t < 10.0 + 120.0 {
        d.render(&cfg, &mood, region_id, t, w, h, &[], bar);
        seen.extend(d.road_extents());
        n += 1;
        t += 0.25;
    }
    (seen, n)
}

#[test]
fn road_traffic_is_identical_with_the_airplane_on_or_off() {
    for region_id in ["hcmc", "newyork", "default"] {
        let (on, frames) = run_road(region_id, true);
        let (off, _) = run_road(region_id, false);
        assert!(frames > 400, "{region_id} frames {frames}");
        assert!(!on.is_empty(), "{region_id}");
        assert_eq!(off, on, "{region_id}");
        assert!(on.iter().any(|e| e.1 > 98.0 && e.0 < 98.0 + 96.0), "{region_id} never uses the old runway strip");
    }
}

#[test]
fn the_train_platform_uses_the_widest_span_without_a_runway_gap() {
    let spans = [(98.0_f32, 412.0_f32), (768.0, 972.0)];
    assert_eq!(transit::station_span(&spans, 1200.0), (98.0, 412.0));
    assert_eq!(transit::station_span(&[], 1200.0), (0.0, 1200.0));
}

// ───────────────────────────── AmbientSoundTests (35) ─────────────────────────────

fn vol_map(fill: impl Fn(&str) -> i32) -> BTreeMap<String, i32> {
    effects::IDS.iter().map(|id| ((*id).to_string(), fill(id))).collect()
}

fn only_vol(id: &str, v: i32) -> BTreeMap<String, i32> {
    vol_map(|k| if k == id { v } else { 0 })
}

fn scene_rows(level: f32, aux: f32) -> Vec<(&'static str, f32, f32)> {
    effects::IDS.iter().copied().map(|id| (id, level, aux)).collect()
}

fn render_mixer(m: &mut AmbientMixer, frames: usize, chunk: usize) -> Vec<f32> {
    let mut all = vec![0.0_f32; frames * 2];
    let mut done = 0;
    let mut buf = vec![0.0_f32; chunk * 2];
    while done < frames {
        let n = chunk.min(frames - done);
        m.read(&mut buf[..n * 2]);
        all[done * 2..(done + n) * 2].copy_from_slice(&buf[..n * 2]);
        done += n;
    }
    all
}

fn rms_from(x: &[f32], from: usize) -> f64 {
    if from >= x.len() {
        return 0.0;
    }
    let s: f64 = x[from..].iter().map(|v| (*v as f64) * (*v as f64)).sum();
    (s / (x.len() - from) as f64).sqrt()
}

#[test]
fn mixer_is_exactly_silent_when_all_volumes_are_zero_and_does_no_work() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(0, Some(&vol_map(|_| 0)));
    m.set_scene(&scene_rows(1.0, 0.5));
    let x = render_mixer(&mut m, 48_000 * 2, 4096);
    assert!(x.iter().all(|v| *v == 0.0));
    for id in effects::IDS {
        assert_eq!(m.render_calls(id), 0, "{id}");
    }
    assert!(!m.wants_audio());
    assert!(!m.has_activity());
}

#[test]
fn master_up_with_every_effect_at_zero_is_silent() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(100, Some(&vol_map(|_| 0)));
    m.set_scene(&scene_rows(1.0, 0.5));
    assert!(render_mixer(&mut m, 48_000, 4096).iter().all(|v| *v == 0.0));
    assert!(!m.wants_audio());
}

#[test]
fn effects_up_with_master_at_zero_is_silent() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(0, Some(&vol_map(|_| 100)));
    m.set_scene(&scene_rows(1.0, 0.5));
    assert!(render_mixer(&mut m, 48_000, 4096).iter().all(|v| *v == 0.0));
}

#[test]
fn missing_volume_entries_count_as_zero() {
    let mut m = AmbientMixer::studio();
    let mut only = BTreeMap::new();
    only.insert("rain".into(), 100);
    m.set_volume_map(100, Some(&only));
    m.set_scene(&scene_rows(1.0, 0.5));
    render_mixer(&mut m, 48_000 * 3, 4096);
    assert!(m.render_calls("rain") > 0);
    assert_eq!(m.render_calls("birds"), 0);
    m.set_volume_map(100, None);
    assert!(!m.wants_audio());
}

#[test]
fn only_the_effect_with_volume_is_rendered() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(100, Some(&only_vol("waves", 100)));
    m.set_scene(&scene_rows(1.0, 0.5));
    render_mixer(&mut m, 48_000 * 3, 4096);
    for id in effects::IDS {
        assert_eq!(m.render_calls(id) > 0, id == "waves", "{id}");
    }
}

#[test]
fn each_effect_is_audible_finite_and_within_range() {
    for id in ["rain", "thunder", "wind", "traffic", "horns", "birds", "insects", "animals", "waves"] {
        let mut m = AmbientMixer::studio();
        m.set_volume_map(100, Some(&only_vol(id, 100)));
        m.set_scene(&scene_rows(1.0, 0.5));
        if id == "thunder" {
            m.strike(LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: 0.2 }, 0.0);
        }
        let x = render_mixer(&mut m, 48_000 * 25, 4096);
        assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{id}");
        let level = rms_from(&x, 48_000 * 2);
        assert!(level > 0.002, "{id} is silent ({level})");
    }
}

#[test]
fn train_is_audible_only_while_it_passes_and_pans() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(100, Some(&only_vol("train", 100)));
    m.set_scene(&scene_rows(1.0, 0.5));
    m.train().set_proximity(0.0);
    m.train().set_pan(0.0);
    let far = render_mixer(&mut m, 48_000 * 4, 4096);
    m.train().set_proximity(1.0);
    m.train().set_pan(-0.85);
    let left = render_mixer(&mut m, 48_000 * 3, 4096);
    let mut l = 0.0_f64;
    let mut r = 0.0_f64;
    let frames = left.len() / 2;
    for i in 48_000..frames {
        l += (left[i * 2] as f64) * (left[i * 2] as f64);
        r += (left[i * 2 + 1] as f64) * (left[i * 2 + 1] as f64);
    }
    let near_rms = rms_from(&left, 48_000 * 2);
    let far_rms = rms_from(&far, 48_000 * 2);
    assert!(near_rms > far_rms * 1.5 || near_rms > 0.003, "near {near_rms} far {far_rms}");
    assert!(l > r * 1.5, "train panned left should be louder in the left channel ({l} vs {r})");
}

#[test]
fn train_proximity_is_bell_shaped() {
    assert_eq!(sounds::vehicle_proximity(-0.1), 0.0);
    assert_eq!(sounds::vehicle_proximity(1.1), 0.0);
    assert!((sounds::vehicle_proximity(0.0) - 0.0).abs() < 1e-3);
    assert!((sounds::vehicle_proximity(1.0) - 0.0).abs() < 1e-3);
    assert!((sounds::vehicle_proximity(0.5) - 1.0).abs() < 1e-3);
    assert!(sounds::vehicle_proximity(0.25) < sounds::vehicle_proximity(0.4));
    assert!(sounds::vehicle_proximity(0.75) < sounds::vehicle_proximity(0.6));
}

#[test]
fn output_does_not_depend_on_how_the_device_asks_for_it() {
    fn run(chunk: usize) -> Vec<f32> {
        let mut m = AmbientMixer::studio();
        m.set_volume_map(80, Some(&vol_map(|_| 70)));
        m.set_scene(&scene_rows(0.8, 0.4));
        m.strike(LightningStrike { id: 1, time: 0.0, x01: 0.3, distance: 0.5 }, 0.0);
        render_mixer(&mut m, 48_000 * 6, chunk)
    }
    let a = run(8000);
    let b = run(333);
    let c = run(1);
    assert_eq!(a.len(), b.len());
    for i in 0..a.len() {
        assert_eq!(a[i], b[i], "chunk mismatch at {i}");
        if i < 40_000 {
            assert_eq!(a[i], c[i], "sample mismatch at {i}");
        }
    }
}

#[test]
fn continuous_beds_have_no_clicks_or_loop_seams() {
    for id in ["rain", "wind", "waves", "traffic"] {
        let mut m = AmbientMixer::studio();
        m.set_volume_map(100, Some(&only_vol(id, 100)));
        m.set_scene(&scene_rows(1.0, 0.5));
        let x = render_mixer(&mut m, 48_000 * 40, 1000);
        let mut max_jump = 0.0_f32;
        let frames = x.len() / 2;
        for i in 48_000 * 3..frames - 1 {
            max_jump = max_jump.max((x[(i + 1) * 2] - x[i * 2]).abs());
        }
        let limit = if id == "rain" { 1.6 } else { 0.6 };
        assert!(max_jump < limit, "{id}: sample jump {max_jump}");
        let mut w = Vec::new();
        for s in 3..39 {
            w.push(rms_from(&x[s * 96_000..(s + 1) * 96_000], 0));
        }
        let min = w.iter().cloned().fold(f64::MAX, f64::min);
        let max = w.iter().cloned().fold(0.0_f64, f64::max);
        assert!(max / min.max(1e-6) < 10.0, "{id}: loudness varies too much ({min:.3}..{max:.3})");
    }
}

#[test]
fn pausing_fades_everything_to_silence_and_resuming_brings_it_back() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(100, Some(&vol_map(|_| 100)));
    m.set_scene(&scene_rows(1.0, 0.5));
    render_mixer(&mut m, 48_000 * 5, 4096);
    assert!(m.wants_audio());
    m.set_paused(true);
    assert!(!m.wants_audio());
    let tail = render_mixer(&mut m, 48_000 * 3, 4096);
    assert!(rms_from(&tail, tail.len() - 9600) < 1e-4, "silent after the fade");
    assert!(!m.has_activity());
    let calls: u64 = effects::IDS.iter().map(|id| m.render_calls(id)).sum();
    render_mixer(&mut m, 48_000, 4096);
    let calls2: u64 = effects::IDS.iter().map(|id| m.render_calls(id)).sum();
    assert_eq!(calls, calls2);
    m.set_paused(false);
    let back = render_mixer(&mut m, 48_000 * 4, 4096);
    assert!(rms_from(&back, back.len() - 48_000) > 0.002);
}

#[test]
fn volume_changes_are_smoothed_not_stepped() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(100, Some(&only_vol("wind", 100)));
    m.set_scene(&scene_rows(1.0, 0.5));
    render_mixer(&mut m, 48_000 * 4, 4096);
    m.set_volume_map(100, Some(&only_vol("wind", 0)));
    let x = render_mixer(&mut m, 4800, 100);
    let mut max_jump = 0.0_f32;
    for i in 0..4799 {
        max_jump = max_jump.max((x[(i + 1) * 2] - x[i * 2]).abs());
    }
    assert!(max_jump < 0.3, "jump {max_jump}");
}

#[test]
fn soundscape_always_lists_every_effect_within_0_to_1() {
    let mut ids: Vec<_> = effects::IDS.to_vec();
    ids.sort();
    for reg in regions::ALL {
        for w in ["sunny", "cloudy", "rain", "storm", "snow", "night"] {
            for season in seasons::ALL {
                for h in [3.0_f32, 7.0, 12.0, 18.0, 22.0] {
                    let (_, mood) = fresh_mood(w, h, season.id());
                    let t = sounds::targets(reg, &mood, season);
                    let mut keys: Vec<_> = t.keys().copied().collect();
                    keys.sort();
                    assert_eq!(keys, ids, "{} {w} {:?} {h}", reg.id, season);
                    for v in t.values() {
                        assert!(v.level >= 0.0 && v.level <= 1.0, "{} {w} level {}", reg.id, v.level);
                        assert!(v.aux >= 0.0 && v.aux <= 1.0, "{} {w} aux {}", reg.id, v.aux);
                    }
                }
            }
        }
    }
}

#[test]
fn rain_and_thunder_follow_the_weather() {
    let hcmc = region("hcmc");
    let at = |w: &str| sounds::targets(hcmc, &fresh_mood(w, 12.0, "summer").1, SeasonId::Summer);
    assert_eq!(at("sunny")["rain"].level, 0.0);
    assert!(at("rain")["rain"].level > 0.3);
    assert_eq!(at("rain")["thunder"].level, 0.0);
    assert!(at("storm")["thunder"].level > 0.5);
    assert!(at("storm")["wind"].level > at("sunny")["wind"].level);
}

#[test]
fn waves_belong_to_the_coast_and_traffic_to_the_city() {
    let m = fresh_mood("sunny", 12.0, "summer").1;
    let lvl = |id: &str, sound: &str| sounds::targets(region(id), &m, SeasonId::Summer)[sound].level;
    assert!(lvl("baria-vungtau", "waves") > 0.4);
    assert!(lvl("sydney", "waves") > 0.4);
    assert!(lvl("hanoi", "waves") < 0.2);
    assert!(lvl("newyork", "traffic") > lvl("default", "traffic") + 0.3);
    let morning = fresh_mood("sunny", 8.0, "summer").1;
    assert!(sounds::targets(region("hcmc"), &morning, SeasonId::Summer)["horns"].level > 0.5);
    assert!(sounds::targets(region("tokyo"), &morning, SeasonId::Summer)["horns"].level < 0.15);
}

#[test]
fn traffic_peaks_at_rush_hour_and_sleeps_at_night() {
    assert!(sounds::traffic_of_day(8.0) > 0.6);
    assert!(sounds::traffic_of_day(17.5) > 0.8);
    assert!(sounds::traffic_of_day(3.0) < 0.3);
    let hn = region("hanoi");
    let rush = sounds::targets(hn, &fresh_mood("sunny", 17.5, "summer").1, SeasonId::Summer)["traffic"].level;
    let night = sounds::targets(hn, &fresh_mood("sunny", 3.0, "summer").1, SeasonId::Summer)["traffic"].level;
    assert!(rush > night * 2.0, "rush {rush} night {night}");
}

#[test]
fn birds_by_day_insects_by_night_and_seasons_change_the_mix() {
    let def = region("default");
    let day = sounds::targets(def, &fresh_mood("sunny", 9.0, "summer").1, SeasonId::Summer);
    let night = sounds::targets(def, &fresh_mood("night", 23.0, "summer").1, SeasonId::Summer);
    assert!(day["birds"].level > night["birds"].level * 2.0);
    assert!(night["insects"].level > day["insects"].level);
    assert!(day["insects"].aux > night["insects"].aux);
    let winter = sounds::targets(def, &fresh_mood("sunny", 9.0, "winter").1, SeasonId::Winter);
    let spring = sounds::targets(def, &fresh_mood("sunny", 9.0, "spring").1, SeasonId::Spring);
    assert!(spring["birds"].level > winter["birds"].level * 2.0);
    assert!(winter["insects"].level < 0.1);
    let rain = sounds::targets(def, &fresh_mood("rain", 9.0, "summer").1, SeasonId::Summer);
    assert!(rain["birds"].level < day["birds"].level * 0.5);
    let country = sounds::targets(def, &fresh_mood("night", 23.0, "summer").1, SeasonId::Summer)["animals"].level;
    let nyc = sounds::targets(region("newyork"), &fresh_mood("night", 23.0, "summer").1, SeasonId::Summer)["animals"].level;
    assert!(country > nyc);
}

#[test]
fn trains_follow_the_region_trait() {
    let m = fresh_mood("sunny", 12.0, "summer").1;
    let tokyo = sounds::targets(region("tokyo"), &m, SeasonId::Summer)["train"].level;
    let coast = sounds::targets(region("baria-vungtau"), &m, SeasonId::Summer)["train"].level;
    assert!(tokyo > coast);
    assert!(tokyo > 0.5);
}

#[test]
fn every_region_has_a_distinct_sound_profile_entry() {
    let unknown = sounds::traits("__unknown__");
    for r in regions::ALL.iter().copied().filter(|r| r.id != "default") {
        assert_ne!(sounds::traits(r.id), unknown, "{}", r.id);
    }
}

#[test]
fn engine_with_zero_volumes_never_opens_an_audio_device() {
    // The WASAPI handle itself is not opened. The gate is the decision the C# engine makes before EnsureDevice.
    let mut sched = LightningSchedule::new(1);
    let mut e = AmbientEngine::new(&mut sched);
    let cfg = AppConfig::fresh();
    let reg = region("hcmc");
    let (_, mood) = fresh_mood("rain", 12.0, "summer");
    for i in 0..50 {
        e.update(&cfg, reg, &mood, SeasonId::Summer, true, i as f64);
    }
    assert!(!e.device_open());
    assert!(!e.with_mixer(|m| m.wants_audio()));
    e.dispose(&mut sched);
}

#[test]
fn engine_is_inert_after_dispose_and_dispose_is_idempotent() {
    let mut sched = LightningSchedule::new(2);
    let mut e = AmbientEngine::new(&mut sched);
    let mut cfg = AppConfig::fresh();
    cfg.sound_master_volume = 100;
    cfg.sound_volumes.insert("rain".into(), 100);
    cfg.normalize();
    e.dispose(&mut sched);
    e.dispose(&mut sched);
    let reg = region("hcmc");
    let (_, mood) = fresh_mood("rain", 12.0, "summer");
    e.update(&cfg, reg, &mood, SeasonId::Summer, true, 0.0);
    assert!(!e.device_open());
}

#[test]
fn disabling_effects_pauses_the_mixer() {
    let mut sched = LightningSchedule::new(3);
    let mut e = AmbientEngine::new(&mut sched);
    let mut cfg = AppConfig::fresh();
    cfg.sound_master_volume = 0;
    cfg.normalize();
    let reg = region("hcmc");
    let (_, mood) = fresh_mood("rain", 12.0, "summer");
    e.update(&cfg, reg, &mood, SeasonId::Summer, false, 0.0);
    assert!(e.with_mixer(|m| m.is_paused()));
    e.update(&cfg, reg, &mood, SeasonId::Summer, true, 1.0);
    assert!(!e.with_mixer(|m| m.is_paused()));
    e.dispose(&mut sched);
}

#[test]
fn only_the_credited_cc0_recordings_are_embedded_and_the_size_stays_small() {
    let expected = [
        "birds", "cicadas", "crickets", "dog", "frogs1", "frogs2", "horn", "rain", "rooster", "thunder1", "thunder2", "thunder3",
        "thunder4", "thunder5", "thunder6", "thunder7", "thunder8", "traffic", "trainhorn", "waves",
    ];
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/Sounds");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().trim_end_matches(".ogg").to_string())
        .filter(|n| n != "." && n != "..")
        .collect();
    names.sort();
    assert_eq!(names, expected);
    let mut total = 0_u64;
    for n in expected {
        let len = std::fs::metadata(dir.join(format!("{n}.ogg"))).unwrap().len();
        assert!(len >= 5_000 && len <= 700_000, "{n} {len}");
        total += len;
    }
    assert!(total >= 1_000_000 && total <= 4_800_000, "total {total}");

    let src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src");
    let audio_ext = [".wav", ".mp3", ".ogg", ".opus", ".flac", ".m4a", ".aac"];
    let mut stray = Vec::new();
    fn walk(dir: &std::path::Path, audio_ext: &[&str], stray: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name == "obj" || name == "bin" {
                continue;
            }
            if p.is_dir() {
                walk(&p, audio_ext, stray);
            } else if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                let dot = format!(".{ext}").to_lowercase();
                if audio_ext.contains(&dot.as_str()) {
                    let parent = p.parent().and_then(|d| d.file_name()).and_then(|s| s.to_str()).unwrap_or("");
                    if !(dot == ".ogg" && parent == "Sounds") {
                        stray.push(p);
                    }
                }
            }
        }
    }
    walk(&src, &audio_ext, &mut stray);
    assert!(stray.is_empty(), "stray audio {stray:?}");
    let proj = std::fs::read_to_string(src.join("AudioTaskbar.csproj")).unwrap();
    assert!(!proj.to_lowercase().contains(".wav"));
    assert!(!proj.to_lowercase().contains(".mp3"));
    let notice = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../NOTICE.md")).unwrap();
    for id in [
        "651189", "840628", "574412", "434359", "243614", "717888", "647420", "527186", "578523", "578524", "679517", "488065", "583074",
        "640718", "582624", "502204", "792440", "591873",
    ] {
        assert!(notice.contains(id), "{id}");
    }
    assert!(notice.contains("CC0"));
    assert!(!notice.to_lowercase().contains("ships no recorded audio"));
}

#[test]
fn every_recording_decodes_finite_and_the_beds_loop_without_a_click() {
    let expected = [
        "birds", "cicadas", "crickets", "dog", "frogs1", "frogs2", "horn", "rain", "rooster", "thunder1", "thunder2", "thunder3",
        "thunder4", "thunder5", "thunder6", "thunder7", "thunder8", "traffic", "trainhorn", "waves",
    ];
    let beds = ["birds", "cicadas", "crickets", "rain", "traffic", "waves"];
    for n in expected {
        let c = mixer::load_bundled_clip(n).unwrap_or_else(|| panic!("{n}"));
        assert!(c.frames() > 2000, "{n}");
        let mut peak = 0.0_f32;
        for v in c.l.iter().chain(c.r.iter()) {
            assert!(v.is_finite(), "{n}");
            peak = peak.max(v.abs());
        }
        assert!(peak >= 0.05 && peak <= 1.01, "{n} peak {peak}");
    }
    for n in beds {
        let c = mixer::load_bundled_clip(n).unwrap();
        assert!(c.frames() > (RATE as usize) * 5, "{n}");
        let mut avg = 0.0_f64;
        for i in 1..c.l.len() {
            avg += (c.l[i] - c.l[i - 1]).abs() as f64;
        }
        avg /= (c.l.len() - 1) as f64;
        let seam = (c.l[0] - c.l[c.l.len() - 1]).abs() as f64;
        assert!(seam < 0.02_f64.max(avg * 8.0), "{n}: loop seam {seam} avg {avg}");
    }
}

// ───────────────────────────── LightningSyncTests (14) ─────────────────────────────

fn rms_span(x: &[f32], from_s: f64, to_s: f64) -> f64 {
    let a = (from_s * RATE) as usize * 2;
    let b = ((to_s * RATE) as usize * 2).min(x.len());
    if b <= a {
        return 0.0;
    }
    let s: f64 = x[a..b].iter().map(|v| (*v as f64) * (*v as f64)).sum();
    (s / (b - a) as f64).sqrt()
}

fn rough(x: &[f32], from_s: f64, to_s: f64) -> f64 {
    let a = (from_s * RATE) as usize * 2;
    let b = ((to_s * RATE) as usize * 2).min(x.len());
    let mut s = 0.0_f64;
    let mut i = a + 2;
    while i < b {
        s += (x[i] - x[i - 2]).abs() as f64;
        i += 2;
    }
    s / ((b - a) / 2).max(1) as f64
}

fn thunder_mixer() -> AmbientMixer {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(100, Some(&only_vol("thunder", 100)));
    m.set_scene(&scene_rows(1.0, 0.5));
    m
}

fn render_seconds(m: &mut AmbientMixer, seconds: f64) -> Vec<f32> {
    let frames = (seconds * RATE) as usize;
    let mut buf = vec![0.0_f32; frames * 2];
    m.read(&mut buf);
    buf
}

#[test]
fn thunder_delay_grows_and_loudness_and_treble_fall_with_distance() {
    let d0 = lightning::thunder_delay_for(0.0);
    assert!(d0 >= 0.0 && d0 <= 0.1);
    let d1 = lightning::thunder_delay_for(0.1);
    assert!(d1 >= 0.0 && d1 <= 0.3);
    let d2 = lightning::thunder_delay_for(1.0);
    assert!(d2 >= 2.5 && d2 <= 3.0);
    let mut pd = -1.0_f32;
    let mut pg = 2.0_f32;
    let mut pc = 1.0e9_f32;
    let mut pf = 2.0_f32;
    let mut d = 0.0_f32;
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
}

#[test]
fn schedule_plans_strikes_only_in_a_storm_with_sensible_gaps_and_distances() {
    let mut clock = 100.0_f64;
    let mut s = LightningSchedule::new(7);
    for _ in 0..600 {
        clock += 0.1;
        s.advance(clock, false);
    }
    assert_eq!(s.last_id(), 0);
    let mut seen = Vec::new();
    let mut cursor = 0_i64;
    for _ in 0..6000 {
        clock += 0.1;
        s.advance(clock, true);
        for k in s.strikes_since(cursor) {
            cursor = k.id;
            seen.push(k);
        }
    }
    assert!(seen.len() >= 60 && seen.len() <= 160, "count {}", seen.len());
    for i in 0..seen.len() {
        assert!(seen[i].distance >= 0.0 && seen[i].distance <= 1.0);
        assert!(seen[i].x01 >= 0.0 && seen[i].x01 <= 1.0);
        if i > 0 {
            assert_eq!(seen[i].id, seen[i - 1].id + 1);
            let gap = seen[i].time - seen[i - 1].time;
            assert!(gap >= LightningSchedule::MIN_GAP - 1e-6 && gap <= LightningSchedule::MAX_GAP + 1e-6, "gap {gap}");
        }
    }
    assert!(seen.iter().any(|k| k.distance < 0.25));
    assert!(seen.iter().any(|k| k.distance > 0.75));
    let last = s.last_id();
    for _ in 0..600 {
        clock += 0.1;
        s.advance(clock, false);
    }
    assert_eq!(last, s.last_id());
}

#[test]
fn schedule_is_deterministic_for_a_seed() {
    fn run() -> Vec<(f64, f32, f32)> {
        let mut c = 100.0_f64;
        let mut s = LightningSchedule::new(3);
        for _ in 0..2000 {
            c += 0.1;
            s.advance(c, true);
        }
        s.strikes_since(0).into_iter().map(|k| (k.time, k.x01, k.distance)).collect()
    }
    assert_eq!(run(), run());
}

#[test]
fn a_strike_is_shown_once_even_with_several_windows() {
    let mut s = LightningSchedule::new(1);
    let raised = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let r2 = raised.clone();
    s.subscribe(Box::new(move |_, _| {
        r2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    let k = LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: 0.5 };
    assert!(s.mark_shown(k));
    assert!(!s.mark_shown(k));
    assert_eq!(raised.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(s.shown_raises(), 1);
    assert_eq!(s.last_shown(), 1);
}

#[test]
fn no_strike_no_thunder() {
    let mut m = thunder_mixer();
    let x = render_seconds(&mut m, 30.0);
    assert!(x.iter().all(|v| *v == 0.0));
    assert_eq!(m.thunder_heard(), 0);
}

#[test]
fn a_close_strike_cracks_at_once() {
    let mut m = thunder_mixer();
    m.strike(LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: 0.0 }, 0.0);
    let x = render_seconds(&mut m, 6.0);
    assert_eq!(m.thunder_heard(), 1);
    assert!(rms_span(&x, 0.0, 0.5) > 0.02, "close thunder starts within half a second");
}

#[test]
fn a_far_strike_is_late_quiet_and_dull() {
    fn primed(d: f32) -> Vec<f32> {
        let mut m = thunder_mixer();
        m.strike(LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: d }, 0.0);
        render_seconds(&mut m, 9.0)
    }
    let close = primed(0.0);
    let far = primed(1.0);
    let delay = lightning::thunder_delay_for(1.0) as f64;
    let lead = 0.03 / lightning::thunder_rate_for(1.0) as f64 * 1.04;
    assert!(rms_span(&far, 0.0, delay - lead - 0.1) < 1e-4, "silence until the thunder (its lead-in) starts");
    assert!(rms_span(&far, delay, delay + 1.5) > 0.002, "then it does arrive");
    assert!(rms_span(&far, delay, delay + 3.0) < rms_span(&close, 0.0, 3.0) * 0.75, "quieter when far");
    assert!(rough(&far, delay, delay + 3.0) < rough(&close, 0.0, 3.0) * 0.8, "duller (low-passed) when far");
}

#[test]
fn the_bolt_position_pans_the_thunder() {
    fn side(x01: f32) -> f64 {
        let mut m = thunder_mixer();
        m.strike(LightningStrike { id: 1, time: 0.0, x01, distance: 0.05 }, 0.0);
        let x = render_seconds(&mut m, 5.0);
        let mut l = 0.0_f64;
        let mut r = 0.0_f64;
        let mut i = 0;
        while i + 1 < x.len() {
            l += (x[i] as f64) * (x[i] as f64);
            r += (x[i + 1] as f64) * (x[i + 1] as f64);
            i += 2;
        }
        l / r.max(1e-9)
    }
    assert!(side(0.0) > 1.3, "left {}", side(0.0));
    assert!(side(1.0) < 0.77, "right {}", side(1.0));
}

#[test]
fn a_strike_is_ignored_when_thunder_is_muted_paused_or_there_is_no_storm() {
    let mut m = AmbientMixer::studio();
    m.set_volume_map(100, Some(&vol_map(|_| 0)));
    m.set_scene(&scene_rows(1.0, 0.5));
    m.strike(LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: 0.0 }, 0.0);
    assert!(render_seconds(&mut m, 2.0).iter().all(|v| *v == 0.0));
    assert_eq!(m.render_calls("thunder"), 0);
    assert_eq!(m.thunder_heard(), 0);

    let mut p = thunder_mixer();
    p.set_paused(true);
    p.strike(LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: 0.0 }, 0.0);
    assert_eq!(p.thunder_heard(), 0);

    let mut n = thunder_mixer();
    n.set_scene(&scene_rows(0.0, 0.0));
    n.strike(LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: 0.0 }, 0.0);
    assert!(render_seconds(&mut n, 4.0).iter().all(|v| *v == 0.0));
    assert_eq!(n.thunder_heard(), 0);
}

#[test]
fn thunder_output_does_not_depend_on_the_read_chunk() {
    fn run(chunk: usize) -> Vec<f32> {
        let mut m = thunder_mixer();
        m.strike(LightningStrike { id: 1, time: 0.0, x01: 0.3, distance: 0.5 }, 0.0);
        let total = (RATE as usize) * 8;
        let mut all = vec![0.0_f32; total * 2];
        let mut buf = vec![0.0_f32; chunk * 2];
        let mut done = 0;
        while done < total {
            let n = chunk.min(total - done);
            m.read(&mut buf[..n * 2]);
            all[done * 2..(done + n) * 2].copy_from_slice(&buf[..n * 2]);
            done += n;
        }
        all
    }
    assert_eq!(run(4096), run(777));
}

#[test]
fn engine_turns_flashed_strikes_into_thunder_and_stops_listening_when_disposed() {
    let mut s = LightningSchedule::new(1);
    let mut eng = AmbientEngine::new(&mut s);
    eng.with_mixer(|m| {
        m.set_volume_map(100, Some(&only_vol("thunder", 100)));
        m.set_scene(&scene_rows(1.0, 0.5));
    });
    assert_eq!(eng.with_mixer(|m| m.thunder_heard()), 0);
    s.advance(1000.0, true);
    eng.with_mixer(|m| {
        let _ = render_seconds(m, 1.0);
    });
    assert_eq!(eng.with_mixer(|m| m.thunder_heard()), 0);
    s.mark_shown(LightningStrike { id: 1, time: 0.0, x01: 0.5, distance: 0.2 });
    eng.with_mixer(|m| {
        let _ = render_seconds(m, 3.0);
    });
    assert_eq!(eng.with_mixer(|m| m.thunder_heard()), 1);
    eng.dispose(&mut s);
    s.mark_shown(LightningStrike { id: 2, time: 0.0, x01: 0.5, distance: 0.2 });
    eng.with_mixer(|m| {
        let _ = render_seconds(m, 1.0);
    });
    assert_eq!(eng.with_mixer(|m| m.thunder_heard()), 1);
}

struct Sim {
    flashes: Vec<(usize, i64, f32)>,
    plays: Vec<(i64, f64)>,
    heard: i64,
    shown: u64,
    energy: Vec<f64>,
}

fn simulate(show_effects: bool, storm: bool) -> Sim {
    let mut clock = 100.0_f64;
    let mut sched = LightningSchedule::new(5);
    let mut eng = AmbientEngine::new(&mut sched);
    eng.with_mixer(|m| {
        m.set_volume_map(100, Some(&only_vol("thunder", 100)));
        m.set_scene(&scene_rows(1.0, 0.5));
    });
    let mut cfg = AppConfig::fresh();
    cfg.weather_preview = if storm { "storm" } else { "sunny" }.into();
    cfg.time_mode = "real".into();
    cfg.show_weather_effects = show_effects;
    cfg.normalize();
    let mood = mood_of(&cfg, 12.0);
    assert_eq!(storm, mood.is_storm);
    let mut d = Diorama::new();
    let dt = 1.0 / 30.0;
    let frame_n = (RATE * dt) as usize;
    let mut buf = vec![0.0_f32; frame_n * 2];
    let mut flashes = Vec::new();
    let mut energy = Vec::new();
    let mut last_shown = 0_i64;
    for f in 0..30 * 150 {
        clock += dt;
        d.step_lightning(&mut sched, clock, mood.is_storm, show_effects);
        if sched.last_shown() != last_shown {
            last_shown = sched.last_shown();
            let k = sched.strikes_since(last_shown - 1);
            let k = k[0];
            flashes.push((f, k.id, k.distance));
        }
        eng.with_mixer(|m| {
            m.read(&mut buf);
        });
        let e: f64 = buf.iter().map(|v| (*v as f64) * (*v as f64)).sum();
        energy.push((e / buf.len() as f64).sqrt());
    }
    let plays = eng.with_mixer(|m| m.thunder_plays());
    let heard = eng.with_mixer(|m| m.thunder_heard());
    let shown = sched.shown_raises();
    eng.dispose(&mut sched);
    Sim { flashes, plays, heard, shown, energy }
}

#[test]
fn every_flash_has_its_thunder_and_every_thunder_has_a_flash() {
    let r = simulate(true, true);
    assert!(r.flashes.len() >= 12, "flashes: {}", r.flashes.len());
    assert_eq!(r.flashes.len() as u64, r.shown);
    assert_eq!(r.shown as i64, r.heard);
    let flash_ids: Vec<_> = r.flashes.iter().map(|f| f.1).collect();
    let play_ids: Vec<_> = r.plays.iter().map(|p| p.0).collect();
    assert_eq!(flash_ids, play_ids);
    let dt = 1.0 / 30.0;
    for (frame, id, dist) in &r.flashes {
        let crack = r.plays.iter().find(|p| p.0 == *id).unwrap().1;
        let wait = crack - *frame as f64 * dt;
        let expect = lightning::thunder_delay_for(*dist) as f64;
        assert!(wait >= expect - dt - 0.012 && wait <= expect + 0.012, "strike {id} wait {wait} expect {expect}");
        assert!(wait >= -0.012, "thunder before its flash");
        let a = (crack / dt).round() as usize;
        let b = a + 15;
        if b >= r.energy.len() {
            continue;
        }
        let peak = r.energy[a..=b].iter().cloned().fold(0.0_f64, f64::max);
        assert!(peak > 0.02, "silence at the crack of strike {id} ({peak})");
    }
    assert!(r.flashes.iter().any(|f| f.2 < 0.25));
    assert!(r.flashes.iter().any(|f| f.2 > 0.75));
}

#[test]
fn without_weather_effects_there_is_no_flash_and_so_no_thunder() {
    let r = simulate(false, true);
    assert!(r.flashes.is_empty());
    assert_eq!(r.shown, 0);
    assert_eq!(r.heard, 0);
    assert!(r.energy.iter().all(|e| *e == 0.0));
}

#[test]
fn fair_weather_has_neither_flash_nor_thunder() {
    let r = simulate(true, false);
    assert!(r.flashes.is_empty());
    assert_eq!(r.heard, 0);
    assert!(r.energy.iter().all(|e| *e == 0.0));
}

// ───────────────────────────── SceneryV54Tests (11) ─────────────────────────────

fn sha(px: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(px);
    format!("{:x}", h.finalize())
}

fn paint_region(region_id: &str, season: &str, weather: &str, hour: f32, padding: bool, fused: bool, cut: &str, w: u32, h: u32, frames: i32) -> (String, usize) {
    let mut cfg = AppConfig::fresh();
    cfg.region_mode = region_id.into();
    cfg.season = season.into();
    cfg.weather_preview = weather.into();
    cfg.show_icon_padding = padding;
    cfg.time_mode = "real".into();
    cfg.train_crossing_minutes = 240.0;
    cfg.fuse_into_taskbar = fused;
    cfg.normalize();
    let mood = mood_of(&cfg, hour);
    let mut d = Diorama::new();
    let rects = cuts(cut, h as i32);
    let bar = Rect::new(0, 0, w as i32, h as i32);
    for i in 0..frames.max(1) {
        d.render(&cfg, &mood, region_id, 30.0 + i as f64 / 30.0, w, h, &rects, bar);
    }
    let px = d.pixels();
    let mut opaque = 0;
    let mut i = 3;
    while i < px.len() {
        if px[i] > 16 {
            opaque += 1;
        }
        i += 4;
    }
    (sha(px), opaque)
}

#[test]
fn catalog_has_the_world_destinations_with_their_own_landmarks() {
    let new_ids = ["sydney", "newyork"];
    let removed = ["rome", "giza", "santorini"];
    assert_eq!(regions::ALL.len(), 9);
    for id in removed {
        assert!(regions::ALL.iter().all(|r| r.id != id), "{id}");
    }
    for id in new_ids {
        let r = region(id);
        assert!(r.landmarks.len() >= 2, "{id}");
        assert!(!r.name_vi.trim().is_empty());
        assert!(!r.filler.trim().is_empty());
        assert!(!r.road.is_empty());
    }
    let mut new_landmarks = Vec::new();
    for id in new_ids {
        new_landmarks.extend(region(id).landmarks.iter().copied());
    }
    let distinct: BTreeSet<_> = new_landmarks.iter().copied().collect();
    assert_eq!(new_landmarks.len(), distinct.len());
    let mut old = BTreeSet::new();
    for r in regions::ALL.iter().copied().filter(|r| !new_ids.contains(&r.id)) {
        old.extend(r.landmarks.iter().copied());
    }
    assert!(new_landmarks.iter().all(|id| !old.contains(id)));
    let fillers: BTreeSet<_> = new_ids.iter().map(|id| region(id).filler).collect();
    assert_eq!(fillers.len(), new_ids.len());
}

#[test]
fn new_regions_are_found_by_name_and_mode() {
    for (id, city) in [("sydney", "Sydney"), ("newyork", "New York")] {
        assert_eq!(regions::normalize_mode(id), id);
        assert_eq!(regions::match_name(city).unwrap().id, id);
    }
}

#[test]
fn new_regions_are_found_by_coordinates() {
    assert_eq!(regions::match_coords(-33.87, 151.21).unwrap().id, "sydney");
    assert_eq!(regions::match_coords(40.71, -74.0).unwrap().id, "newyork");
    assert!(regions::match_coords(41.9, 12.5).is_none());
    assert!(regions::match_coords(29.98, 31.13).is_none());
    assert!(regions::match_coords(36.4, 25.43).is_none());
    assert!(regions::match_name("Rome").is_none());
    assert!(regions::match_name("Cairo").is_none());
    assert!(regions::match_name("Santorini").is_none());
    assert_eq!(regions::match_coords(10.77, 106.7).unwrap().id, "hcmc");
}

#[test]
fn every_region_renders_something_and_all_are_visually_distinct() {
    let mut hashes = BTreeMap::new();
    for r in regions::ALL {
        let (hash, opaque) = paint_region(r.id, "summer", "sunny", 12.0, true, false, "", 1600, 48, 4);
        assert!(opaque > 1600 * 48 / 3, "{} drew only {opaque}px", r.id);
        hashes.insert(r.id, hash);
    }
    let distinct: BTreeSet<_> = hashes.values().cloned().collect();
    assert_eq!(hashes.len(), distinct.len());
}

#[test]
fn every_region_survives_every_season_weather_and_time() {
    for r in regions::ALL {
        for season in ["spring", "summer", "autumn", "winter"] {
            for weather in ["sunny", "rain", "snow", "storm"] {
                let hour = if weather == "storm" { 21.0 } else { 7.0 };
                let _ = paint_region(r.id, season, weather, hour, true, false, "", 700, 48, 1);
            }
        }
    }
}

#[test]
fn narrow_and_odd_sized_bars_do_not_crash_with_the_new_regions() {
    for id in ["sydney", "newyork"] {
        for (w, h) in [(300_u32, 40_u32), (1, 1), (5000, 56), (800, 120)] {
            let _ = paint_region(id, "summer", "sunny", 12.0, true, false, "", w, h, 1);
        }
    }
}

#[test]
fn seasons_change_the_picture() {
    let mut hashes = Vec::new();
    for s in ["spring", "summer", "autumn", "winter"] {
        hashes.push(paint_region("hcmc", s, "sunny", 12.0, true, false, "", 1920, 48, 1).0);
    }
    let distinct: BTreeSet<_> = hashes.iter().cloned().collect();
    assert_eq!(distinct.len(), 4);
}

#[test]
fn season_palette_changes_the_sky_and_winter_carries_snow_cover() {
    let sky = |season: &str, weather: &str| {
        let m = fresh_mood(weather, 12.0, season).1;
        (m.sky_top, m.sky_mid, m.sky_bot)
    };
    let seasons: Vec<_> = ["spring", "summer", "autumn", "winter"].iter().map(|s| sky(s, "sunny")).collect();
    let mut distinct = Vec::new();
    for s in &seasons {
        if !distinct.contains(s) {
            distinct.push(*s);
        }
    }
    assert_eq!(distinct.len(), 4);
    assert!(fresh_mood("sunny", 12.0, "winter").1.snow_cover > 0.2);
    assert_eq!(fresh_mood("sunny", 12.0, "summer").1.snow_cover, 0.0);
    assert_eq!(fresh_mood("rain", 12.0, "autumn").1.snow_cover, 0.0);
    assert!(fresh_mood("snow", 12.0, "winter").1.snow_cover >= fresh_mood("sunny", 12.0, "winter").1.snow_cover);
}

fn free_width(width: i32, h: i32, cut: &str, pad_on: bool) -> i32 {
    let s = (h as f32 / 48.0).max(0.5);
    let pad = if pad_on { (2.0 * s).round().max(2.0) as i32 } else { 0 };
    let feather = if pad_on { (6.0 * s).round().max(4.0) as i32 } else { (1.5 * s).round().max(1.0) as i32 };
    let rects = cuts(cut, h);
    let bar = Rect::new(0, 0, width, h);
    layout::free_spans(&rects, bar, width, pad + feather, 6).iter().map(|(l, r)| r - l).sum()
}

#[test]
fn icon_padding_switch_changes_the_render_and_keeps_icons_unobstructed() {
    const CUT: &str = "300-900,1200-1600";
    let on = paint_region("hcmc", "summer", "sunny", 12.0, true, false, CUT, 1920, 48, 4);
    let off = paint_region("hcmc", "summer", "sunny", 12.0, false, false, CUT, 1920, 48, 4);
    assert_ne!(on.0, off.0);
    let free_off = free_width(1920, 48, CUT, false);
    let free_on = free_width(1920, 48, CUT, true);
    assert!(free_off > free_on, "on={free_on} off={free_off}");
    let fused_on = paint_region("hcmc", "summer", "sunny", 12.0, true, true, CUT, 1920, 48, 4);
    let fused_off = paint_region("hcmc", "summer", "sunny", 12.0, false, true, CUT, 1920, 48, 4);
    assert_ne!(fused_on.0, fused_off.0);
}

#[test]
fn padding_defaults_to_on_so_existing_users_see_no_change() {
    let mut c = AppConfig::fresh();
    c.normalize();
    assert!(c.show_icon_padding);
    assert!(!c.show_weather_hud);
}
