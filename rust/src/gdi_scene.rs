//! Windows scene drawn with GDI+, the same rasterizer the C# app uses.
//! Coordinates are the 48 px logical space, scaled onto the bar.
#![cfg(windows)]

use super::{static_key, Diorama};
use crate::color::Rgba;
use crate::config::AppConfig;
use crate::gdi_plus::{argb, from_rgba, Brush, Graphics, Path, Pen};
use crate::layout::{self, Rect};
use crate::net_random::NetRandom;
use crate::regions::{self, VehicleKind, WaterKind};
use crate::scene::SceneMood;
use crate::transit;

struct Win {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
struct Stroke {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    w: f32,
    color: Option<u32>,
}
struct Accent {
    path: Path,
    day: u32,
    night: u32,
    glow: bool,
}
struct Light {
    kind: u8,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
    phase: f32,
}

const LANTERN: u8 = 1;
const ROOF: u8 = 4;

struct Built {
    sil: Path,
    far: Path,
    mid: Path,
    accents: Vec<Accent>,
    strokes: Vec<Stroke>,
    windows: Vec<Win>,
    lights: Vec<Light>,
    water: Vec<(f32, f32)>,
    shore: f32,
    ground: f32,
}

pub fn render_gdi(d: &mut Diorama, cfg: &AppConfig, mood: &SceneMood, region_id: &str, time_secs: f64, width: u32, height: u32, cutouts: &[Rect], bar: Rect) {
    let scale = (height as f32 / 48.0).max(0.5);
    let lw = width as f32 / scale;
    layout::free_spans_reuse(&mut d.span_a, &mut d.span_b, cutouts, bar, width as i32, 0, 8);
    d.span_l.clear();
    if d.span_a.is_empty() {
        d.span_l.push((0.0, lw));
    } else {
        d.span_l.extend(d.span_a.iter().map(|(l, r)| (*l as f32 / scale, *r as f32 / scale)));
    }
    let key = static_key(width, height, region_id, mood, span_fingerprint(&d.span_l));
    let n = d.pixels.len();
    if d.static_px.len() != n {
        d.static_px = vec![0; n];
    }
    if d.work.len() != n {
        d.work = vec![0; n];
    }
    if d.static_key != Some(key) {
        paint_sky_gdi(&mut d.static_px, width, height, mood, region_id);
        d.work.fill(0);
        paint_built_gdi(&mut d.work, width, height, mood, region_id, &d.span_l);
        d.static_key = Some(key);
        d.static_rebuilds += 1;
    }
    d.pixels.copy_from_slice(&d.static_px);
    let motion_steps = d.weather_motion.steps_for(time_secs);
    let live_glow = d.frames > 0;
    // Far weather sits under the skyline. The building layer is cached with a clear background.
    paint_far_gdi(&mut d.pixels, width, height, cfg, mood, time_secs, &mut d.weather_motion, motion_steps, live_glow);
    src_over(&d.work, &mut d.pixels);
    step_traffic(&mut d.bikes, &mut d.cars, cfg, motion_steps, live_glow, time_secs);
    paint_near_gdi(
        &mut d.pixels,
        width,
        height,
        cfg,
        mood,
        region_id,
        time_secs,
        &mut d.train_phase0,
        &mut d.train_anchor,
        &mut d.plane_phase0,
        d.full_detail,
        d.debug_train_cycle,
        d.debug_plane_cycle,
        cutouts,
        bar,
        &mut d.span_a,
        &mut d.span_b,
        &mut d.span_l,
        &mut d.weather_motion,
        motion_steps,
        live_glow,
    );
    // Pin the sampled corner. Behind the taskbar the scene stays continuous
    // (a faint dim under the icons, the way C# DimUnderIcons works). Safe mode
    // punches those columns out so the stock bar can show through.
    stamp_corner(&mut d.pixels, mood.sky_top);
    if d.present_behind_icons {
        dim_under_icons(&mut d.pixels, width, height, cutouts, bar);
    } else if cfg.icon_safe_fade && !cutouts.is_empty() {
        punch(&mut d.pixels, width, height, cfg, cutouts, bar);
    }
    if cfg.show_weather_hud {
        draw_hud(&mut d.pixels, width, height, mood);
    }
}

fn stamp_corner(buf: &mut [u8], sky: Rgba) {
    if buf.len() < 4 {
        return;
    }
    buf[0] = sky.b;
    buf[1] = sky.g;
    buf[2] = sky.r;
    buf[3] = 255;
}

fn logical(width: u32, height: u32) -> (f32, f32, f32) {
    let scale = (height as f32 / 48.0).max(0.5);
    let logical_w = (width as f32 / scale).ceil();
    (scale, logical_w, 48.0)
}

fn src_over(src: &[u8], dst: &mut [u8]) {
    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        let a = s[3] as u32;
        if a == 0 {
            continue;
        }
        if a == 255 {
            d.copy_from_slice(s);
            continue;
        }
        let inv = 255 - a;
        for c in 0..4 {
            d[c] = (s[c] as u32 + d[c] as u32 * inv / 255) as u8;
        }
    }
}

fn paint_sky_gdi(buf: &mut [u8], width: u32, height: u32, mood: &SceneMood, region_id: &str) {
    let Some(g) = Graphics::from_bgra(buf, width, height) else { return };
    let (scale, lw, lh) = logical(width, height);
    g.scale(scale);
    let ground = lh * 0.72;
    draw_sky(&g, mood, lw, lh);
    // The sun and moon are drawn every frame in the far layer. Baking them
    // into this cache made the moon sit still, then jump when the hour bucket changed.
    let _ = (region_id, ground);
}

fn paint_built_gdi(buf: &mut [u8], width: u32, height: u32, mood: &SceneMood, region_id: &str, spans: &[(f32, f32)]) {
    let Some(g) = Graphics::from_bgra(buf, width, height) else { return };
    let (scale, lw, lh) = logical(width, height);
    g.scale(scale);
    let built = build(region_id, lw, lh, spans);
    draw_city_glow(&g, mood, lw, built.ground, region_id);
    draw_built(&g, mood, &built, 0.0);
    draw_ground(&g, mood, lw, lh, built.ground);
    if mood.snow_cover > 0.01 || mood.is_snow {
        draw_snow_ground(&g, mood, lw, lh, built.ground);
    }
}

fn on_arc(t: f32) -> bool {
    t > 0.02 && t < 0.98
}

fn celestial_handoff(motion: &mut WeatherMotion, mood: &mut SceneMood, time: f64, live: bool) -> (Option<f32>, Option<f32>) {
    // A manual day/night change jumps the target. The sun then stays exactly
    // where it was and only fades; the moon fades in at the place it will keep.
    // A cycle step is a fraction of the arc, so it does not start this lock.
    let prev_sun = motion.sun_shown.unwrap_or(mood.sun_t);
    let prev_moon = motion.moon_shown.unwrap_or(mood.moon_t);
    let live_sun = mood.sun_t;
    let live_moon = mood.moon_t;
    let _ = (motion.prev_day, motion.body_time);
    motion.prev_day = Some(mood.day_k);
    motion.body_time = Some(time);
    let moon_jump = (live_moon - prev_moon).abs() > 0.2;
    let sun_jump = (live_sun - prev_sun).abs() > 0.2;
    if live && motion.handoff_start.is_none() {
        if on_arc(prev_sun) && on_arc(live_moon) && moon_jump {
            motion.handoff_start = Some(time);
            motion.handoff_night = true;
            motion.handoff_from = prev_sun;
            motion.moon_shown = Some(live_moon);
        } else if on_arc(prev_moon) && on_arc(live_sun) && sun_jump {
            motion.handoff_start = Some(time);
            motion.handoff_night = false;
            motion.handoff_from = prev_moon;
            motion.moon_shown = Some(live_sun);
        }
    }
    let Some(start) = motion.handoff_start else {
        motion.sun_shown = Some(live_sun);
        motion.moon_shown = Some(live_moon);
        return (None, None);
    };
    let e = ((time - start) / 3.0).clamp(0.0, 1.0) as f32;
    let hold = if e >= 1.0 { 0.0 } else { (1.0 - e).powf(0.45) };
    let arrive = if e <= 0.0 { 0.25 } else { e.powf(0.45).max(0.25) };
    let arrived = motion.moon_shown.unwrap_or(live_moon);
    if motion.handoff_night {
        mood.sun_t = motion.handoff_from;
        mood.moon_t = arrived;
        motion.sun_shown = Some(motion.handoff_from);
        motion.moon_shown = Some(arrived);
    } else {
        mood.moon_t = motion.handoff_from;
        mood.sun_t = arrived;
        motion.moon_shown = Some(motion.handoff_from);
        motion.sun_shown = Some(arrived);
    }
    if e >= 1.0 {
        motion.handoff_start = None;
        motion.sun_shown = Some(live_sun);
        motion.moon_shown = Some(live_moon);
    }
    if motion.handoff_night {
        (Some(hold), Some(arrive))
    } else {
        (Some(arrive), Some(hold))
    }
}

fn span_fingerprint(spans: &[(f32, f32)]) -> u64 {
    let mut h = spans.len() as u64;
    for (l, r) in spans {
        let lq = (l / 8.0).round() as i64;
        let rq = (r / 8.0).round() as i64;
        h = h.wrapping_mul(131).wrapping_add(lq as u64);
        h = h.wrapping_mul(131).wrapping_add(rq as u64);
    }
    h
}

fn paint_far_gdi(buf: &mut [u8], width: u32, height: u32, cfg: &AppConfig, mood: &SceneMood, time: f64, motion: &mut WeatherMotion, steps: f32, live_glow: bool) {
    let Some(g) = Graphics::from_bgra(buf, width, height) else { return };
    let (scale, lw, lh) = logical(width, height);
    g.scale(scale);
    let ground = lh * 0.72;
    let mut shown = mood.clone();
    let (sun_force, mut moon_force) = celestial_handoff(motion, &mut shown, time, live_glow);
    // The seed frame leaves the moon on its geometric arc so the stills stay
    // put. Live cycle mode fades a visible moon in before the sun has left.
    if live_glow && moon_force.is_none() {
        let (pos, moon_a) = crate::scene::cycle_dusk_moon(shown.sun_t, shown.moon_t);
        if moon_a > 0.02 {
            shown.moon_t = pos;
            moon_force = Some(moon_a);
        }
    }
    draw_celestial(&g, &shown, lw, ground, sun_force, moon_force);
    if mood.stars_k > 0.01 && (cfg.show_weather_effects || cfg.show_ambient_details) {
        draw_stars(&g, mood, lw, lh, time, live_glow);
    }
    if cfg.show_weather_effects || mood.is_cloudy {
        draw_clouds(&g, motion, mood, lw, true, steps, live_glow);
    }
    if live_glow {
        let ground = lh * 0.72;
        let a = (28.0 * mood.day_k.max(mood.lights_k)).clamp(0.0, 36.0) as u8;
        if a > 0 {
            let w = mood.warm_k.clamp(0.0, 1.0);
            let r = (mood.horizon_glow.r as f32 + (255.0 - mood.horizon_glow.r as f32) * 0.35 * w) as u8;
            let gc = (mood.horizon_glow.g as f32 * (1.0 - 0.12 * w)) as u8;
            let b = (mood.horizon_glow.b as f32 * (1.0 - 0.38 * w)) as u8;
            g.fill_ellipse(Brush::solid(argb(a, r, gc, b)), lw * 0.15, ground - 10.0, lw * 0.7, 16.0);
        }
        if mood.is_fog {
            g.fill_ellipse(Brush::solid(argb(36, 210, 216, 222)), lw * 0.05, ground - 18.0, lw * 0.9, 22.0);
        }
        let (moon_draw, sunset_boost) = if moon_force.is_some() {
            (shown.moon_t, 0.0)
        } else {
            crate::scene::cycle_moon_slot(shown.sun_t, shown.moon_t)
        };
        if moon_draw > 0.02 && moon_draw < 0.98 && (moon_force.is_some() || mood.day_k < 0.5 || sunset_boost > 0.2) {
            let mr = 48.0 * 0.115;
            let (mx, my, _) = arc(moon_draw, mr, lw, ground);
            g.fill_ellipse(Brush::solid(argb(28, 186, 204, 245)), mx - mr * 2.4, my - mr * 2.4, mr * 4.8, mr * 4.8);
            if mood.is_rainy || mood.rain_amt > 0.25 {
                g.fill_ellipse(Brush::solid(argb(22, 186, 204, 230)), mx - 9.0, ground + 1.2, 18.0, 2.8);
            }
        }
    }
    if cfg.show_weather_effects && mood.is_rainy {
        draw_rain(&g, motion, mood, lw, lh, false, steps);
    }
    if cfg.show_weather_effects && mood.is_snow {
        draw_snow_layer(&g, mood, lw, lh, time, 0, live_glow);
    }
}

fn step_traffic(bikes: &mut [super::Mover], cars: &mut [super::Mover], cfg: &AppConfig, steps: f32, live: bool, time: f64) {
    if !cfg.show_cyclist {
        return;
    }
    let glide = crate::pace::motion_glide(live, time as f32);
    for b in bikes.iter_mut() {
        b.x = (b.x + b.v * 0.015 * steps * glide).fract();
    }
    for (i, car) in cars.iter_mut().enumerate() {
        let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
        car.x = (car.x + dir * car.v * 0.012 * steps * glide).rem_euclid(1.0);
    }
}

fn paint_near_gdi(
    buf: &mut [u8],
    width: u32,
    height: u32,
    cfg: &AppConfig,
    mood: &SceneMood,
    region_id: &str,
    time: f64,
    train_phase0: &mut Option<f64>,
    train_anchor: &mut Option<(f32, f64)>,
    plane_phase0: &mut Option<f64>,
    full: bool,
    debug_train: Option<f64>,
    debug_plane: Option<f64>,
    cutouts: &[Rect],
    bar: Rect,
    span_a: &mut Vec<(i32, i32)>,
    span_b: &mut Vec<(i32, i32)>,
    span_l: &mut Vec<(f32, f32)>,
    motion: &mut WeatherMotion,
    steps: f32,
    live_glow: bool,
) {
    let Some(g) = Graphics::from_bgra(buf, width, height) else { return };
    let (scale, lw, lh) = logical(width, height);
    g.scale(scale);
    let ground = lh * 0.72;
    if cfg.show_weather_effects && mood.is_cloudy {
        draw_clouds(&g, motion, mood, lw, false, steps, live_glow);
    }
    if cfg.show_train {
        draw_train(&g, cfg, mood, lw, ground, time, train_phase0, train_anchor, full, debug_train, cutouts, bar, width, height, span_a, span_b, span_l, live_glow);
    }
    if cfg.show_cyclist {
        draw_road(&g, motion, mood, region_id, lw, lh, time, live_glow);
    }
    if cfg.show_airplane {
        draw_plane(&g, cfg, mood, lw, ground, time, plane_phase0, debug_plane, full);
    }
    if cfg.show_ambient_details && mood.lights_k > 0.02 {
        let pulse = crate::pace::audio_glow(cfg.enable_audio, crate::wasapi::audio_level(), live_glow);
        draw_lamps_and_windows(&g, mood, lw, lh, ground, time, live_glow, pulse);
    }
    if cfg.show_weather_effects && mood.is_rainy {
        draw_rain(&g, motion, mood, lw, lh, true, steps);
    }
    if cfg.show_weather_effects && mood.is_snow {
        draw_snow_layer(&g, mood, lw, lh, time, 1, live_glow);
        draw_snow_layer(&g, mood, lw, lh, time, 2, live_glow);
    }
    if cfg.show_ambient_details {
        draw_grass(&g, mood, lw, lh, time);
    }
    if live_glow {
        draw_fireflies(&g, mood, lw, lh, time);
        draw_season_bits(&g, mood, lw, lh, time);
    }
}

fn draw_season_bits(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, time: f64) {
    let ground = lh * 0.72;
    if mood.is_rainy {
        for i in 0..4 {
            let x = (lw * (0.18 + 0.2 * i as f32) + (time * 1.4 + i as f64).sin() as f32 * 5.0).rem_euclid(lw);
            let w = 2.2 + (i % 2) as f32;
            g.fill_ellipse(Brush::solid(argb(36, 200, 214, 230)), x, ground + 0.4, w, 1.1);
        }
    }
    if mood.season == crate::seasons::SeasonId::Autumn && !mood.is_snow {
        for i in 0..4 {
            let x = (lw * (0.1 + 0.22 * i as f32) + (time * 0.6 + i as f64).sin() as f32 * 10.0).rem_euclid(lw);
            let y = ((time * 8.0 + i as f64 * 6.0).rem_euclid(ground as f64 + 8.0)) as f32 - 4.0;
            g.fill_ellipse(Brush::solid(argb(90, 196, 120, 48)), x, y, 1.6, 1.1);
        }
    }
}

fn draw_fireflies(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, time: f64) {
    if !mood.is_night || mood.season != crate::seasons::SeasonId::Summer || mood.lights_k > 0.45 {
        return;
    }
    let ground = lh * 0.72;
    for i in 0..5 {
        let phase = i as f64 * 1.7;
        let x = (lw * (0.12 + 0.16 * i as f32) + (time * 0.35 + phase).sin() as f32 * 8.0).rem_euclid(lw);
        let y = ground - 5.0 - (time * 0.8 + phase).sin().abs() as f32 * 7.0;
        let a = (70.0 + 50.0 * (time * 3.0 + phase).sin() as f32).clamp(20.0, 140.0) as u8;
        g.fill_ellipse(Brush::solid(argb(a, 170, 255, 120)), x, y, 1.3, 1.3);
    }
}

#[derive(Clone)]
struct Veh {
    kind: VehicleKind,
    dir: f32,
    lane: i32,
    scale: f32,
    x: f32,
    y: f32,
    seed: i32,
    paint: (u8, u8, u8),
}

fn veh_len(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::CityBus => 26.0,
        VehicleKind::TourBus => 24.0,
        VehicleKind::Taxi | VehicleKind::ClassicTaxi | VehicleKind::YellowCab => 15.0,
        VehicleKind::Car => 14.0,
        VehicleKind::VintageCar => 13.0,
        VehicleKind::KeiTruck => 12.0,
        VehicleKind::Cyclo => 13.0,
        VehicleKind::Ferry => 15.0,
        VehicleKind::FishingBoat => 12.0,
        VehicleKind::Sailboat => 9.0,
        VehicleKind::LanternBoat => 8.0,
        _ => 10.0,
    }
}

fn veh_speed(kind: VehicleKind) -> (f32, f32) {
    match kind {
        VehicleKind::Motorbike => (20.0, 30.0),
        VehicleKind::CityBus => (12.0, 16.0),
        VehicleKind::Cyclo => (5.0, 7.0),
        VehicleKind::Taxi => (20.0, 27.0),
        VehicleKind::Bicycle => (8.0, 11.0),
        VehicleKind::FlowerBike => (6.0, 8.0),
        VehicleKind::Mamachari => (8.0, 10.0),
        VehicleKind::ClassicTaxi => (18.0, 24.0),
        VehicleKind::KeiTruck => (16.0, 21.0),
        VehicleKind::VintageCar => (14.0, 18.0),
        VehicleKind::TourBus => (10.0, 13.0),
        VehicleKind::Car => (20.0, 28.0),
        VehicleKind::YellowCab => (18.0, 25.0),
        VehicleKind::Ferry => (2.6, 4.0),
        VehicleKind::FishingBoat => (2.2, 3.6),
        VehicleKind::Sailboat => (3.0, 5.0),
        VehicleKind::LanternBoat => (1.6, 2.6),
    }
}

const VEH_PAINTS: [(u8, u8, u8); 7] = [
    (200, 48, 44),
    (40, 92, 170),
    (236, 236, 236),
    (30, 30, 34),
    (226, 180, 40),
    (60, 140, 90),
    (150, 150, 156),
];

fn pick_kind(rnd: &mut NetRandom, table: &[(VehicleKind, f32)]) -> VehicleKind {
    let total: f32 = table.iter().map(|t| t.1).sum();
    if total <= 0.0 {
        return VehicleKind::Car;
    }
    let mut r = rnd.next_double() as f32 * total;
    for (k, w) in table {
        r -= *w;
        if r <= 0.0 {
            return *k;
        }
    }
    table.last().map(|t| t.0).unwrap_or(VehicleKind::Car)
}

fn spawn_vehicle(rnd: &mut NetRandom, table: &[(VehicleKind, f32)], lane: i32, at_x: f32, lh: f32) -> Veh {
    let kind = pick_kind(rnd, table);
    let (mn, mx) = veh_speed(kind);
    let dir = if lane == 0 { 1.0 } else { -1.0 };
    let scale = if lane == 1 { 0.86 } else { 1.0 };
    let _speed = mn + rnd.next_double() as f32 * (mx - mn);
    let seed = rnd.next_max(1000);
    let paint = match kind {
        VehicleKind::CityBus => (40, 150, 80),
        VehicleKind::Taxi => {
            if rnd.next_double() < 0.5 {
                (46, 160, 90)
            } else {
                (236, 236, 236)
            }
        }
        VehicleKind::ClassicTaxi => (40, 40, 44),
        VehicleKind::YellowCab => (244, 196, 36),
        VehicleKind::Ferry => (236, 238, 240),
        VehicleKind::TourBus => (200, 40, 44),
        VehicleKind::KeiTruck => (236, 236, 236),
        VehicleKind::VintageCar => {
            if rnd.next_double() < 0.5 {
                (120, 170, 200)
            } else {
                (200, 70, 60)
            }
        }
        _ => VEH_PAINTS[rnd.next_max(VEH_PAINTS.len() as i32) as usize],
    };
    let y = if lane == 0 { lh - 1.6 } else { lh - 4.4 };
    Veh { kind, dir, lane, scale, x: at_x, y, seed, paint }
}

fn seed_road(lw: f32, lh: f32, table: &[(VehicleKind, f32)]) -> Vec<Veh> {
    let mut rnd = NetRandom::new(5);
    let n = 3.max(lw as i32 / 260);
    let mut out = Vec::new();
    for _ in 0..n {
        let x0 = rnd.next_double() as f32 * lw;
        out.push(spawn_vehicle(&mut rnd, table, 0, x0, lh));
        let x1 = rnd.next_double() as f32 * lw;
        out.push(spawn_vehicle(&mut rnd, table, 1, x1, lh));
    }
    out
}

fn veh_rect(g: &Graphics, color: u32, dir: f32, s: f32, ox: f32, oy: f32, lx: f32, ly: f32, lw: f32, lh: f32) {
    let x = if dir > 0.0 { ox + s * lx } else { ox - s * (lx + lw) };
    g.fill_rect(Brush::solid(color), x, oy + s * ly, s * lw, s * lh);
}

fn veh_dot(g: &Graphics, color: u32, dir: f32, s: f32, ox: f32, oy: f32, lx: f32, ly: f32, d: f32) {
    let cx = if dir > 0.0 { ox + s * lx } else { ox - s * lx };
    g.fill_ellipse(Brush::solid(color), cx - s * d * 0.5, oy + s * ly - s * d * 0.5, s * d, s * d);
}

fn headlight(g: &Graphics, dir: f32, s: f32, ox: f32, oy: f32, lx: f32, ly: f32, reach: f32) {
    let x0 = if dir > 0.0 { ox + s * lx } else { ox - s * lx };
    let y0 = oy + s * ly;
    let tip = if dir > 0.0 { x0 + s * reach } else { x0 - s * reach };
    let path = Path::new();
    path.poly(&[(x0, y0), (tip, y0 - s * 2.4), (tip, y0 + s * 1.8)]);
    g.fill_path(Brush::path_fade(&path, x0, y0, argb(70, 255, 236, 180), argb(0, 255, 236, 180)), &path);
    veh_dot(g, argb(255, 255, 240, 190), dir, s, ox, oy, lx, ly, 1.4);
}

fn draw_vehicle(g: &Graphics, v: &Veh, lit: bool, sil: (u8, u8, u8)) {
    let body = if lit {
        mix_u32(argb(255, v.paint.0, v.paint.1, v.paint.2), argb(255, 20, 22, 30), 0.55)
    } else {
        mix_u32(argb(255, v.paint.0, v.paint.1, v.paint.2), argb(255, sil.0, sil.1, sil.2), 0.2)
    };
    let glass = if lit { argb(220, 255, 214, 140) } else { argb(200, 150, 190, 220) };
    let (dir, s, ox, oy) = (v.dir, v.scale, v.x, v.y);
    match v.kind {
        VehicleKind::CityBus | VehicleKind::TourBus => {
            let hgt = if v.kind == VehicleKind::TourBus { 10.5 } else { 8.4 };
            veh_rect(g, body, dir, s, ox, oy, 0.0, -hgt - 1.2, 25.0, hgt);
            let mut wx = 2.0;
            while wx < 22.0 {
                veh_rect(g, glass, dir, s, ox, oy, wx, -hgt + 0.4, 2.4, 2.2);
                wx += 3.4;
            }
            if lit {
                headlight(g, dir, s, ox, oy, 25.2, -3.2, 18.0);
            }
            veh_rect(g, argb(if lit { 255 } else { 170 }, 255, 50, 40), dir, s, ox, oy, 0.0, -3.5, 0.8, 1.0);
        }
        VehicleKind::Bicycle | VehicleKind::FlowerBike | VehicleKind::Mamachari => {
            veh_dot(g, argb(240, 22, 22, 26), dir, s, ox, oy, 0.4 + 1.9, -1.9, 3.8);
            veh_dot(g, argb(240, 22, 22, 26), dir, s, ox, oy, 6.8 + 1.9, -1.9, 3.8);
            let shirt = VEH_PAINTS[(v.seed.rem_euclid(VEH_PAINTS.len() as i32)) as usize];
            let shirt = if lit {
                mix_u32(argb(255, shirt.0, shirt.1, shirt.2), argb(255, sil.0, sil.1, sil.2), 0.6)
            } else {
                mix_u32(argb(255, shirt.0, shirt.1, shirt.2), argb(255, sil.0, sil.1, sil.2), 0.25)
            };
            veh_rect(g, shirt, dir, s, ox, oy, 3.3, -9.0, 1.9, 4.2);
            if lit {
                headlight(g, dir, s, ox, oy, 9.4, -4.4, 10.0);
            }
        }
        _ => {
            let len = match v.kind {
                VehicleKind::ClassicTaxi => 15.0,
                VehicleKind::Taxi | VehicleKind::YellowCab => 15.0,
                _ => veh_len(v.kind).min(16.0),
            };
            veh_rect(g, body, dir, s, ox, oy, 0.0, -4.8, len, 3.4);
            veh_rect(g, body, dir, s, ox, oy, 4.8, -7.6, 5.2, 2.8);
            veh_rect(g, glass, dir, s, ox, oy, 5.2, -7.0, 2.2, 1.9);
            veh_rect(g, glass, dir, s, ox, oy, 8.0, -7.0, 2.0, 1.9);
            if matches!(v.kind, VehicleKind::Taxi | VehicleKind::ClassicTaxi | VehicleKind::YellowCab) {
                veh_rect(g, argb(255, 255, 214, 90), dir, s, ox, oy, 6.4, -8.8, 2.4, 1.2);
            }
            if lit {
                headlight(g, dir, s, ox, oy, len, -3.6, 18.0);
            }
            veh_rect(g, argb(if lit { 255 } else { 170 }, 255, 50, 40), dir, s, ox, oy, 0.0, -4.1, 0.8, 1.0);
        }
    }
}

fn draw_road(g: &Graphics, motion: &mut WeatherMotion, mood: &SceneMood, region_id: &str, lw: f32, lh: f32, time: f64, live: bool) {
    let region = regions::get(region_id);
    if region.road.is_empty() {
        return;
    }
    let lit = mood.lights_k > 0.3;
    let sil = (mood.silhouette.r, mood.silhouette.g, mood.silhouette.b);
    if !live || motion.road_lw != lw as i32 || motion.road.is_empty() {
        // Seed frame draws the same fleet as a one-shot render. Later frames
        // keep those vehicles and ease them along the road.
        motion.road = seed_road(lw, lh, region.road);
        motion.road_lw = lw as i32;
    } else {
        let glide = crate::pace::motion_glide(true, time as f32);
        for v in &mut motion.road {
            let (lo, hi) = veh_speed(v.kind);
            let speed = (lo + hi) * 0.5 * 0.045 * glide;
            v.x += v.dir * speed;
            if v.x > lw + 40.0 {
                v.x = -36.0;
            } else if v.x < -40.0 {
                v.x = lw + 36.0;
            }
        }
    }
    motion.road.sort_by_key(|v| if v.lane == 1 { 0 } else { 1 });
    for v in &motion.road {
        draw_vehicle(g, v, lit, sil);
    }
}

/// Grass x positions follow BuildHorizon's discarded hills, city and trees, which only exist to advance Random(1000+width).
fn grass_xs(lw: f32) -> Vec<f32> {
    let mut rnd = NetRandom::new(1000 + lw as i32);
    let mut x = 0.0_f32;
    while x < lw {
        let span = 80.0 + rnd.next_double() as f32 * 140.0;
        let _peak = rnd.next_double();
        x += span;
    }
    let mut cx = lw * 0.58;
    while cx < lw - 8.0 {
        let bw = 7.0 + rnd.next_double() as f32 * 14.0;
        let _bh = rnd.next_double();
        cx += bw + 2.0 + rnd.next_double() as f32 * 6.0;
    }
    for _ in 0..14 {
        let _tx = rnd.next_double();
        let _th = rnd.next_double();
    }
    let n = 20.max(lw as i32 / 28);
    (0..n).map(|_| rnd.next_double() as f32 * lw).collect()
}

fn draw_grass(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, time: f64) {
    let wind = (time as f32 * 1.4).sin() * if mood.is_storm { 2.4 } else { 1.1 };
    let col = argb(180, mood.silhouette.r, mood.silhouette.g, mood.silhouette.b);
    for (i, x) in grass_xs(lw).into_iter().enumerate() {
        let h = 3.2 + (i % 3) as f32;
        let sway = wind + (time as f32 * 2.0 + i as f32).sin() * 0.6;
        g.draw_line(Pen::new(col, 1.0), x, lh - 3.5, x + sway, lh - 3.5 - h);
    }
}

fn sky_at(mood: &SceneMood, y: f32, lh: f32) -> u32 {
    let f = (y / lh.max(1.0)).clamp(0.0, 1.0);
    let top = from_rgba(mood.sky_top);
    let mid = from_rgba(mood.sky_mid);
    let bot = from_rgba(mood.sky_bot);
    if f < 0.48 {
        mix_u32(top, mid, f / 0.48)
    } else {
        mix_u32(mid, bot, (f - 0.48) / 0.52)
    }
}

fn draw_sky(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32) {
    let brush = Brush::vertical3(0.0, -1.0, lw.max(1.0), lh + 2.0, from_rgba(mood.sky_top), from_rgba(mood.sky_mid), from_rgba(mood.sky_bot));
    g.fill_rect(brush, 0.0, 0.0, lw, lh);
    let ga = (40.0 * (1.0 - mood.day_k) + if mood.is_clear { 70.0 } else { 30.0 } * mood.day_k + 120.0 * mood.warm_k) as u8;
    if ga > 0 {
        let cx = mood.sun_x * lw;
        let path = Path::new();
        path.ellipse(cx - lw * 0.45, lh * 0.15, lw * 0.9, lh * 1.6);
        let center = argb(ga, mood.horizon_glow.r, mood.horizon_glow.g, mood.horizon_glow.b);
        let edge = argb(0, mood.horizon_glow.r, mood.horizon_glow.g, mood.horizon_glow.b);
        g.fill_path(Brush::path_fade(&path, cx, lh * 0.85, center, edge), &path);
    }
    g.draw_line(Pen::new(argb(36, 255, 255, 255), 1.0), 0.0, 0.0, lw, 0.0);
}

fn weather_veil(mood: &SceneMood) -> f32 {
    (1.0 - mood.cloudiness * 0.6 - if mood.is_rainy { 0.25 } else { 0.0 } - if mood.is_snow { 0.2 } else { 0.0 } - if mood.is_storm { 0.25 } else { 0.0 }).clamp(0.12, 1.0)
}

fn draw_celestial(g: &Graphics, mood: &SceneMood, lw: f32, ground: f32, sun_force: Option<f32>, moon_force: Option<f32>) {
    if mood.sun_t > -0.02 && mood.sun_t < 1.02 {
        let r0 = 48.0 * 0.13;
        let e0 = elev_of(mood.sun_t);
        let rad = r0 * (1.0 + 0.25 * (1.0 - e0));
        let (cx, cy, elev) = arc(mood.sun_t, rad, lw, ground);
        let edge = smooth(-0.02, 0.05, mood.sun_t) * (1.0 - smooth(0.95, 1.02, mood.sun_t));
        let k = sun_force.unwrap_or(edge) * weather_veil(mood);
        if k > 0.01 {
            let hi = smooth(0.05, 0.6, elev);
            let core = mix_rgb(argb(255, 255, 148, 64), argb(255, 255, 246, 216), hi);
            let glow = mix_rgb(argb(255, 255, 140, 70), argb(255, 255, 230, 160), hi);
            let (gr, gg, gb) = rgb_of(glow);
            let grr = rad * (3.4 + 0.8 * (1.0 - elev));
            let halo = Path::new();
            halo.ellipse(cx - grr, cy - grr, grr * 2.0, grr * 2.0);
            g.fill_path(Brush::path_fade(&halo, cx, cy, argb((105.0 * k) as u8, gr, gg, gb), argb(0, gr, gg, gb)), &halo);
            let (cr, cg, cb) = rgb_of(core);
            if mood.is_clear && elev > 0.12 {
                let sa = (15.0 * k * smooth(0.12, 0.4, elev)) as u8;
                if sa > 0 {
                    for i in 0..6 {
                        let ang = i as f32 * std::f32::consts::PI / 3.0;
                        let path = Path::new();
                        path.poly(&[
                            (cx, cy),
                            (cx + (ang - 0.07).cos() * 48.0 * 1.6, cy + (ang - 0.07).sin() * 48.0 * 1.6),
                            (cx + (ang + 0.07).cos() * 48.0 * 1.6, cy + (ang + 0.07).sin() * 48.0 * 1.6),
                        ]);
                        g.fill_path(Brush::solid(argb(sa, gr, gg, gb)), &path);
                    }
                }
            }
            g.fill_ellipse(Brush::solid(argb((85.0 * k) as u8, cr, cg, cb)), cx - rad * 1.3, cy - rad * 1.3, rad * 2.6, rad * 2.6);
            g.fill_ellipse(Brush::solid(argb((245.0 * k) as u8, cr, cg, cb)), cx - rad, cy - rad, rad * 2.0, rad * 2.0);
        }
    }
    let (moon_draw, sunset_boost) = if moon_force.is_some() {
        (mood.moon_t, 0.0)
    } else {
        crate::scene::cycle_moon_slot(mood.sun_t, mood.moon_t)
    };
    if moon_draw > -0.02 && moon_draw < 1.02 {
        let mr = 48.0 * 0.115;
        let (mx, my, elev) = arc(moon_draw, mr, lw, ground);
        let edge = smooth(-0.02, 0.06, moon_draw) * (1.0 - smooth(0.94, 1.02, moon_draw));
        let natural = edge * (1.0 - 0.85 * mood.day_k);
        let k = moon_force.unwrap_or(natural.max(sunset_boost * 0.85)) * weather_veil(mood);
        if k > 0.01 {
            let halo = Path::new();
            halo.ellipse(mx - mr * 3.2, my - mr * 3.2, mr * 6.4, mr * 6.4);
            let ha = ((45.0 + 45.0 * mood.moon_phase) * k) as u8;
            g.fill_path(Brush::path_fade(&halo, mx, my, argb(ha, 200, 212, 255), argb(0, 200, 210, 255)), &halo);
            let hi = smooth(0.05, 0.5, elev);
            let tint = mix_rgb(argb(255, 255, 214, 160), argb(255, 238, 236, 220), hi);
            let (tr, tg, tb) = rgb_of(tint);
            g.fill_ellipse(Brush::solid(argb((235.0 * k) as u8, tr, tg, tb)), mx - mr, my - mr, mr * 2.0, mr * 2.0);
            g.fill_ellipse(Brush::solid(argb((36.0 * k) as u8, 120, 120, 130)), mx - mr * 0.45, my - mr * 0.35, mr * 0.5, mr * 0.45);
            g.fill_ellipse(Brush::solid(argb((36.0 * k) as u8, 120, 120, 130)), mx + mr * 0.05, my + mr * 0.1, mr * 0.4, mr * 0.35);
            if mood.moon_phase < 0.85 {
                let bite = 0.35 + (1.0 - mood.moon_phase) * 0.55;
                let hole = sky_at(mood, my, 48.0);
                let (hr, hg, hb) = rgb_of(hole);
                let hk = (255.0 * (k * 1.1).min(1.0)) as u8;
                g.fill_ellipse(Brush::solid(argb(hk, hr, hg, hb)), mx - mr + mr * bite, my - mr * 1.05, mr * 2.05, mr * 2.1);
            }
        }
    }
    let _ = (lw, ground);
}

fn draw_city_glow(g: &Graphics, mood: &SceneMood, lw: f32, ground: f32, region_id: &str) {
    if mood.lights_k <= 0.02 {
        return;
    }
    let (r, gc, b) = match region_id {
        "tokyo" => (255, 150, 190),
        "paris" => (255, 196, 120),
        "baria-vungtau" | "danang-hoian" => (120, 190, 230),
        _ => (255, 176, 110),
    };
    let a = (70.0 * mood.lights_k) as u8;
    let brush = Brush::vertical(0.0, ground - 22.0, lw, 23.0, argb(0, r, gc, b), argb(a, r, gc, b));
    g.fill_rect(brush, 0.0, ground - 22.0, lw, 23.0);
}

fn draw_snow_ground(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, ground: f32) {
    let amt = 0.55 + 0.45 * mood.snow_cover.max(if mood.is_snow { mood.snow_amt } else { 0.0 });
    let haze = mix_u32(argb(255, 120, 136, 190), argb(255, 226, 234, 246), mood.day_k);
    let (hr, hg, hb) = rgb_of(haze);
    let ha = ((if mood.day_k > 0.5 { 46.0 } else { 34.0 }) * amt) as u8;
    let band = Brush::vertical(0.0, ground - 12.0, lw, 16.0, argb(0, hr, hg, hb), argb(ha, hr, hg, hb));
    g.fill_rect(band, 0.0, ground - 12.0, lw, 16.0);
    let snow = mix_u32(argb(255, 150, 164, 206), argb(255, 236, 242, 252), mood.day_k);
    let snow = mix_u32(snow, argb(255, 246, 206, 220), 0.45 * mood.warm_k);
    let (sr, sg, sb) = rgb_of(snow);
    let a = (200.0 * amt) as u8;
    g.fill_rect(Brush::solid(argb(a, sr, sg, sb)), 0.0, ground - 0.6, lw, 1.6);
    g.fill_rect(Brush::solid(argb((90.0 * amt) as u8, sr, sg, sb)), 0.0, lh - 5.4, lw, 0.9);
    let mut rnd = NetRandom::new(77 + lw as i32);
    let mut x = -10.0_f32;
    while x < lw {
        let dw = 14.0 + rnd.next_double() as f32 * 30.0;
        let dh = 1.2 + rnd.next_double() as f32 * 1.6;
        g.fill_ellipse(Brush::solid(argb(a, sr, sg, sb)), x, ground - dh * 0.6, dw, dh + 0.8);
        x += dw * (0.8 + rnd.next_double() as f32 * 0.9);
    }
}

fn draw_built(g: &Graphics, mood: &SceneMood, built: &Built, time: f32) {
    let far = mix_rgba(mood.silhouette, mood.sky_bot, 0.45);
    g.fill_path(Brush::solid(from_rgba(far)), &built.far);
    let mid = mix_rgba(mood.silhouette, mood.sky_bot, 0.2);
    g.fill_path(Brush::solid(from_rgba(mid)), &built.mid);
    draw_water(g, mood, built, time);
    let night = mood.lights_k;
    for a in &built.accents {
        let mut c = mix_u32(a.day, a.night, night);
        if !a.glow {
            c = mix_u32(c, from_rgba(mood.silhouette), 0.25 * (1.0 - night));
        }
        g.fill_path(Brush::solid(c), &a.path);
    }
    let sil = mix_u32(from_rgba(mood.silhouette), argb(255, 58, 66, 92), 0.35 * night);
    g.fill_path(Brush::solid(sil), &built.sil);
    for s in &built.strokes {
        let base = s.color.unwrap_or(from_rgba(mood.silhouette));
        let col = if s.color.is_some() { mix_u32(base, from_rgba(mood.silhouette), night * 0.4) } else { base };
        g.draw_line(Pen::new(col, s.w), s.x0, s.y0, s.x1, s.y1);
    }
    if night > 0.02 {
        let win = Brush::solid(argb((210.0 * night) as u8, 255, 208, 126));
        for (i, w) in built.windows.iter().enumerate() {
            if (i + 1) % 9 == 0 && (time * 0.7 + i as f32).sin() < -0.6 {
                continue;
            }
            g.fill_rect(Brush::solid(argb((210.0 * night) as u8, 255, 208, 126)), w.x, w.y, w.w, w.h);
        }
        drop(win);
    }
    for light in &built.lights {
        if light.kind == LANTERN {
            let pulse = 0.85 + 0.15 * (time * 2.2 + light.phase).sin();
            let (r, gc, b) = rgb_of(light.color);
            g.fill_ellipse(Brush::solid(argb((60.0 * pulse) as u8, r, gc, b)), light.x - 2.6, light.y - 2.2, 5.2, 5.2);
            g.fill_ellipse(Brush::solid(argb(250, r, gc, b)), light.x - 1.1, light.y - 0.6, 2.2, 2.6);
        } else if light.kind == ROOF && night > 0.3 {
            let (r, gc, b) = rgb_of(light.color);
            g.fill_rect(Brush::solid(argb(200, r, gc, b)), light.x, light.y, light.w, light.h);
        }
    }
}

fn draw_water(g: &Graphics, mood: &SceneMood, built: &Built, time: f32) {
    let top = mix_u32(from_rgba(mood.sky_bot), argb(255, 40, 90, 130), 0.45);
    let bot = mix_u32(from_rgba(mood.ground), argb(255, 20, 50, 80), 0.5);
    let y0 = built.shore - 0.4;
    let y1 = built.ground + 0.8;
    for (x, w) in &built.water {
        let brush = Brush::vertical(*x, y0 - 0.5, *w, y1 - y0 + 1.0, top, bot);
        g.fill_rect(brush, *x, y0, *w, y1 - y0);
        let pen = Pen::new(argb((90.0 - 20.0 * mood.lights_k) as u8, 255, 255, 255), 0.5);
        let n = (*w / 9.0) as i32;
        for i in 0..n {
            let wx = x + ((i as f32 * 37.3 + time * (2.0 + (i % 3) as f32)) % w);
            let wy = y0 + 1.0 + (i % 3) as f32 * 1.1;
            g.draw_line(Pen::new(argb((90.0 - 20.0 * mood.lights_k) as u8, 255, 255, 255), 0.5), wx, wy, wx + 2.5, wy);
        }
        drop(pen);
    }
}

fn draw_ground(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, ground: f32) {
    let brush = Brush::vertical(0.0, ground - 1.0, lw, lh - ground + 2.0, from_rgba(mood.ground_hi), from_rgba(mood.ground));
    g.fill_rect(brush, 0.0, ground, lw, lh - ground + 1.0);
    g.draw_line(Pen::new(argb(160, mood.ground_hi.r, mood.ground_hi.g, mood.ground_hi.b), 1.2), 0.0, lh - 4.5, lw, lh - 4.5);
}

fn cloud_color(mood: &SceneMood) -> (u8, u8, u8) {
    let col = mix_u32(argb(255, 90, 98, 120), argb(255, 242, 246, 250), mood.day_k);
    let col = mix_u32(col, argb(255, 255, 196, 170), mood.warm_k * 0.7);
    rgb_of(col)
}

struct CloudPuff {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    speed: f32,
    alpha: f32,
}

/// Drop and cloud state for one bar. Rebuilt when the logical width changes.
/// The first advance is a single step so a one-frame render matches the old picture.
pub struct WeatherMotion {
    lw: i32,
    rain_ready: bool,
    far_clouds_ready: bool,
    near_clouds_ready: bool,
    last_time: Option<f64>,
    far_rain: Vec<DropS>,
    near_rain: Vec<DropS>,
    rain_rng: Option<NetRandom>,
    far_clouds: Vec<CloudPuff>,
    near_clouds: Vec<CloudPuff>,
    /// True after this frame created the rain seed. Both layers of that frame
    /// stay on the original step so a one-frame render does not gain wind.
    seeded_this_frame: bool,
    road: Vec<Veh>,
    road_lw: i32,
    sun_shown: Option<f32>,
    moon_shown: Option<f32>,
    body_time: Option<f64>,
    prev_day: Option<f32>,
    handoff_start: Option<f64>,
    handoff_from: f32,
    handoff_night: bool,
}

impl WeatherMotion {
    pub fn new() -> Self {
        Self {
            lw: -1,
            rain_ready: false,
            far_clouds_ready: false,
            near_clouds_ready: false,
            last_time: None,
            far_rain: Vec::new(),
            near_rain: Vec::new(),
            rain_rng: None,
            far_clouds: Vec::new(),
            near_clouds: Vec::new(),
            seeded_this_frame: false,
            road: Vec::new(),
            road_lw: -1,
            sun_shown: None,
            moon_shown: None,
            body_time: None,
            prev_day: None,
            handoff_start: None,
            handoff_from: 0.5,
            handoff_night: false,
        }
    }

    pub fn steps_for(&mut self, now: f64) -> f32 {
        self.seeded_this_frame = false;
        let steps = crate::pace::frame_steps(self.last_time, now);
        self.last_time = Some(now);
        steps
    }
}

fn seed_clouds(lw: f32, far: bool) -> Vec<CloudPuff> {
    let n = if far { 5 } else { 4 };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let seed = if far { i as i32 } else { i as i32 + 10 };
        let mut rnd = NetRandom::new(seed * 97 + lw as i32);
        let x = rnd.next_double() as f32 * lw;
        let y = if far { -2.0 } else { 48.0 * 0.02 + rnd.next_double() as f32 * 4.0 };
        let w = (if far { 90.0 } else { 70.0 }) + rnd.next_double() as f32 * (if far { 140.0 } else { 100.0 });
        let h = (if far { 14.0 } else { 12.0 }) + rnd.next_double() as f32 * 10.0;
        let speed = (if far { 0.08 } else { 0.16 }) + rnd.next_double() as f32 * (if far { 0.08 } else { 0.14 });
        let alpha = 0.55 + rnd.next_double() as f32 * 0.4;
        out.push(CloudPuff { x, y, w, h, speed, alpha });
    }
    out
}

fn draw_clouds(g: &Graphics, motion: &mut WeatherMotion, mood: &SceneMood, lw: f32, far: bool, steps: f32, live: bool) {
    let (r, gc, b) = cloud_color(mood);
    let wind = if mood.is_storm { 1.8 } else if mood.is_rainy { 1.25 } else { 0.7 };
    let fresh = motion.lw != lw as i32 || if far { !motion.far_clouds_ready } else { !motion.near_clouds_ready };
    if motion.lw != lw as i32 {
        motion.rain_ready = false;
        motion.far_clouds_ready = false;
        motion.near_clouds_ready = false;
        motion.lw = lw as i32;
    }
    if fresh {
        let seeded = seed_clouds(lw, far);
        if far {
            motion.far_clouds = seeded;
            motion.far_clouds_ready = true;
        } else {
            motion.near_clouds = seeded;
            motion.near_clouds_ready = true;
        }
    }
    // Seed frame stays at one step. Later frames let the far layer lag.
    let scale = if fresh { 1.0 } else { steps * crate::pace::cloud_parallax(false, far) };
    let mut base_a = if far { 70.0 } else { 110.0 };
    if mood.is_fog {
        base_a *= 0.7;
    }
    let cap = if far { 120.0 } else { 170.0 };
    let puffs = if far { &mut motion.far_clouds } else { &mut motion.near_clouds };
    for puff in puffs.iter_mut() {
        puff.x += puff.speed * wind * scale;
        let span = lw + puff.w + 10.0;
        if puff.x > lw + puff.w {
            puff.x -= span;
        }
        let a = (puff.alpha * base_a * (0.55 + mood.cloudiness)).clamp(0.0, cap) as u8;
        let brush_c = argb(a, r, gc, b);
        g.fill_ellipse(Brush::solid(brush_c), puff.x, puff.y + puff.h * 0.25, puff.w * 0.55, puff.h * 0.7);
        g.fill_ellipse(Brush::solid(brush_c), puff.x + puff.w * 0.28, puff.y, puff.w * 0.5, puff.h * 0.75);
        g.fill_ellipse(Brush::solid(brush_c), puff.x + puff.w * 0.48, puff.y + puff.h * 0.22, puff.w * 0.5, puff.h * 0.7);
        if live && !far && mood.day_k > 0.45 && !mood.is_storm {
            let shade = (14.0 * puff.alpha * mood.day_k).clamp(0.0, 22.0) as u8;
            if shade > 0 {
                g.fill_ellipse(Brush::solid(argb(shade, 18, 22, 28)), puff.x + puff.w * 0.15, 48.0 * 0.74, puff.w * 0.42, 2.6);
            }
        }
    }
}

struct DropS {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    len: f32,
    alpha: f32,
}

fn actor_rng(lw: i32, lh: f32) -> NetRandom {
    let mut rnd = NetRandom::new(11);
    for layer in 0..3 {
        let n = match layer {
            0 => 90.max(lw / 8),
            1 => 50.max(lw / 16),
            _ => 28.max(lw / 30),
        };
        for _ in 0..n {
            skip_flake(&mut rnd, layer);
        }
    }
    let _ = lh;
    rnd
}

fn make_drops(rnd: &mut NetRandom, n: i32, near: bool, lw: f32, lh: f32) -> Vec<DropS> {
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let x = rnd.next_double() as f32 * lw;
        let y = rnd.next_double() as f32 * lh;
        let vx = if near { 1.15 } else { 0.7 };
        let vy = if near { 5.0 + rnd.next_double() as f32 * 1.6 } else { 3.2 };
        let len = if near { 7.5 + rnd.next_double() as f32 * 4.0 } else { 5.0 };
        let alpha = if near { 0.5 + rnd.next_double() as f32 * 0.4 } else { 0.35 };
        out.push(DropS { x, y, vx, vy, len, alpha });
    }
    out
}

fn step_drops(drops: &mut [DropS], rnd: &mut NetRandom, lw: f32, lh: f32, speed: f32, near: bool, scale: f32, wind: f32) {
    for d in drops {
        d.x += (d.vx * speed + wind) * scale;
        d.y += d.vy * speed * scale;
        if d.y > lh + 4.0 {
            d.y = -d.len;
            d.x = rnd.next_double() as f32 * lw;
            if near && rnd.next_double() < 0.35 {
                // Ripple slot. The first frame rarely wraps, so this stays unused.
            }
        }
        if d.x < -8.0 {
            d.x += lw + 16.0;
        }
        if d.x > lw + 8.0 {
            d.x -= lw + 16.0;
        }
    }
}

fn ensure_rain(motion: &mut WeatherMotion, lw: f32, lh: f32) -> bool {
    if motion.rain_ready && motion.lw == lw as i32 {
        return false;
    }
    let mut rnd = actor_rng(lw as i32, lh);
    let far = make_drops(&mut rnd, 70, false, lw, lh);
    let close = make_drops(&mut rnd, 50, true, lw, lh);
    // Flies, stars, and the balloon sit between init and the first rain step.
    for _ in 0..8 * 5 {
        let _ = rnd.next_double();
    }
    let stars = 28.max(lw as i32 / 40);
    for _ in 0..stars * 5 {
        let _ = rnd.next_double();
    }
    let _ = rnd.next_double();
    motion.far_rain = far;
    motion.near_rain = close;
    motion.rain_rng = Some(rnd);
    motion.rain_ready = true;
    motion.lw = lw as i32;
    motion.seeded_this_frame = true;
    true
}

fn draw_rain(g: &Graphics, motion: &mut WeatherMotion, mood: &SceneMood, lw: f32, lh: f32, near: bool, steps: f32) {
    let fresh = ensure_rain(motion, lw, lh);
    let scale = if fresh { 1.0 } else { steps };
    let speed = if mood.is_storm { 1.45 } else { 1.0 };
    // Wind is applied only after the seed frame. The one-frame still stays put.
    let wind = if fresh || motion.seeded_this_frame {
        0.0
    } else if mood.is_storm {
        1.8
    } else {
        0.65
    };
    let mut rng = motion.rain_rng.take().unwrap_or_else(|| actor_rng(lw as i32, lh));
    step_drops(&mut motion.far_rain, &mut rng, lw, lh, speed, false, if near { 0.0 } else { scale }, if near { 0.0 } else { wind });
    if near {
        step_drops(&mut motion.near_rain, &mut rng, lw, lh, speed, true, scale, wind * 1.4);
    }
    motion.rain_rng = Some(rng);
    let drops = if near { &motion.near_rain } else { &motion.far_rain };
    let cap = if near { 200.0 } else { 130.0 };
    // Depth (thinner far streaks) only after the seed frame, so the still matches.
    let settled = !fresh && !motion.seeded_this_frame;
    for d in drops {
        let depth = if settled && !near { 0.72 } else { 1.0 };
        let a = (d.alpha * if near { 200.0 } else { 110.0 } * (0.7 + mood.rain_amt * 0.4) * depth).clamp(0.0, cap) as u8;
        let width = if !settled {
            if near { 1.35 } else { 1.0 }
        } else if near {
            1.2
        } else {
            0.75
        };
        let pen = Pen::flat(argb(a, if near { 210 } else { 180 }, if near { 228 } else { 206 }, 245), width);
        g.draw_line(pen, d.x, d.y, d.x + d.vx * 0.9, d.y + d.len);
    }
}

fn draw_stars(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, time: f64, live_glow: bool) {
    if mood.stars_k <= 0.01 {
        return;
    }
    let mut rnd = actor_rng(lw as i32, lh);
    let _far = make_drops(&mut rnd, 70, false, lw, lh);
    let _near = make_drops(&mut rnd, 50, true, lw, lh);
    for _ in 0..8 * 5 {
        let _ = rnd.next_double();
    }
    let n = 28.max(lw as i32 / 40);
    for i in 0..n {
        let x = rnd.next_double() as f32 * lw;
        let y = rnd.next_double() as f32 * (lh * 0.55);
        let size = 0.8 + rnd.next_double() as f32 * 1.4;
        let phase = rnd.next_double() as f32 * 6.0;
        let speed = 0.6 + rnd.next_double() as f32 * 1.8;
        let tw = 0.45 + 0.55 * (0.5 + 0.5 * (time as f32 * speed + phase).sin());
        let own = smooth((i % 3) as f32 * 0.18, 0.55 + (i % 3) as f32 * 0.18, mood.stars_k);
        let a = (tw * 210.0 * own * (1.0 - mood.cloudiness * 0.7)).clamp(0.0, 230.0) as u8;
        if a >= 8 {
            if live_glow && a > 150 {
                g.fill_ellipse(Brush::solid(argb(a / 5, 220, 230, 255)), x - size, y - size, size * 3.0, size * 3.0);
            }
            g.fill_ellipse(Brush::solid(argb(a, 230, 236, 255)), x, y, size, size);
        }
    }
}

fn skip_flake(rnd: &mut NetRandom, layer: i32) {
    let _y = rnd.next_double();
    let _x = rnd.next_double();
    let _vy = rnd.next_double();
    let _ph = rnd.next_double();
    let _fr = rnd.next_double();
    let _sw = rnd.next_double();
    let _sz = rnd.next_double();
    let _al = rnd.next_double();
    if layer >= 2 {
        let _gl = rnd.next_double();
    }
}

fn draw_lamps_and_windows(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, ground: f32, time: f64, live_glow: bool, pulse: f32) {
    let lk = mood.lights_k;
    let mut rnd = NetRandom::new(17 + lw as i32);
    let city_l = lw * 0.58;
    for i in 0..28 {
        let x = city_l + rnd.next_double() as f32 * (lw * 0.38);
        let y = ground - 4.0 - rnd.next_double() as f32 * (lh * 0.32);
        if y < 4.0 {
            continue;
        }
        let mut on = rnd.next_double() > 0.22;
        if on && rnd.next_double() > 0.85 {
            on = (time as f32 * 3.0 + i as f32).sin() > -0.4;
        }
        if !on {
            continue;
        }
        g.fill_rect(Brush::solid(argb((200.0 * lk) as u8, 255, 206, 120)), x, y, 1.6, 1.8);
        if live_glow {
            let spread = crate::wasapi::audio_bar(i as usize);
            let ga = (36.0 * lk * (pulse + 0.28 * spread)).min(255.0) as u8;
            if ga > 0 {
                g.fill_ellipse(Brush::solid(argb(ga, 255, 196, 110)), x - 2.4, y - 1.8, 6.4, 5.4);
            }
        }
    }
    let n = 3.max(lw as i32 / 280);
    let head = mix_u32(argb(220, 70, 66, 60), argb(220, 255, 220, 150), lk);
    let mut cone_a = 70.0 * lk;
    if mood.is_rainy {
        cone_a *= 1.2;
    }
    if mood.is_snow {
        cone_a *= 1.35;
    }
    for i in 0..n {
        let x = 40.0 + i as f32 * (lw / n as f32) + 20.0;
        let h = 9.0 + (i % 3) as f32;
        let y1 = ground + 2.0;
        g.draw_line(Pen::new(argb(180, 20, 18, 16), 1.2), x, y1, x, y1 - h);
        if live_glow {
            let flick = if mood.is_storm { 0.72 + 0.28 * (time as f32 * 9.0 + i as f32).sin().abs() } else { 1.0 };
            let ha = (26.0 * lk * pulse * flick).min(255.0) as u8;
            if ha > 0 {
                g.fill_ellipse(Brush::solid(argb(ha, 255, 196, 120)), x - 10.0, y1 - h - 11.0, 20.0, 16.0);
            }
        }
        g.fill_ellipse(Brush::solid(head), x - 1.5, y1 - h - 2.2, 3.2, 2.6);
        let cone = Path::new();
        cone.poly(&[(x, y1 - h), (x - 9.0, y1 + 2.0), (x + 9.0, y1 + 2.0)]);
        g.fill_path(Brush::path_fade(&cone, x, y1 - h + 2.0, argb(cone_a as u8, 255, 214, 140), argb(0, 255, 214, 140)), &cone);
    }
}

fn draw_snow_layer(g: &Graphics, mood: &SceneMood, lw: f32, lh: f32, time: f64, only: i32, live: bool) {
    let mut rnd = NetRandom::new(11);
    let wind = 2.2 + 3.2 * (time * 0.11).sin() + 1.2 * (time * 0.37 + 1.3).sin();
    let dt = 1.0 / 30.0;
    let base = mix_u32(argb(255, 186, 198, 232), argb(255, 246, 249, 255), mood.day_k);
    let base = mix_u32(base, argb(255, 255, 222, 232), 0.35 * mood.warm_k);
    let (br, bg, bb) = rgb_of(base);
    for layer in 0..3 {
        let count = match layer {
            0 => 90.max(lw as i32 / 8),
            1 => 50.max(lw as i32 / 16),
            _ => 28.max(lw as i32 / 30),
        };
        let shown = (count as f32 * (0.35 + 0.65 * mood.snow_amt)) as i32;
        let wind_k = match layer {
            0 => 0.45,
            1 => 0.75,
            _ => 1.0,
        };
        let layer_a = match layer {
            0 => 0.7,
            1 => 0.9,
            _ => 1.0,
        };
        for i in 0..count {
            let y0 = rnd.next_double() as f32 * (lh + 6.0) - 4.0;
            let x = rnd.next_double() as f32 * lw;
            let vy = match layer {
                0 => 2.6 + rnd.next_double() as f32 * 2.2,
                1 => 6.0 + rnd.next_double() as f32 * 3.5,
                _ => 10.0 + rnd.next_double() as f32 * 6.0,
            };
            let phase = rnd.next_double() as f32 * 6.28;
            let freq = match layer {
                0 => 0.35 + rnd.next_double() as f32 * 0.3,
                1 => 0.55 + rnd.next_double() as f32 * 0.45,
                _ => 0.7 + rnd.next_double() as f32 * 0.6,
            };
            let sway = match layer {
                0 => 1.2 + rnd.next_double() as f32 * 1.4,
                1 => 2.2 + rnd.next_double() as f32 * 2.2,
                _ => 3.5 + rnd.next_double() as f32 * 3.0,
            };
            let size = match layer {
                0 => 1.0 + rnd.next_double() as f32 * 0.45,
                1 => 1.6 + rnd.next_double() as f32 * 0.6,
                _ => 2.3 + rnd.next_double() as f32 * 0.9,
            };
            let alpha = match layer {
                0 => 0.5 + rnd.next_double() as f32 * 0.25,
                1 => 0.72 + rnd.next_double() as f32 * 0.23,
                _ => 0.85 + rnd.next_double() as f32 * 0.15,
            };
            if layer >= 2 {
                let _glint = rnd.next_double();
            }
            if layer != only || i >= shown {
                continue;
            }
            let mut x = x + (wind * wind_k * dt) as f32;
            let y = y0 + vy * dt as f32;
            x += (time as f32 * freq + phase).sin() * sway;
            let mut s = if layer == 2 { size * (0.9 + 0.1 * (time as f32 * 4.0 + phase).sin()) } else { size };
            if live {
                s *= match layer {
                    0 => 0.8,
                    2 => 1.12,
                    _ => 1.0,
                };
            }
            let a = (255.0 * alpha * layer_a).clamp(0.0, 255.0) as u8;
            if layer == 0 {
                g.fill_rect(Brush::solid(argb(a, br, bg, bb)), x, y, s, s);
            } else {
                g.fill_ellipse(Brush::solid(argb(a, br, bg, bb)), x, y, s, s);
            }
            if live && layer == 2 && i % 5 == 0 {
                g.fill_ellipse(Brush::solid(argb(a / 3, 255, 255, 255)), x - 0.6, y - 0.6, s + 1.4, s + 1.4);
            }
        }
    }
}

fn draw_train(g: &Graphics, cfg: &AppConfig, mood: &SceneMood, lw: f32, ground: f32, time: f64, origin: &mut Option<f64>, anchor: &mut Option<(f32, f64)>, full: bool, debug: Option<f64>, cutouts: &[Rect], bar: Rect, width: u32, height: u32, span_a: &mut Vec<(i32, i32)>, span_b: &mut Vec<(i32, i32)>, span_l: &mut Vec<(f32, f32)>, live: bool) {
    let scale = (height as f32 / 48.0).max(0.5);
    layout::free_spans_reuse(span_a, span_b, cutouts, bar, width as i32, 0, 8);
    span_l.clear();
    if span_a.is_empty() {
        span_l.push((0.0, lw));
    } else {
        span_l.extend(span_a.iter().map(|(l, r)| (*l as f32 / scale, *r as f32 / scale)));
    }
    let (sl, sr) = transit::station_span(span_l, lw);
    // With no icon gaps the C# host centres a 168 px platform and a full-size
    // train. The behaviour tests use cutouts and the shorter 90 px consist.
    let (train_w, stop_left, plat_l, plat_w, s) = if cutouts.is_empty() {
        let mut plat_l = sl + 2.0;
        let mut plat_r = sr - 2.0;
        if plat_r - plat_l > 168.0 {
            let mid = (plat_l + plat_r) * 0.5;
            plat_l = mid - 84.0;
            plat_r = mid + 84.0;
        }
        let train_w = 176.0 * 0.8;
        let stop = (plat_l + plat_r) * 0.5 - train_w * 0.5;
        (train_w, stop, plat_l, (plat_r - plat_l).max(1.0), 0.8_f32)
    } else {
        let train_w = 90.0_f32;
        let stop = (sl + 12.0).min(lw - train_w);
        let plat_w = ((sr - sl).max(40.0)) * 0.35;
        (train_w, stop, sl, plat_w, 90.0 / (176.0 * 0.8))
    };
    let period = (cfg.train_crossing_minutes as f64 * 60.0).max(1.0);
    let seed = transit::train_stop_start() + 0.25 * 0.06;
    let phase0 = *origin.get_or_insert(seed - time / period);
    let p = debug.unwrap_or_else(|| transit::cycle(phase0, time, period));
    let target = stop_left.max(0.0);
    let stop = if live {
        let (prev, prev_t) = anchor.unwrap_or((target, time));
        let dt = (time - prev_t) as f32;
        let next = transit::ease_anchor(prev, target, dt);
        *anchor = Some((next, time));
        next
    } else {
        *anchor = Some((target, time));
        target
    };
    let st = transit::train_evaluate(p, lw, train_w, stop);
    // The rail sits below the scenery ground: height minus max(7, 20% of height).
    let lh = ground / 0.72;
    let rail_y = lh - 7.0_f32.max(lh * 0.20);
    let y = rail_y - 1.2;
    let plat_top = rail_y - 0.8;
    let concrete = mix_u32(argb(255, 54, 58, 74), argb(255, 150, 150, 148), mood.day_k);
    g.fill_rect(Brush::solid(concrete), plat_l, plat_top, plat_w, 3.7);
    g.fill_rect(Brush::solid(argb(210, 232, 196, 70)), plat_l, plat_top, plat_w, 0.9);
    if !st.visible {
        return;
    }
    if mood.lights_k > 0.03 {
        let cone = Path::new();
        cone.poly(&[
            (st.x + train_w - 3.0, y - 6.5),
            (st.x + train_w + 60.0, y - 13.0),
            (st.x + train_w + 60.0, y + 3.0),
        ]);
        let a = (70.0 * mood.lights_k) as u8;
        g.fill_path(Brush::path_fade(&cone, st.x + train_w, y - 6.0, argb(a, 255, 236, 190), argb(0, 255, 236, 190)), &cone);
    }
    let mut x = st.x;
    let wa = (140.0 + 80.0 * mood.lights_k.max(if mood.is_rainy { 1.0 } else { 0.0 })) as u8;
    let win = argb(wa, 255, 210, 120);
    for idx in 0..3 {
        let body = argb(255, 54 + idx * 2, 38, 42);
        g.fill_rect(Brush::solid(body), x, y - 14.0 * s, 38.0 * s, 12.0 * s);
        g.fill_rect(Brush::solid(argb(255, 34, 24, 28)), x - 0.5 * s, y - 16.0 * s, 39.0 * s, 2.4 * s);
        for i in [0, 2] {
            g.fill_rect(Brush::solid(win), x + (5.0 + i as f32 * 11.0) * s, y - 12.0 * s, 6.0 * s, 5.0 * s);
        }
        g.fill_rect(Brush::solid(argb(255, 78 + idx * 2, 54, 58)), x + 16.0 * s, y - 12.4 * s, 6.0 * s, 9.6 * s);
        if st.doors > 0.01 {
            g.fill_rect(Brush::solid(argb((235.0 * st.doors) as u8, 255, 226, 160)), x + 16.6 * s, y - 11.8 * s, 4.8 * s * (0.35 + 0.65 * st.doors), 8.8 * s);
        }
        x += 40.0 * s;
    }
    g.fill_rect(Brush::solid(argb(255, 48, 36, 40)), x + 6.0 * s, y - 13.0 * s, 36.0 * s, 11.0 * s);
    g.fill_ellipse(Brush::solid(argb(255, 48, 36, 40)), x + 34.0 * s, y - 13.0 * s, 12.0 * s, 11.0 * s);
    g.fill_rect(Brush::solid(argb(255, 62, 42, 44)), x, y - 18.0 * s, 16.0 * s, 16.0 * s);
    g.fill_rect(Brush::solid(argb(255, 36, 24, 26)), x - s, y - 20.0 * s, 18.0 * s, 3.0 * s);
    let lwa = (160.0 + 70.0 * mood.lights_k.max(if mood.is_rainy { 1.0 } else { 0.0 })) as u8;
    g.fill_rect(Brush::solid(argb(lwa, 255, 214, 130)), x + 3.0 * s, y - 16.0 * s, 5.0 * s, 5.0 * s);
    g.fill_rect(Brush::solid(argb(lwa, 255, 214, 130)), x + 9.0 * s, y - 16.0 * s, 5.0 * s, 5.0 * s);
    g.fill_ellipse(Brush::solid(argb((180.0 + 75.0 * mood.lights_k) as u8, 255, 236, 180)), x + 46.0 * s, y - 11.0 * s, 4.2 * s, 4.2 * s);
    if full && ((st.alighting > 0.0 && st.alighting < 1.0) || (st.boarding > 0.0 && st.boarding < 1.0)) {
        let shirts = [(214u8, 90u8, 80u8), (70, 130, 200), (232, 180, 60), (96, 170, 120), (170, 100, 190), (236, 236, 232)];
        let n = 6i32;
        g.crisp();
        for k in 0..n {
            let door = k / 2;
            let dir = if k % 2 == 0 { -1.0 } else { 1.0 };
            let door_x = st.x + (door as f32 * 22.0 + 10.0);
            if door_x < sl + 4.0 || door_x > sr - 4.0 {
                continue;
            }
            let (progress, color_i) = if st.alighting > 0.0 && st.alighting < 1.0 {
                (transit::passenger_walk(st.alighting, k, n), k)
            } else {
                (transit::passenger_walk(st.boarding, k, n), k + 3)
            };
            if progress <= 0.0 || progress >= 1.0 {
                continue;
            }
            let along = if st.boarding > 0.0 && st.boarding < 1.0 { 1.0 - progress } else { progress };
            let px = (door_x + dir * (10.0 + 8.0 * along)).floor();
            let (r, gc, b) = shirts[(color_i as usize) % shirts.len()];
            let mix = 0.45 + 0.55 * mood.day_k;
            let rr = (30.0 + (r as f32 - 30.0) * mix) as u8;
            let gg = (34.0 + (gc as f32 - 34.0) * mix) as u8;
            let bb = (48.0 + (b as f32 - 48.0) * mix) as u8;
            g.fill_rect(Brush::solid(argb(255, rr, gg, bb)), px, (ground - 7.0).floor(), 3.0, 4.0);
        }
        g.smooth();
    }
}

fn draw_plane(g: &Graphics, cfg: &AppConfig, mood: &SceneMood, lw: f32, ground: f32, time: f64, origin: &mut Option<f64>, debug: Option<f64>, full: bool) {
    let period = (cfg.airplane_cycle_minutes as f64 * 60.0).max(1.0);
    // DrawFlight stores seed - time/period so the first frame is a little into the climb.
    let seed = 0.20 + 0.15 * 0.28;
    let phase0 = if full { *origin.get_or_insert(seed - time / period) } else { 0.0 };
    let p = debug.unwrap_or_else(|| transit::cycle(phase0, time, period));
    let st = transit::plane_evaluate(p, lw);
    if !st.visible {
        return;
    }
    let cy = ground / 0.72 - 2.7 - st.alt - 5.2;
    let fus = mix_u32(argb(255, 112, 122, 148), argb(255, 240, 242, 248), mood.day_k * if mood.is_rainy { 0.88 } else { 1.0 });
    g.fill_ellipse(Brush::solid(fus), st.x - 14.0, cy - 3.7, 31.0, 7.4);
    let _ = time;
}

fn draw_hud(buf: &mut [u8], width: u32, height: u32, mood: &SceneMood) {
    let Some(g) = Graphics::from_bgra(buf, width, height) else { return };
    let scale = (height as f32 / 48.0).max(0.5);
    g.scale(scale);
    let text = format!("{} {}", mood.temperature_text, mood.condition);
    g.draw_string(&text, 11.0, 8.0, 6.0, argb(120, 0, 0, 0));
    g.draw_string(&text, 11.0, 8.0, 5.0, argb(250, 248, 250, 255));
}

fn dim_under_icons(px: &mut [u8], w: u32, h: u32, cutouts: &[Rect], bar: Rect) {
    // Color.FromArgb(46, 6, 8, 14) over each cutout. The panorama stays visible.
    let a = 46u32;
    let (sb, sg, sr) = (14u32, 8u32, 6u32);
    let inv = 255 - a;
    for c in cutouts {
        let x0 = (c.x - bar.x).max(0) as usize;
        let x1 = ((c.x + c.w - bar.x).max(0) as usize).min(w as usize);
        let y0 = (c.y - bar.y).max(0) as usize;
        let y1 = ((c.y + c.h - bar.y).max(0) as usize).min(h as usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * w as usize + x) * 4;
                px[i] = ((sb * a + px[i] as u32 * inv) / 255) as u8;
                px[i + 1] = ((sg * a + px[i + 1] as u32 * inv) / 255) as u8;
                px[i + 2] = ((sr * a + px[i + 2] as u32 * inv) / 255) as u8;
                px[i + 3] = ((a * 255 + px[i + 3] as u32 * inv) / 255) as u8;
            }
        }
    }
}

fn punch(px: &mut [u8], w: u32, h: u32, cfg: &AppConfig, cutouts: &[Rect], bar: Rect) {
    let scale = h as f32 / 48.0;
    let pad = if cfg.show_icon_padding { (2.0 * scale).round().max(2.0) as i32 } else { 0 };
    let feather = if cfg.show_icon_padding { (6.0 * scale).round().max(4.0) as i32 } else { (1.5 * scale).round().max(1.0) as i32 };
    let vis = layout::column_visibility(cutouts, bar, w as i32, pad, feather);
    for x in 0..w as usize {
        let v = vis.get(x).copied().unwrap_or(1.0);
        if v >= 0.999 {
            continue;
        }
        for y in 0..h as usize {
            let i = (y * w as usize + x) * 4;
            for c in 0..4 {
                px[i + c] = (px[i + c] as f32 * v) as u8;
            }
        }
    }
}

fn build(region_id: &str, lw: f32, lh: f32, spans: &[(f32, f32)]) -> Built {
    let region = regions::get(region_id);
    let ground = lh * 0.72;
    let shore = if region.water2 != WaterKind::None { ground - 3.6 } else { ground };
    let sil = Path::new();
    let far = Path::new();
    let mid = Path::new();
    let mut accents = Vec::new();
    let mut strokes = Vec::new();
    let mut windows = Vec::new();
    let mut lights = Vec::new();
    let mut water = Vec::new();
    let mut rnd = NetRandom::new(4242 + lw as i32);
    fill_skyline(&mid, &far, &mut accents, &mut windows, &mut strokes, &mut rnd, region.filler, lw, shore, lh);
    if region.water2 == WaterKind::River || region.water2 == WaterKind::Sea {
        water.push((0.0, lw));
    }
    place_landmarks(region, lw, ground, spans, &sil, &far, &mut accents, &mut strokes, &mut windows, &mut lights, &mut water);
    Built { sil, far, mid, accents, strokes, windows, lights, water, shore, ground }
}

fn sail(path: &Path, b: f32, x0: f32, w: f32, h: f32, apex: f32) {
    let ax = x0 + w * apex;
    path.start();
    path.bezier(&[(x0, b - 2.6), (x0 + w * 0.04, b - 2.6 - h * 0.7), (ax - w * 0.2, b - 2.6 - h * 0.97), (ax, b - 2.6 - h)]);
    path.bezier(&[(ax, b - 2.6 - h), (ax + w * 0.28, b - 2.6 - h * 0.55), (x0 + w * 0.86, b - 2.6 - h * 0.2), (x0 + w, b - 2.6)]);
    path.close();
}

fn palm(strokes: &mut Vec<Stroke>, rnd: &mut NetRandom, x: f32, base_y: f32, hgt: f32, lean: f32) {
    let tx = x + lean;
    let ty = base_y - hgt;
    strokes.push(Stroke { x0: x, y0: base_y, x1: x + lean * 0.5, y1: base_y - hgt * 0.5, w: 1.1, color: None });
    strokes.push(Stroke { x0: x + lean * 0.5, y0: base_y - hgt * 0.5, x1: tx, y1: ty, w: 0.95, color: None });
    for i in 0..6 {
        let a = -2.9 + i as f32 * 0.95 + rnd.next_double() as f32 * 0.2;
        let len = 4.6 + rnd.next_double() as f32 * 1.6;
        let ex = tx + a.cos() * len;
        let ey = ty + a.sin() * len * 0.55 + 1.6;
        let mx = (tx + ex) / 2.0;
        let my = ty + a.sin() * len * 0.3 - 0.6;
        strokes.push(Stroke { x0: tx, y0: ty, x1: mx, y1: my, w: 0.9, color: None });
        strokes.push(Stroke { x0: mx, y0: my, x1: ex, y1: ey, w: 0.75, color: None });
    }
}

fn fill_skyline(mid: &Path, far: &Path, accents: &mut Vec<Accent>, windows: &mut Vec<Win>, strokes: &mut Vec<Stroke>, rnd: &mut NetRandom, filler: &str, lw: f32, b: f32, lh: f32) {
    let mut x = -4.0_f32;
    match filler {
        "metro" => {
            while x < lw {
                let bw = 5.0 + rnd.next_double() as f32 * 8.0;
                let bh = 5.0 + (rnd.next_double() as f32).powf(1.6) * 13.0;
                mid.rect(x, b - bh, bw, bh + 1.0);
                if rnd.next_double() < 0.25 {
                    mid.rect(x + bw * 0.4, b - bh - 2.0, 0.7, 2.0);
                }
                add_windows(windows, rnd, x, b - bh, bw, bh, 2.2, 0.45);
                x += bw + 0.8 + rnd.next_double() as f32 * 2.5;
            }
        }
        "oldquarter" => {
            while x < lw {
                if rnd.next_double() < 0.22 {
                    let th = 6.0 + rnd.next_double() as f32 * 4.0;
                    mid.ellipse(x, b - th, th * 1.1, th);
                    mid.rect(x + th * 0.5, b - 2.0, 0.9, 3.0);
                    x += th * 1.1 + 1.0;
                    continue;
                }
                let bw = 3.0 + rnd.next_double() as f32 * 2.5;
                let bh = 5.0 + rnd.next_double() as f32 * 5.0;
                mid.rect(x, b - bh, bw, bh + 1.0);
                mid.poly(&[(x - 0.3, b - bh), (x + bw / 2.0, b - bh - 1.4), (x + bw + 0.3, b - bh)]);
                add_windows(windows, rnd, x, b - bh, bw, bh, 2.2, 0.5);
                x += bw + 0.5;
            }
        }
        "haussmann" => {
            while x < lw {
                let bw = 8.0 + rnd.next_double() as f32 * 6.0;
                let bh = 6.0 + rnd.next_double() as f32 * 3.0;
                mid.rect(x, b - bh, bw, bh + 1.0);
                mid.poly(&[(x, b - bh), (x + 1.2, b - bh - 2.6), (x + bw - 1.2, b - bh - 2.6), (x + bw, b - bh)]);
                if rnd.next_double() < 0.6 {
                    let cx = x + 2.0 + rnd.next_double() as f32 * (bw - 4.0);
                    mid.rect(cx, b - bh - 4.0, 1.0, 1.6);
                }
                add_windows(windows, rnd, x, b - bh, bw, bh, 2.0, 0.6);
                x += bw + 0.4;
            }
        }
        "tokyo" => {
            let blossoms = Path::new();
            while x < lw {
                if rnd.next_double() < 0.2 {
                    let th = 5.0 + rnd.next_double() as f32 * 3.0;
                    // Own path: a blossom ellipse inside the silhouette path is lost to the fill.
                    blossoms.ellipse(x, b - th - 1.5, th * 1.3, th);
                    mid.rect(x + th * 0.6, b - 2.5, 0.9, 3.5);
                    x += th * 1.3 + 1.0;
                    continue;
                }
                let bw = 4.0 + rnd.next_double() as f32 * 7.0;
                let bh = 4.0 + (rnd.next_double() as f32).powf(1.4) * 10.0;
                mid.rect(x, b - bh, bw, bh + 1.0);
                add_windows(windows, rnd, x, b - bh, bw, bh, 2.0, 0.5);
                x += bw + 0.6 + rnd.next_double() as f32 * 1.5;
            }
            accents.push(Accent { path: blossoms, day: argb(255, 238, 168, 196), night: argb(255, 120, 78, 104), glow: false });
        }
        "coast" => {
            while x < lw {
                if rnd.next_double() < 0.3 {
                    let hgt = 7.0 + rnd.next_double() as f32 * 4.0;
                    let lean = -1.5 + rnd.next_double() as f32 * 3.0;
                    palm(strokes, rnd, x + 2.0, b + 0.5, hgt, lean);
                    x += 7.0;
                    continue;
                }
                let bw = 5.0 + rnd.next_double() as f32 * 6.0;
                let bh = 3.0 + rnd.next_double() as f32 * 5.0;
                mid.rect(x, b - bh, bw, bh + 1.0);
                mid.poly(&[(x - 0.6, b - bh), (x + bw / 2.0, b - bh - 2.0), (x + bw + 0.6, b - bh)]);
                add_windows(windows, rnd, x, b - bh, bw, bh, 2.4, 0.4);
                x += bw + 3.0 + rnd.next_double() as f32 * 9.0;
            }
        }
        "hoian" => {
            while x < lw {
                let bw = 6.0 + rnd.next_double() as f32 * 5.0;
                let bh = 3.5 + rnd.next_double() as f32 * 2.5;
                mid.rect(x, b - bh, bw, bh + 1.0);
                mid.poly(&[(x - 1.2, b - bh), (x + 1.0, b - bh - 2.4), (x + bw - 1.0, b - bh - 2.4), (x + bw + 1.2, b - bh)]);
                add_windows(windows, rnd, x, b - bh, bw, bh, 2.4, 0.5);
                if rnd.next_double() < 0.3 {
                    let th = 6.0 + rnd.next_double() as f32 * 3.0;
                    mid.ellipse(x + bw + 1.0, b - th, th, th);
                    x += th + 1.0;
                }
                x += bw + 1.5;
            }
        }
        "harbour" => {
            while x < lw {
                let bw = 4.0 + rnd.next_double() as f32 * 6.0;
                let bh = 4.0 + (rnd.next_double() as f32).powf(1.5) * 11.0;
                mid.rect(x, b - bh, bw, bh + 1.0);
                if rnd.next_double() < 0.2 {
                    mid.poly(&[(x, b - bh), (x + bw * 0.5, b - bh - 2.2), (x + bw, b - bh)]);
                }
                add_windows(windows, rnd, x, b - bh, bw, bh, 2.1, 0.5);
                x += bw + 0.8 + rnd.next_double() as f32 * 3.0;
            }
        }
        "manhattan" => {
            while x < lw {
                let bw = 4.0 + rnd.next_double() as f32 * 4.0;
                let bh = 7.0 + (rnd.next_double() as f32).powf(1.2) * 16.0;
                mid.rect(x, b - bh, bw, bh + 1.0);
                if rnd.next_double() < 0.3 {
                    let tx = x + bw * 0.3;
                    mid.rect(tx, b - bh - 2.6, 1.9, 2.0);
                    mid.poly(&[(tx - 0.2, b - bh - 2.6), (tx + 0.95, b - bh - 3.6), (tx + 2.1, b - bh - 2.6)]);
                    mid.rect(tx + 0.2, b - bh - 0.7, 0.3, 0.8);
                    mid.rect(tx + 1.4, b - bh - 0.7, 0.3, 0.8);
                }
                add_windows(windows, rnd, x, b - bh, bw, bh, 1.9, 0.55);
                x += bw + 0.3 + rnd.next_double() as f32 * 0.7;
            }
        }
        _ => {
            let mut crest = vec![(0.0_f32, b + 1.0)];
            let mut cx = 0.0_f32;
            while cx < lw {
                let span = 70.0 + rnd.next_double() as f32 * 120.0;
                crest.push(((cx + span * 0.5).min(lw), b - (4.0 + rnd.next_double() as f32 * 8.0)));
                cx += span;
            }
            crest.push((lw, b + 1.0));
            far.start();
            far.line(0.0, lh, 0.0, b + 1.0);
            far.curve(&crest, 0.45);
            far.line(lw, b + 1.0, lw, lh);
            far.close();
            while x < lw {
                if rnd.next_double() < 0.55 {
                    let th = 5.0 + rnd.next_double() as f32 * 6.0;
                    mid.ellipse(x, b - th, th * 0.9, th);
                    mid.rect(x + th * 0.4, b - 2.0, 0.9, 3.0);
                    x += th + 2.0 + rnd.next_double() as f32 * 10.0;
                } else {
                    let bw = 5.0 + rnd.next_double() as f32 * 4.0;
                    let bh = 3.0 + rnd.next_double() as f32 * 3.0;
                    mid.rect(x, b - bh, bw, bh + 1.0);
                    mid.poly(&[(x - 0.8, b - bh), (x + bw / 2.0, b - bh - 2.2), (x + bw + 0.8, b - bh)]);
                    add_windows(windows, rnd, x, b - bh, bw, bh, 2.4, 0.5);
                    x += bw + 4.0 + rnd.next_double() as f32 * 14.0;
                }
            }
        }
    }
}

fn add_windows(windows: &mut Vec<Win>, rnd: &mut NetRandom, x: f32, y: f32, w: f32, h: f32, cell: f32, density: f64) {
    let mut yy = y + 1.2;
    while yy < y + h - 1.2 {
        let mut xx = x + 1.0;
        while xx < x + w - 1.4 {
            if rnd.next_double() < density {
                windows.push(Win { x: xx, y: yy, w: 0.9, h: 1.0 });
            }
            xx += cell * 0.9;
        }
        yy += cell;
    }
}

fn place_landmarks(region: &regions::RegionProfile, lw: f32, ground: f32, spans: &[(f32, f32)], sil: &Path, far: &Path, accents: &mut Vec<Accent>, strokes: &mut Vec<Stroke>, windows: &mut Vec<Win>, lights: &mut Vec<Light>, water: &mut Vec<(f32, f32)>) {
    let b = ground + 0.6;
    let widths: Vec<f32> = region.landmarks.iter().map(|id| landmark_width(id)).collect();
    let origins = layout::landmark_origins(&widths, spans, lw);
    for ((id, width), origin) in region.landmarks.iter().zip(widths).zip(origins) {
        let Some(x) = origin else { continue };
        landmark(id, x, width, b, region.water2, sil, far, accents, strokes, windows, lights, water);
    }
}

fn landmark_width(id: &str) -> f32 {
    match id {
        "landmark81" => 15.0,
        "bitexco" => 13.0,
        "notredame-sg" => 21.0,
        "baSonBridge" => 66.0,
        "turtle-tower" => 30.0,
        "longbien" => 86.0,
        "one-pillar" => 17.0,
        "thehuc" => 30.0,
        "fuji" => 112.0,
        "tokyo-tower" => 19.0,
        "torii" => 17.0,
        "sakura" => 34.0,
        "eiffel" => 25.0,
        "arc-triomphe" => 22.0,
        "dome" => 22.0,
        "opera-house" => 40.0,
        "harbour-bridge" => 84.0,
        "sydney-tower" => 14.0,
        "dragon-bridge" => 92.0,
        "golden-bridge" => 58.0,
        "hoian-lanterns" => 46.0,
        _ => 20.0,
    }
}

fn landmark(id: &str, x: f32, lw: f32, b: f32, water: WaterKind, sil: &Path, far: &Path, accents: &mut Vec<Accent>, strokes: &mut Vec<Stroke>, windows: &mut Vec<Win>, lights: &mut Vec<Light>, water_segs: &mut Vec<(f32, f32)>) {
    let c = x + lw / 2.0;
    match id {
        "landmark81" => {
            sil.poly(&[
                (x + 1.0, b),
                (x + 1.0, b - 17.0),
                (x + 2.6, b - 17.0),
                (x + 2.6, b - 22.5),
                (x + 4.4, b - 22.5),
                (x + 4.4, b - 26.5),
                (c - 1.6, b - 26.5),
                (c - 1.6, b - 29.5),
                (c - 0.35, b - 29.5),
                (c, b - 33.5),
                (c + 0.35, b - 29.5),
                (c + 1.6, b - 29.5),
                (c + 1.6, b - 25.0),
                (x + lw - 4.4, b - 25.0),
                (x + lw - 4.4, b - 20.5),
                (x + lw - 2.6, b - 20.5),
                (x + lw - 2.6, b - 15.0),
                (x + lw - 1.0, b - 15.0),
                (x + lw - 1.0, b),
            ]);
            lights.push(Light { kind: ROOF, x: c - 1.6, y: b - 29.4, w: 3.2, h: 0.8, color: argb(255, 120, 200, 255), phase: 0.0 });
        }
        "bitexco" => {
            sil.poly(&[(x + 3.0, b), (x + 2.5, b - 12.0), (x + 3.2, b - 20.0), (x + 5.0, b - 25.5), (x + 9.0, b - 23.0), (x + 9.6, b - 12.0), (x + 9.2, b)]);
            sil.ellipse(x + 6.8, b - 19.2, 6.2, 1.7);
        }
        "notredame-sg" => {
            let path = Path::new();
            path.rect(x + 4.0, b - 9.0, 13.0, 9.0);
            path.poly(&[(x + 4.0, b - 9.0), (x + 10.5, b - 13.0), (x + 17.0, b - 9.0)]);
            path.rect(x + 2.0, b - 15.0, 4.2, 15.0);
            path.rect(x + 14.8, b - 15.0, 4.2, 15.0);
            accents.push(Accent { path, day: argb(255, 168, 82, 62), night: argb(255, 70, 40, 40), glow: false });
            sil.poly(&[(x + 1.8, b - 15.0), (x + 4.1, b - 22.0), (x + 6.4, b - 15.0)]);
            sil.poly(&[(x + 14.6, b - 15.0), (x + 16.9, b - 22.0), (x + 19.2, b - 15.0)]);
        }
        "baSonBridge" => {
            let deck = b - 3.0;
            sil.rect(x, deck, lw, 1.3);
            let px = x + lw * 0.36;
            sil.poly(&[(px - 1.6, b), (px + 3.6, b - 23.0), (px + 5.0, b - 22.6), (px + 0.8, b)]);
            for i in 0..9 {
                let ty = b - 21.0 + i as f32 * 1.6;
                let tx = px + 3.9 - i as f32 * 0.36;
                strokes.push(Stroke { x0: tx, y0: ty, x1: px - 4.0 - i as f32 * 2.8, y1: deck, w: 0.35, color: None });
                strokes.push(Stroke { x0: tx, y0: ty, x1: px + 8.0 + i as f32 * 4.6, y1: deck, w: 0.35, color: None });
            }
        }
        "longbien" => {
            let deck = b - 4.0;
            sil.rect(x, deck, lw, 1.4);
            let spans = 4;
            let sw = lw / spans as f32;
            for i in 0..spans {
                let sx = x + i as f32 * sw;
                for k in 0..10 {
                    let t0 = k as f32 / 10.0;
                    let t1 = (k + 1) as f32 / 10.0;
                    let y0 = deck - (t0 * std::f32::consts::PI).sin() * 7.5;
                    let y1 = deck - (t1 * std::f32::consts::PI).sin() * 7.5;
                    let x0 = sx + t0 * sw;
                    let x1 = sx + t1 * sw;
                    strokes.push(Stroke { x0, y0, x1, y1, w: 1.1, color: None });
                    strokes.push(Stroke { x0, y0, x1: x0, y1: deck, w: 0.45, color: None });
                }
                sil.rect(sx - 0.8, deck, 1.8, b - deck);
            }
        }
        "turtle-tower" => {
            if water == WaterKind::Lake {
                water_segs.push((x - 22.0, lw + 44.0));
            }
            let islet = Path::new();
            islet.ellipse(x + 3.0, b - 3.4, lw - 6.0, 3.6);
            accents.push(Accent { path: islet, day: argb(255, 70, 96, 60), night: argb(255, 20, 28, 30), glow: false });
            let path = Path::new();
            path.rect(c - 3.2, b - 7.0, 6.4, 4.2);
            path.rect(c - 2.4, b - 9.8, 4.8, 2.9);
            path.rect(c - 1.6, b - 12.2, 3.2, 2.5);
            accents.push(Accent { path, day: argb(255, 196, 180, 150), night: argb(255, 70, 66, 70), glow: true });
            sil.poly(&[(c - 2.2, b - 12.1), (c, b - 14.2), (c + 2.2, b - 12.1)]);
            sil.rect(c - 3.8, b - 7.3, 7.6, 0.6);
            sil.rect(c - 3.0, b - 10.1, 6.0, 0.5);
            windows.push(Win { x: c - 0.5, y: b - 6.0, w: 1.0, h: 1.6 });
            windows.push(Win { x: c - 0.4, y: b - 9.0, w: 0.8, h: 1.2 });
        }
        "eiffel" => {
            let path = Path::new();
            path.poly(&[
                (x, b),
                (c - 6.0, b - 7.5),
                (c - 2.4, b - 16.0),
                (c - 1.0, b - 25.0),
                (c - 0.3, b - 31.5),
                (c + 0.3, b - 31.5),
                (c + 1.0, b - 25.0),
                (c + 2.4, b - 16.0),
                (c + 6.0, b - 7.5),
                (x + lw, b),
                (c + 5.4, b),
                (c + 3.4, b - 4.8),
                (c, b - 6.0),
                (c - 3.4, b - 4.8),
                (c - 5.4, b),
            ]);
            accents.push(Accent { path, day: argb(255, 92, 76, 64), night: argb(255, 150, 112, 60), glow: true });
            sil.rect(c - 7.6, b - 8.4, 15.2, 1.2);
            sil.rect(c - 3.4, b - 16.6, 6.8, 1.0);
            sil.rect(c - 1.4, b - 25.6, 2.8, 0.9);
        }
        "arc-triomphe" => {
            let path = Path::new();
            path.rect(x + 2.0, b - 14.0, lw - 4.0, 14.0);
            let aw = 6.0;
            let ax = x + lw / 2.0 - aw / 2.0;
            path.start();
            path.line(ax, b, ax, b - 6.5);
            path.arc(ax, b - 9.5, aw, 6.0, 180.0, 180.0);
            path.line(ax + aw, b - 6.5, ax + aw, b);
            path.close();
            accents.push(Accent { path, day: argb(255, 196, 184, 160), night: argb(255, 84, 80, 84), glow: true });
            sil.rect(x + 1.4, b - 15.0, lw - 2.8, 1.6);
        }
        "fuji" => {
            let top = b - 24.0;
            far.start();
            far.line(x, b + 1.0, x, b);
            far.bezier(&[(x, b), (x + lw * 0.22, b - 5.0), (x + lw * 0.36, top + 4.0), (x + lw * 0.44, top)]);
            far.line(x + lw * 0.44, top, x + lw * 0.56, top);
            far.bezier(&[(x + lw * 0.56, top), (x + lw * 0.64, top + 4.0), (x + lw * 0.78, b - 5.0), (x + lw, b)]);
            far.line(x + lw, b, x + lw, b + 1.0);
            far.close();
            let snow = Path::new();
            snow.poly(&[
                (x + lw * 0.44, top),
                (x + lw * 0.56, top),
                (x + lw * 0.62, top + 6.5),
                (x + lw * 0.58, top + 5.2),
                (x + lw * 0.54, top + 7.2),
                (x + lw * 0.5, top + 5.4),
                (x + lw * 0.46, top + 7.4),
                (x + lw * 0.42, top + 5.4),
                (x + lw * 0.38, top + 6.5),
            ]);
            accents.push(Accent { path: snow, day: argb(255, 246, 248, 255), night: argb(255, 150, 160, 186), glow: true });
        }
        "tokyo-tower" => {
            let path = Path::new();
            path.poly(&[
                (x + 1.0, b),
                (c - 1.6, b - 14.0),
                (c - 0.7, b - 24.0),
                (c - 0.25, b - 30.5),
                (c + 0.25, b - 30.5),
                (c + 0.7, b - 24.0),
                (c + 1.6, b - 14.0),
                (x + lw - 1.0, b),
                (c + 4.2, b),
                (c, b - 6.0),
                (c - 4.2, b),
            ]);
            accents.push(Accent { path, day: argb(255, 232, 92, 44), night: argb(255, 255, 140, 60), glow: true });
            sil.rect(c - 3.2, b - 14.6, 6.4, 1.6);
            sil.rect(c - 1.6, b - 22.6, 3.2, 1.2);
        }
        "sydney-tower" => {
            sil.rect(c - 0.75, b - 28.0, 1.5, 28.0);
            let path = Path::new();
            path.poly(&[(c - 4.2, b - 24.5), (c + 4.2, b - 24.5), (c + 3.0, b - 28.8), (c - 3.0, b - 28.8)]);
            path.poly(&[(c - 3.0, b - 28.8), (c + 3.0, b - 28.8), (c + 0.5, b - 31.4), (c - 0.5, b - 31.4)]);
            accents.push(Accent { path, day: argb(255, 218, 170, 74), night: argb(255, 255, 214, 120), glow: true });
            sil.rect(c - 1.9, b - 3.0, 3.8, 3.0);
        }
        "empire-state" => {
            sil.poly(&[
                (c - 6.4, b),
                (c - 6.4, b - 16.0),
                (c - 4.6, b - 16.0),
                (c - 4.6, b - 22.0),
                (c - 3.2, b - 22.0),
                (c - 3.2, b - 26.5),
                (c + 3.2, b - 26.5),
                (c + 3.2, b - 22.0),
                (c + 4.6, b - 22.0),
                (c + 4.6, b - 16.0),
                (c + 6.4, b - 16.0),
                (c + 6.4, b),
            ]);
        }
        "torii" => {
            let path = Path::new();
            path.rect(x + 3.0, b - 11.5, 1.7, 11.5);
            path.rect(x + lw - 4.7, b - 11.5, 1.7, 11.5);
            path.rect(x + 0.8, b - 12.6, lw - 1.6, 1.2);
            accents.push(Accent { path, day: argb(255, 214, 52, 40), night: argb(255, 120, 32, 30), glow: false });
        }
        "sakura" => {
            let path = Path::new();
            for i in 0..3 {
                let tx = x + 5.0 + i as f32 * 11.0;
                let th = 9.0 + (i % 2) as f32 * 3.0;
                path.ellipse(tx - 5.0, b - th - 2.0, 7.0, 5.5);
                path.ellipse(tx - 1.5, b - th - 3.0, 7.0, 6.0);
                path.ellipse(tx - 3.5, b - th + 1.0, 8.0, 4.5);
                strokes.push(Stroke { x0: tx, y0: b, x1: tx + 0.6, y1: b - th * 0.6, w: 1.1, color: None });
            }
            accents.push(Accent { path, day: argb(255, 246, 172, 200), night: argb(255, 132, 84, 112), glow: false });
        }
        "opera-house" => {
            let path = Path::new();
            sail(&path, b, x + 2.0, 12.5, 15.5, 0.30);
            sail(&path, b, x + 6.8, 11.0, 12.5, 0.34);
            sail(&path, b, x + 11.2, 9.5, 9.5, 0.40);
            sail(&path, b, x + 21.5, 12.0, 12.0, 0.34);
            sail(&path, b, x + 26.4, 10.5, 9.4, 0.40);
            sail(&path, b, x + 30.4, 8.6, 6.6, 0.45);
            accents.push(Accent { path, day: argb(255, 244, 242, 238), night: argb(255, 188, 196, 224), glow: true });
            sil.rect(x, b - 2.8, lw, 3.4);
        }
        "harbour-bridge" => {
            let deck = b - 7.0;
            let apex_y = b - 27.0;
            let left = x + 6.0;
            let right = x + lw - 6.0;
            let arch = |t: f32| deck - (deck - apex_y) * (1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0));
            let n = 24;
            for i in 0..n {
                let t0 = i as f32 / n as f32;
                let t1 = (i + 1) as f32 / n as f32;
                let xa = left + t0 * (right - left);
                let xb = left + t1 * (right - left);
                strokes.push(Stroke { x0: xa, y0: arch(t0), x1: xb, y1: arch(t1), w: 1.0, color: None });
                let low_a = arch(t0) + 3.4 * (t0 * std::f32::consts::PI).sin();
                let low_b = arch(t1) + 3.4 * (t1 * std::f32::consts::PI).sin();
                strokes.push(Stroke { x0: xa, y0: low_a, x1: xb, y1: low_b, w: 0.8, color: None });
                if i % 2 == 0 {
                    strokes.push(Stroke { x0: xa, y0: low_a, x1: xa, y1: deck, w: 0.45, color: None });
                }
            }
            strokes.push(Stroke { x0: x, y0: deck, x1: x + lw, y1: deck, w: 1.5, color: None });
            sil.rect(x + 1.4, b - 15.5, 4.6, 15.5);
            sil.rect(x + lw - 6.0, b - 15.5, 4.6, 15.5);
        }
        "brooklyn-bridge" => {
            let deck = b - 7.0;
            strokes.push(Stroke { x0: x, y0: deck, x1: x + lw, y1: deck, w: 1.4, color: None });
            let t1 = x + lw * 0.27;
            let t2 = x + lw * 0.73;
            let top_y = b - 21.0;
            for tx in [t1, t2] {
                sil.rect(tx - 3.2, top_y, 2.2, 21.0);
                sil.rect(tx + 1.0, top_y, 2.2, 21.0);
            }
        }
        "dome" => {
            sil.rect(x + 2.0, b - 5.0, lw - 4.0, 5.0);
            sil.rect(c - 6.0, b - 11.0, 12.0, 6.0);
            sil.pie(c - 6.0, b - 17.0, 12.0, 12.0, 180.0, 180.0);
            sil.rect(c - 0.7, b - 19.5, 1.4, 3.0);
        }
        "one-pillar" => {
            sil.rect(c - 0.8, b - 6.2, 1.6, 6.2);
            sil.rect(c - 4.2, b - 7.2, 8.4, 1.2);
            let wood = Path::new();
            wood.rect(c - 3.2, b - 10.2, 6.4, 3.1);
            accents.push(Accent { path: wood, day: argb(255, 150, 70, 52), night: argb(255, 60, 34, 34), glow: false });
            sil.poly(&[(c - 6.5, b - 9.6), (c - 5.4, b - 10.4), (c - 3.8, b - 13.2), (c + 3.8, b - 13.2), (c + 5.4, b - 10.4), (c + 6.5, b - 9.6)]);
        }
        "thehuc" => {
            let path = Path::new();
            let mut pts = Vec::new();
            for k in 0..=16 {
                let t = k as f32 / 16.0;
                pts.push((x + t * lw, b - 1.0 - (t * std::f32::consts::PI).sin() * 6.5));
            }
            let mut ribbon = pts.clone();
            for p in pts.iter().rev() {
                ribbon.push((p.0, p.1 - 1.3));
            }
            path.poly(&ribbon);
            accents.push(Accent { path, day: argb(255, 206, 46, 40), night: argb(255, 150, 36, 36), glow: true });
        }
        "dragon-bridge" | "golden-bridge" | "hoian-lanterns" => {
            strokes.push(Stroke { x0: x, y0: b - 3.0, x1: x + lw, y1: b - 3.0, w: 1.3, color: Some(argb(255, 226, 178, 60)) });
            if id == "hoian-lanterns" {
                for i in 0..9 {
                    let t = i as f32 / 8.0;
                    lights.push(Light { kind: LANTERN, x: x + 1.0 + t * (lw - 2.0), y: b - 13.5, w: 0.0, h: 0.0, color: argb(255, 236, 64, 48), phase: i as f32 * 0.7 });
                }
            }
        }
        "statue-liberty" => {
            let path = Path::new();
            path.poly(&[(c - 3.0, b - 9.0), (c - 2.0, b - 17.0), (c, b - 21.5), (c + 2.0, b - 17.0), (c + 3.0, b - 9.0)]);
            path.ellipse(c - 1.5, b - 24.6, 3.0, 3.2);
            accents.push(Accent { path, day: argb(255, 108, 168, 148), night: argb(255, 78, 122, 122), glow: false });
        }
        _ => {
            sil.rect(x, b - 16.0, lw, 16.0);
        }
    }
    let _ = (windows, lights, water_segs);
}

fn elev_of(t: f32) -> f32 {
    (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0)
}

fn arc(t: f32, r: f32, lw: f32, ground: f32) -> (f32, f32, f32) {
    let t = t.clamp(-0.05, 1.05);
    let elev = elev_of(t);
    // Preview renders with sky-in-gaps and one span covering the bar, so the
    // orb walks that span with the moon/sun radius as an inset (Diorama.ArcX).
    let inset = r * 1.2;
    let len = lw - inset * 2.0;
    let x = if len > r * 2.0 { inset + t.clamp(0.0, 1.0) * len } else { lw * (0.03 + 0.94 * t.clamp(0.0, 1.0)) };
    let horizon = ground + r * 0.35;
    let top = r + 1.6;
    let y = horizon - elev * (horizon - top);
    (x, y, elev)
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb_of(c: u32) -> (u8, u8, u8) {
    (((c >> 16) & 255) as u8, ((c >> 8) & 255) as u8, (c & 255) as u8)
}

fn mix_u32(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let ca = ((a >> shift) & 255) as f32;
        let cb = ((b >> shift) & 255) as f32;
        (ca + (cb - ca) * t) as u32
    };
    (255 << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn mix_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    a.mix(b, t)
}

fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    mix_u32(a, b, t)
}

#[cfg(test)]
mod handoff_tests {
    use super::{celestial_handoff, WeatherMotion};
    use crate::config::AppConfig;
    use crate::scene::{self, ComposeInput, SceneMood};
    use crate::seasons;
    use crate::time::CivilTime;

    fn mood_at(hour: f32) -> SceneMood {
        let mut cfg = AppConfig::fresh();
        cfg.time_mode = "real".into();
        cfg.normalize();
        let preview = cfg.weather_preview.clone();
        scene::compose(ComposeInput {
            cfg: &cfg,
            local: CivilTime::new(2026, 6, 15, hour as u32, ((hour.fract()) * 60.0) as u32, 0),
            hour_override: Some(hour),
            live: None,
            season: seasons::parse(&cfg.season),
            weather_preview: &preview,
        })
    }

    #[test]
    fn the_moon_fades_in_where_it_stays_and_the_sun_sinks_in_place() {
        let day = mood_at(12.0);
        let night = mood_at(23.0);
        let mut motion = WeatherMotion::new();
        motion.sun_shown = Some(day.sun_t);
        motion.moon_shown = Some(day.moon_t);
        let mut frame = night.clone();
        let dest = night.moon_t;
        let (sun_a, moon_a) = celestial_handoff(&mut motion, &mut frame, 1_000.0, true).unwrap_pair();
        assert!(sun_a > 0.9 && moon_a >= 0.2, "both bodies are up at the start");
        assert!((frame.sun_t - day.sun_t).abs() < 0.01, "sun does not jump");
        assert!((frame.moon_t - dest).abs() < 0.001, "moon starts at its night arc");
        frame = night.clone();
        let (sun_a, moon_a) = celestial_handoff(&mut motion, &mut frame, 1_001.5, true).unwrap_pair();
        assert!(sun_a > 0.2 && moon_a > 0.2, "they overlap through the middle");
        assert!((frame.moon_t - dest).abs() < 0.001, "moon does not slide");
        assert!((frame.sun_t - day.sun_t).abs() < 0.001, "sun fades in place");
        frame = night.clone();
        let (sun_a, moon_a) = celestial_handoff(&mut motion, &mut frame, 1_003.0, true).unwrap_pair();
        assert!(sun_a < 0.05 && moon_a > 0.95);
        assert!((frame.moon_t - dest).abs() < 0.001);
    }

    trait Pair {
        fn unwrap_pair(self) -> (f32, f32);
    }
    impl Pair for (Option<f32>, Option<f32>) {
        fn unwrap_pair(self) -> (f32, f32) {
            (self.0.expect("sun alpha"), self.1.expect("moon alpha"))
        }
    }
}
