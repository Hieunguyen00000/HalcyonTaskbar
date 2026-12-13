//! Software diorama. One BGRA buffer is reused every frame. The sky, ground,
//! water, and landmark silhouettes live in a second buffer that is rebuilt only
//! when the size, region, season, weather, or a coarse hour bucket changes.
//! Hidden or paused sessions drop that cache. Nothing here allocates per pixel.

use crate::color::Rgba;
use crate::config::AppConfig;
use crate::layout::{self, Rect};
use crate::regions::{self, VehicleKind, WaterKind};
use crate::scene::{self, SceneMood};
use crate::lightning::LightningSchedule;
use crate::transit::{self, TrainPhase};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StaticKey {
    w: u32,
    h: u32,
    region: u8,
    season: u8,
    kind: u8,
    hour_q: i32,
    snow_q: i32,
}

pub struct Diorama {
    pixels: Vec<u8>,
    w: u32,
    h: u32,
    static_px: Vec<u8>,
    static_key: Option<StaticKey>,
    span_a: Vec<(i32, i32)>,
    span_b: Vec<(i32, i32)>,
    span_l: Vec<(f32, f32)>,
    rain: Vec<Drop>,
    snow: Vec<Drop>,
    clouds: [Cloud; 5],
    birds: [Mover; 3],
    flies: [Mover; 6],
    bikes: [Mover; 2],
    cars: [Mover; 3],
    boats: [Mover; 2],
    petals: [Mover; 8],
    pub frames: u64,
    pub buffer_allocs: u32,
    pub static_rebuilds: u32,
    /// Fuller silhouettes, windows, bridge cables, and train passengers.
    pub full_detail: bool,
    /// When set, the train cycle position (0..1) replaces the clock. Same role as `DioramaRenderer.DebugTrainCycle`.
    pub debug_train_cycle: Option<f64>,
    /// When set, the airplane cycle position (0..1) replaces the clock.
    pub debug_plane_cycle: Option<f64>,
    light_cursor: i64,
}

#[derive(Clone, Copy)]
struct Drop {
    x: f32,
    y: f32,
    v: f32,
    len: f32,
}

#[derive(Clone, Copy)]
struct Cloud {
    x: f32,
    y: f32,
    r: f32,
    s: f32,
}

#[derive(Clone, Copy)]
struct Mover {
    x: f32,
    y: f32,
    v: f32,
    kind: u8,
}

impl Diorama {
    pub fn new() -> Self {
        let mut rain = Vec::with_capacity(160);
        let mut snow = Vec::with_capacity(140);
        for i in 0..160 {
            rain.push(Drop {
                x: (i * 37 % 1000) as f32,
                y: (i * 19 % 48) as f32,
                v: 18.0 + (i % 7) as f32 * 2.0,
                len: 3.0 + (i % 4) as f32,
            });
        }
        for i in 0..140 {
            snow.push(Drop {
                x: (i * 53 % 1000) as f32,
                y: (i * 11 % 48) as f32,
                v: 3.0 + (i % 5) as f32,
                len: 1.0,
            });
        }
        let clouds = [0, 1, 2, 3, 4].map(|i| Cloud {
            x: i as f32 * 0.22,
            y: 0.12 + (i % 3) as f32 * 0.08,
            r: 10.0 + (i % 3) as f32 * 6.0,
            s: 0.008 + i as f32 * 0.0015,
        });
        let birds = [0, 1, 2].map(|i| Mover { x: i as f32 * 0.3, y: 0.25, v: 0.04 + i as f32 * 0.01, kind: i });
        let flies = [0, 1, 2, 3, 4, 5].map(|i| Mover { x: (i as f32 * 0.17) % 1.0, y: 0.4, v: 0.02, kind: i });
        let bikes = [0, 1].map(|i| Mover { x: i as f32 * 0.4, y: 0.0, v: 0.03, kind: 0 });
        let cars = [0, 1, 2].map(|i| Mover { x: i as f32 * 0.28, y: 0.0, v: 0.045, kind: i });
        let boats = [0, 1].map(|i| Mover { x: 0.2 + i as f32 * 0.35, y: 0.0, v: 0.012, kind: i });
        let petals = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| Mover { x: (i as f32 * 0.13) % 1.0, y: (i % 5) as f32 / 10.0, v: 0.02, kind: i });
        Self {
            pixels: Vec::new(),
            w: 0,
            h: 0,
            static_px: Vec::new(),
            static_key: None,
            span_a: Vec::new(),
            span_b: Vec::new(),
            span_l: Vec::new(),
            rain,
            snow,
            clouds,
            birds,
            flies,
            bikes,
            cars,
            boats,
            petals,
            frames: 0,
            buffer_allocs: 0,
            static_rebuilds: 0,
            full_detail: true,
            debug_train_cycle: None,
            debug_plane_cycle: None,
            light_cursor: 0,
        }
    }

    pub fn buffer_bytes(&self) -> usize {
        self.pixels.len()
    }
    pub fn buffer_capacity(&self) -> usize {
        self.pixels.capacity()
    }
    pub fn static_bytes(&self) -> usize {
        self.static_px.len()
    }

    /// Drop the cached sky. The frame buffer stays at the last size (one taskbar).
    pub fn release_static(&mut self) {
        self.static_px = Vec::new();
        self.static_key = None;
    }

    /// Drop every buffer. Used when a monitor goes away.
    pub fn release_all(&mut self) {
        self.release_static();
        self.pixels = Vec::new();
        self.w = 0;
        self.h = 0;
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn width(&self) -> u32 {
        self.w
    }

    /// Road vehicles after the last frame, in pixel extents `(left, right, lane)`.
    /// Bikes are lane 0; cars alternate lanes. The airplane does not move them.
    pub fn road_extents(&self) -> Vec<(f32, f32, i32)> {
        let w = self.w as f32;
        let mut out = Vec::new();
        for b in &self.bikes {
            let x = b.x * w;
            let len = 10.0;
            out.push((x, x + len, 0));
        }
        for (i, car) in self.cars.iter().enumerate() {
            let x = car.x * w;
            let len = 14.0;
            let lane = (i % 2) as i32;
            if i % 2 == 0 {
                out.push((x, x + len, lane));
            } else {
                out.push((x - len, x, lane));
            }
        }
        out
    }

    /// Plans strikes and flashes the ones that are due. A flashed strike is what thunder follows.
    /// Strikes older than 0.75 s, or any strike while effects are hidden, are not shown.
    pub fn step_lightning(&mut self, sched: &mut LightningSchedule, now: f64, storm: bool, show_effects: bool) {
        sched.advance(now, storm);
        if !storm {
            return;
        }
        let due = sched.strikes_since(self.light_cursor);
        for s in due {
            self.light_cursor = s.id;
            if !show_effects || now - s.time > 0.75 {
                continue;
            }
            let _ = sched.mark_shown(s);
        }
    }

    pub fn render(&mut self, cfg: &AppConfig, mood: &SceneMood, region_id: &str, time_secs: f64, width: u32, height: u32, cutouts: &[Rect], bar: Rect) {
        if width == 0 || height == 0 {
            return;
        }
        self.ensure(width, height);
        let key = static_key(width, height, region_id, mood);
        if self.static_key != Some(key) || self.static_px.len() != self.pixels.len() {
            self.paint_static(cfg, mood, region_id);
            self.static_key = Some(key);
            self.static_rebuilds += 1;
        }
        self.pixels.copy_from_slice(&self.static_px);
        self.paint_dynamic(cfg, mood, region_id, time_secs, cutouts, bar);
        self.frames += 1;
    }

    fn ensure(&mut self, w: u32, h: u32) {
        let n = (w as usize) * (h as usize) * 4;
        if self.w != w || self.h != h || self.pixels.len() != n {
            self.pixels = vec![0; n];
            self.static_px.clear();
            self.static_key = None;
            self.w = w;
            self.h = h;
            self.buffer_allocs += 1;
        }
    }

    fn paint_static(&mut self, _cfg: &AppConfig, mood: &SceneMood, region_id: &str) {
        let w = self.w;
        let h = self.h;
        let n = (w as usize) * (h as usize) * 4;
        if self.static_px.len() != n {
            self.static_px = vec![0; n];
        }
        let px = &mut self.static_px;
        for y in 0..h {
            let t = y as f32 / h.max(1) as f32;
            let col = if t < 0.55 {
                mood.sky_top.mix(mood.sky_mid, t / 0.55)
            } else {
                mood.sky_mid.mix(mood.sky_bot, (t - 0.55) / 0.45)
            };
            for x in 0..w {
                put(px, w, x, y, col.r, col.g, col.b, 255);
            }
        }
        let region = regions::get(region_id);
        let horizon = (h as f32 * 0.72) as i32;
        // Distant hills / skyline filler.
        for x in 0..w as i32 {
            let nse = ((x as f32 * 0.03).sin() * 4.0 + (x as f32 * 0.011).cos() * 6.0) as i32;
            let top = horizon - 8 - nse;
            for y in top.max(0)..h as i32 {
                let shade = if y < horizon { mood.silhouette.mix(mood.ground, 0.35) } else { mood.ground };
                put(px, w, x as u32, y as u32, shade.r, shade.g, shade.b, 255);
            }
        }
        // Ground highlight strip.
        for y in horizon..horizon + 3 {
            if y >= 0 && (y as u32) < h {
                for x in 0..w {
                    blend(px, w, h, x as i32, y, mood.ground_hi.r, mood.ground_hi.g, mood.ground_hi.b, 180);
                }
            }
        }
        if mood.snow_cover > 0.05 {
            let a = (mood.snow_cover * 200.0) as u8;
            for y in horizon - 2..horizon + 2 {
                for x in 0..w as i32 {
                    blend(px, w, h, x, y, 236, 242, 248, a);
                }
            }
        }
        // Water band.
        if region.water2 != WaterKind::None {
            let water_y = horizon - 6;
            let blue = match region.water2 {
                WaterKind::Sea => Rgba::rgb(40, 110, 150),
                WaterKind::Lake => Rgba::rgb(36, 90, 110),
                _ => Rgba::rgb(46, 88, 120),
            };
            for y in water_y..horizon {
                for x in 0..w as i32 {
                    blend(px, w, h, x, y, blue.r, blue.g, blue.b, 160);
                }
            }
        }
        // Landmarks, left to right, in the skyline band.
        let marks = region.landmarks;
        for (i, id) in marks.iter().enumerate() {
            let cx = ((i as f32 + 0.5) / marks.len().max(1) as f32 * w as f32) as i32;
            draw_landmark(px, w, h, *id, cx, horizon, mood);
        }
        if region.palms {
            for i in 0..4 {
                let x = (w as i32 * (i + 1)) / 5;
                draw_palm(px, w, h, x, horizon);
            }
        }
    }

    fn paint_dynamic(&mut self, cfg: &AppConfig, mood: &SceneMood, region_id: &str, time_secs: f64, cutouts: &[Rect], bar: Rect) {
        let w = self.w;
        let h = self.h;
        let full = self.full_detail;
        let px = &mut self.pixels;
        let scale = h as f32 / 48.0;
        let logical_w = w as f32 / scale.max(0.01);
        let horizon = (h as f32 * 0.72) as i32;
        let region = regions::get(region_id);

        // Sun or moon along the arc. Below the horizon it is not drawn.
        if mood.sun_t >= 0.0 && mood.sun_t <= 1.0 && !mood.is_storm {
            let (x, y) = scene::arc_screen(mood.sun_t, w as f32, horizon as f32);
            let col = if mood.warm_k > 0.25 { Rgba::rgb(255, 196, 120) } else { Rgba::rgb(255, 236, 170) };
            fill_circle(px, w, h, x as i32, y as i32, (5.0 * scale).max(3.0) as i32, col.r, col.g, col.b, 230);
        } else if mood.moon_t >= 0.0 && mood.moon_t <= 1.0 && mood.stars_k > 0.2 {
            let (x, y) = scene::arc_screen(mood.moon_t, w as f32, horizon as f32);
            fill_circle(px, w, h, x as i32, y as i32, (4.0 * scale).max(2.0) as i32, 230, 232, 220, (180.0 * mood.moon_phase.max(0.35)) as u8);
        }
        if mood.stars_k > 0.35 {
            for i in 0..28 {
                let x = ((i * 97) as u32) % w;
                let y = ((i * 41) as u32) % (horizon.max(1) as u32 / 2);
                let tw = ((time_secs * 2.0 + i as f64).sin() * 0.5 + 0.5) as f32;
                let a = (mood.stars_k * tw * 220.0) as u8;
                blend(px, w, h, x as i32, y as i32, 255, 255, 240, a);
            }
        }

        if cfg.show_weather_effects || mood.cloudiness > 0.2 {
            let count = (mood.cloudiness * 5.0).round() as usize;
            for c in self.clouds.iter_mut().take(count.max(1).min(5)) {
                c.x = (c.x + c.s * (0.4 + mood.cloudiness)).fract();
                let cx = (c.x * w as f32) as i32;
                let cy = (c.y * h as f32) as i32;
                let a = (70.0 + 140.0 * mood.cloudiness) as u8;
                let col = if mood.is_storm { Rgba::rgb(40, 46, 58) } else { Rgba::rgb(230, 236, 242) };
                fill_circle(px, w, h, cx, cy, (c.r * scale).max(4.0) as i32, col.r, col.g, col.b, a);
                fill_circle(px, w, h, cx + (8.0 * scale) as i32, cy + 1, (c.r * 0.7 * scale).max(3.0) as i32, col.r, col.g, col.b, a);
            }
        }

        if cfg.show_weather_effects && mood.rain_amt > 0.05 {
            let n = (self.rain.len() as f32 * mood.rain_amt) as usize;
            for d in self.rain.iter_mut().take(n) {
                d.y += d.v * 0.15;
                d.x += 0.6;
                if d.y > 48.0 {
                    d.y = 0.0;
                    d.x = (d.x + 17.0) % logical_w.max(1.0);
                }
                let x = (d.x * scale) as i32;
                let y = (d.y * scale) as i32;
                for k in 0..d.len as i32 {
                    blend(px, w, h, x, y + k, 180, 200, 220, 160);
                }
            }
        }
        if cfg.show_weather_effects && mood.snow_amt > 0.05 {
            let n = (self.snow.len() as f32 * mood.snow_amt) as usize;
            for d in self.snow.iter_mut().take(n) {
                d.y += d.v * 0.08;
                d.x += (time_secs as f32 * 0.4 + d.v).sin() * 0.15;
                if d.y > 48.0 {
                    d.y = 0.0;
                }
                let x = (d.x.rem_euclid(logical_w.max(1.0)) * scale) as i32;
                let y = (d.y * scale) as i32;
                blend(px, w, h, x, y, 245, 248, 252, 220);
            }
        }
        if mood.is_storm && cfg.show_weather_effects {
            let flash = ((time_secs * 3.7).sin()).max(0.0).powf(8.0);
            if flash > 0.02 {
                let a = (flash * 90.0) as u8;
                for y in 0..h.min(horizon as u32) {
                    for x in (0..w).step_by(2) {
                        blend(px, w, h, x as i32, y as i32, 220, 230, 255, a);
                    }
                }
            }
        }

        // Street lights: poles are cheap; the glow follows lights_k.
        if cfg.show_ambient_details {
            let step = (70.0 * scale).max(24.0) as i32;
            let mut x = step;
            while x < w as i32 - 8 {
                line(px, w, h, x, horizon - (14.0 * scale) as i32, x, horizon, 40, 42, 48, 220);
                if mood.lights_k > 0.08 {
                    let a = (mood.lights_k * 200.0) as u8;
                    fill_circle(px, w, h, x, horizon - (15.0 * scale) as i32, (3.0 * scale).max(2.0) as i32, 255, 214, 140, a);
                }
                x += step;
            }
        }
        if cfg.show_ambient_details && mood.day_k > 0.15 {
            for b in &mut self.birds {
                b.x = (b.x + b.v * 0.02).fract();
                let x = (b.x * w as f32) as i32;
                let y = (h as f32 * (0.22 + (b.kind as f32) * 0.05)) as i32;
                let a = (mood.day_k * 220.0) as u8;
                blend(px, w, h, x, y, 30, 32, 36, a);
                blend(px, w, h, x - 3, y - 2, 30, 32, 36, a);
                blend(px, w, h, x + 3, y - 2, 30, 32, 36, a);
            }
        }
        if cfg.show_ambient_details && mood.stars_k > 0.45 && mood.season == crate::seasons::SeasonId::Summer {
            for f in &mut self.flies {
                f.x = (f.x + 0.004).fract();
                f.y = 0.35 + (time_secs as f32 * 1.7 + f.kind as f32).sin() * 0.08;
                let x = (f.x * w as f32) as i32;
                let y = (f.y * h as f32) as i32;
                let a = (120.0 + 80.0 * (time_secs * 4.0 + f.kind as f64).sin() as f32) as u8;
                blend(px, w, h, x, y, 190, 255, 120, a);
            }
        }
        if region.petals && cfg.show_ambient_details {
            for p in &mut self.petals {
                p.y += 0.01;
                p.x = (p.x + 0.002).fract();
                if p.y > 0.8 {
                    p.y = 0.05;
                }
                blend(px, w, h, (p.x * w as f32) as i32, (p.y * h as f32) as i32, 255, 170, 190, 180);
            }
        }
        if region.lanterns && mood.lights_k > 0.2 && cfg.show_ambient_details {
            for i in 0..6 {
                let x = (w as i32 * (i + 1)) / 7;
                let y = horizon - (10.0 * scale) as i32;
                blend(px, w, h, x, y, 255, 140, 60, (mood.lights_k * 220.0) as u8);
            }
        }

        // Regional road traffic (the cyclist toggle) and boats.
        if cfg.show_cyclist {
            for (i, b) in self.bikes.iter_mut().enumerate() {
                b.x = (b.x + b.v * 0.015).fract();
                let x = (b.x * w as f32) as i32;
                draw_bike(px, w, h, x, horizon, scale, mood.lights_k > 0.4, mood.is_rainy);
                let _ = i;
            }
            for (i, car) in self.cars.iter_mut().enumerate() {
                let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
                car.x = (car.x + dir * car.v * 0.012).rem_euclid(1.0);
                let x = (car.x * w as f32) as i32;
                let kind = region.road.get(i % region.road.len().max(1)).map(|k| k.0).unwrap_or(VehicleKind::Car);
                draw_vehicle(px, w, h, x, horizon, scale, kind, mood.lights_k);
            }
            if region.water2 != WaterKind::None {
                for boat in &mut self.boats {
                    boat.x = (boat.x + boat.v).fract();
                    let x = (boat.x * w as f32) as i32;
                    let y = horizon - (4.0 * scale) as i32;
                    let kind = region.water.get(boat.kind as usize % region.water.len().max(1)).map(|k| k.0).unwrap_or(VehicleKind::FishingBoat);
                    draw_boat(px, w, h, x, y, scale, kind, mood.lights_k);
                }
            }
        }

        // Platform stays even while the train is away (v5.4.3).
        if cfg.show_train {
            layout::free_spans_reuse(&mut self.span_a, &mut self.span_b, cutouts, bar, w as i32, 0, 8);
            self.span_l.clear();
            if self.span_a.is_empty() {
                self.span_l.push((0.0, logical_w));
            } else {
                self.span_l.extend(self.span_a.iter().map(|(l, r)| (*l as f32 / scale, *r as f32 / scale)));
            }
            let (sl, sr) = transit::station_span(&self.span_l, logical_w);
            let stop_left = sl + 12.0;
            let plat_x = (sl * scale) as i32;
            let plat_w = ((sr - sl).max(40.0) * scale * 0.35) as i32;
            fill_rect(px, w, h, plat_x, horizon - (3.0 * scale) as i32, plat_w.max(16), (4.0 * scale).max(2.0) as i32, 90, 78, 64, 230);
            let period = (cfg.train_crossing_minutes as f64 * 60.0).max(1.0);
            let phase0 = transit::train_stop_start();
            let p = self.debug_train_cycle.unwrap_or_else(|| transit::cycle(phase0, time_secs, period));
            let train_w = 90.0;
            let st = transit::train_evaluate(p, logical_w, train_w, stop_left.min(logical_w - train_w));
            if st.visible {
                draw_train(px, w, h, (st.x * scale) as i32, horizon, scale, st.doors, mood.lights_k, st.speed, st.phase == TrainPhase::Alight || st.phase == TrainPhase::Board);
                if full {
                    draw_passengers(px, w, h, (st.x * scale) as i32, horizon, scale, st.alighting, st.boarding, (sl * scale) as i32, (sr * scale) as i32);
                }
            }
            if full {
                draw_station_lamps(px, w, h, plat_x, plat_x + plat_w, horizon, scale, mood.lights_k);
            }
        }

        if cfg.show_airplane {
            let period = (cfg.airplane_cycle_minutes as f64 * 60.0).max(1.0);
            let phase0 = if full { 0.24 } else { 0.0 };
            let p = self.debug_plane_cycle.unwrap_or_else(|| transit::cycle(phase0, time_secs, period));
            let st = transit::plane_evaluate(p, logical_w);
            if st.visible {
                let x = (st.x * scale) as i32;
                let y = horizon - (st.alt * scale) as i32;
                draw_plane(px, w, h, x, y, scale, st.pitch_deg);
            }
        }

        // Dragon Bridge breathes fire on a 45-second cadence.
        if region.landmarks.contains(&"dragon-bridge") {
            let phase = time_secs.rem_euclid(45.0);
            if phase < 1.6 {
                let cx = w as i32 / 2;
                for i in 0..8 {
                    blend(px, w, h, cx + i * 2, horizon - 16 - i, 255, 120, 40, 200);
                }
            }
        }
        if region.landmarks.contains(&"eiffel") && mood.stars_k > 0.3 {
            let cx = w as i32 / 4;
            let tw = ((time_secs * 6.0).sin() * 0.5 + 0.5) as f32;
            blend(px, w, h, cx, horizon - (28.0 * scale) as i32, 255, 230, 140, (tw * mood.stars_k * 255.0) as u8);
        }

        // Icon cut-outs: alpha goes to 0 over icons, feathered outside.
        if cfg.icon_safe_fade && !cutouts.is_empty() {
            let pad = if cfg.show_icon_padding { (2.0 * scale).round().max(2.0) as i32 } else { 0 };
            let feather = (6.0 * scale).round().max(1.0) as i32;
            let vis = layout::column_visibility(cutouts, bar, w as i32, pad, feather);
            for x in 0..w as usize {
                let v = vis.get(x).copied().unwrap_or(1.0);
                if v >= 0.999 {
                    continue;
                }
                for y in 0..h {
                    let i = (y as usize * w as usize + x) * 4;
                    let a = px[i + 3] as f32 * v;
                    px[i + 3] = a as u8;
                    if v == 0.0 {
                        px[i] = 0;
                        px[i + 1] = 0;
                        px[i + 2] = 0;
                    }
                }
            }
        }
    }
}

fn static_key(w: u32, h: u32, region_id: &str, mood: &SceneMood) -> StaticKey {
    StaticKey {
        w,
        h,
        region: region_code(region_id),
        season: mood.season as u8,
        kind: mood.kind as u8,
        hour_q: (mood.hour * 4.0) as i32,
        snow_q: (mood.snow_cover * 10.0) as i32,
    }
}

fn region_code(id: &str) -> u8 {
    regions::ALL.iter().position(|r| r.id == id).unwrap_or(8) as u8
}

fn put(px: &mut [u8], w: u32, x: u32, y: u32, r: u8, g: u8, b: u8, a: u8) {
    if x >= w {
        return;
    }
    let i = (y as usize * w as usize + x as usize) * 4;
    if i + 3 >= px.len() {
        return;
    }
    px[i] = b;
    px[i + 1] = g;
    px[i + 2] = r;
    px[i + 3] = a;
}

fn blend(px: &mut [u8], w: u32, h: u32, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
    if x < 0 || y < 0 || x as u32 >= w || y as u32 >= h || a == 0 {
        return;
    }
    let i = (y as usize * w as usize + x as usize) * 4;
    let sa = a as f32 / 255.0;
    let db = px[i] as f32;
    let dg = px[i + 1] as f32;
    let dr = px[i + 2] as f32;
    px[i] = (b as f32 * sa + db * (1.0 - sa)) as u8;
    px[i + 1] = (g as f32 * sa + dg * (1.0 - sa)) as u8;
    px[i + 2] = (r as f32 * sa + dr * (1.0 - sa)) as u8;
    px[i + 3] = 255;
}

fn fill_rect(px: &mut [u8], w: u32, h: u32, x: i32, y: i32, rw: i32, rh: i32, r: u8, g: u8, b: u8, a: u8) {
    for yy in y..y + rh {
        for xx in x..x + rw {
            blend(px, w, h, xx, yy, r, g, b, a);
        }
    }
}

fn fill_circle(px: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, rad: i32, r: u8, g: u8, b: u8, a: u8) {
    let rad = rad.max(1);
    for y in cy - rad..=cy + rad {
        for x in cx - rad..=cx + rad {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= rad * rad {
                blend(px, w, h, x, y, r, g, b, a);
            }
        }
    }
}

fn line(px: &mut [u8], w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32, r: u8, g: u8, b: u8, a: u8) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = x0 as f32 + (x1 - x0) as f32 * t;
        let y = y0 as f32 + (y1 - y0) as f32 * t;
        blend(px, w, h, x as i32, y as i32, r, g, b, a);
    }
}

fn draw_landmark(px: &mut [u8], w: u32, h: u32, id: &str, cx: i32, horizon: i32, mood: &SceneMood) {
    let sil = mood.silhouette;
    match id {
        "landmark81" => fill_rect(px, w, h, cx - 4, horizon - 34, 8, 34, sil.r, sil.g, sil.b, 255),
        "bitexco" => {
            line(px, w, h, cx - 10, horizon, cx, horizon - 30, sil.r, sil.g, sil.b, 255);
            line(px, w, h, cx + 10, horizon, cx, horizon - 30, sil.r, sil.g, sil.b, 255);
        }
        "eiffel" => {
            line(px, w, h, cx - 12, horizon, cx, horizon - 32, sil.r, sil.g, sil.b, 255);
            line(px, w, h, cx + 12, horizon, cx, horizon - 32, sil.r, sil.g, sil.b, 255);
            line(px, w, h, cx - 6, horizon - 14, cx + 6, horizon - 14, sil.r, sil.g, sil.b, 255);
        }
        "fuji" | "hills-bridge" => {
            line(px, w, h, cx - 28, horizon, cx, horizon - 26, sil.r, sil.g, sil.b, 255);
            line(px, w, h, cx + 28, horizon, cx, horizon - 26, sil.r, sil.g, sil.b, 255);
            if mood.snow_cover > 0.2 {
                line(px, w, h, cx - 8, horizon - 18, cx, horizon - 26, 240, 246, 252, 255);
                line(px, w, h, cx + 8, horizon - 18, cx, horizon - 26, 240, 246, 252, 255);
            }
        }
        "tokyo-tower" | "sydney-tower" | "empire-state" => fill_rect(px, w, h, cx - 3, horizon - 32, 6, 32, 180, 60, 50, 255),
        "opera-house" => {
            for i in 0..3 {
                fill_circle(px, w, h, cx - 8 + i * 8, horizon - 6, 8, sil.r, sil.g, sil.b, 255);
            }
        }
        "statue-liberty" => {
            fill_rect(px, w, h, cx - 2, horizon - 22, 4, 22, sil.r, sil.g, sil.b, 255);
            blend(px, w, h, cx + 4, horizon - 24, 255, 210, 80, (180.0 * mood.lights_k.max(0.2)) as u8);
        }
        "dragon-bridge" | "longbien" | "brooklyn-bridge" | "harbour-bridge" | "baSonBridge" => {
            line(px, w, h, cx - 30, horizon - 2, cx, horizon - 14, sil.r, sil.g, sil.b, 255);
            line(px, w, h, cx + 30, horizon - 2, cx, horizon - 14, sil.r, sil.g, sil.b, 255);
        }
        "christ-vt" => {
            line(px, w, h, cx, horizon, cx, horizon - 22, sil.r, sil.g, sil.b, 255);
            line(px, w, h, cx - 8, horizon - 16, cx + 8, horizon - 16, sil.r, sil.g, sil.b, 255);
        }
        "lighthouse-vt" => {
            fill_rect(px, w, h, cx - 3, horizon - 20, 6, 20, 230, 230, 220, 255);
            blend(px, w, h, cx, horizon - 22, 255, 240, 160, 200);
        }
        "turtle-tower" => fill_rect(px, w, h, cx - 6, horizon - 16, 12, 16, sil.r, sil.g, sil.b, 255),
        "torii" => {
            line(px, w, h, cx - 8, horizon, cx - 8, horizon - 16, 180, 40, 40, 255);
            line(px, w, h, cx + 8, horizon, cx + 8, horizon - 16, 180, 40, 40, 255);
            line(px, w, h, cx - 10, horizon - 16, cx + 10, horizon - 16, 180, 40, 40, 255);
        }
        "golden-bridge" => line(px, w, h, cx - 16, horizon - 8, cx + 16, horizon - 10, 200, 160, 60, 255),
        "arc-triomphe" => fill_rect(px, w, h, cx - 10, horizon - 14, 20, 14, sil.r, sil.g, sil.b, 255),
        _ => {
            let bh = 16 + (cx.unsigned_abs() % 10) as i32;
            fill_rect(px, w, h, cx - 6, horizon - bh, 12, bh, sil.r, sil.g, sil.b, 255);
            if mood.lights_k > 0.15 {
                for wy in (horizon - bh + 3..horizon - 2).step_by(4) {
                    for wx in (cx - 4..cx + 5).step_by(3) {
                        blend(px, w, h, wx, wy, 255, 208, 126, (200.0 * mood.lights_k) as u8);
                    }
                }
            }
        }
    }
    if id.contains("bridge") || id.contains("Bridge") {
        line(px, w, h, cx - 30, horizon - 10, cx, horizon - 18, sil.r, sil.g, sil.b, 180);
        line(px, w, h, cx + 30, horizon - 10, cx, horizon - 18, sil.r, sil.g, sil.b, 180);
        line(px, w, h, cx - 28, horizon - 2, cx + 28, horizon - 2, 80, 70, 60, 200);
    }
}

fn draw_palm(px: &mut [u8], w: u32, h: u32, x: i32, horizon: i32) {
    line(px, w, h, x, horizon, x + 2, horizon - 16, 40, 90, 40, 255);
    line(px, w, h, x + 2, horizon - 16, x - 6, horizon - 12, 40, 120, 50, 255);
    line(px, w, h, x + 2, horizon - 16, x + 10, horizon - 12, 40, 120, 50, 255);
}

fn draw_bike(px: &mut [u8], w: u32, h: u32, x: i32, horizon: i32, scale: f32, lamp: bool, rain: bool) {
    let y = horizon - 1;
    fill_circle(px, w, h, x, y, (2.0 * scale).max(1.0) as i32, 20, 20, 24, 255);
    fill_circle(px, w, h, x + (7.0 * scale) as i32, y, (2.0 * scale).max(1.0) as i32, 20, 20, 24, 255);
    line(px, w, h, x, y, x + (7.0 * scale) as i32, y - (4.0 * scale) as i32, 30, 32, 36, 255);
    if lamp {
        blend(px, w, h, x + (8.0 * scale) as i32, y - (4.0 * scale) as i32, 255, 220, 120, 200);
    }
    if rain {
        // A small umbrella.
        line(px, w, h, x + 3, y - 8, x + 8, y - 8, 40, 80, 160, 220);
    }
}

fn draw_vehicle(px: &mut [u8], w: u32, h: u32, x: i32, horizon: i32, scale: f32, kind: VehicleKind, lights: f32) {
    let (rw, rh, r, g, b) = match kind {
        VehicleKind::CityBus | VehicleKind::TourBus => (16.0, 7.0, 40, 90, 160),
        VehicleKind::YellowCab | VehicleKind::ClassicTaxi | VehicleKind::Taxi => (12.0, 5.0, 230, 190, 40),
        VehicleKind::Motorbike | VehicleKind::Mamachari | VehicleKind::Bicycle | VehicleKind::FlowerBike | VehicleKind::Cyclo => {
            draw_bike(px, w, h, x, horizon, scale, lights > 0.4, false);
            return;
        }
        VehicleKind::KeiTruck => (11.0, 6.0, 220, 220, 220),
        _ => (12.0, 5.0, 60, 70, 80),
    };
    fill_rect(px, w, h, x, horizon - (rh * scale) as i32, (rw * scale) as i32, (rh * scale) as i32, r, g, b, 230);
    if lights > 0.35 {
        blend(px, w, h, x + (rw * scale) as i32, horizon - (3.0 * scale) as i32, 255, 220, 140, (lights * 220.0) as u8);
    }
}

fn draw_boat(px: &mut [u8], w: u32, h: u32, x: i32, y: i32, scale: f32, kind: VehicleKind, lights: f32) {
    match kind {
        VehicleKind::Sailboat => {
            line(px, w, h, x, y, x + (10.0 * scale) as i32, y, 80, 60, 40, 255);
            line(px, w, h, x + (5.0 * scale) as i32, y, x + (5.0 * scale) as i32, y - (10.0 * scale) as i32, 240, 240, 240, 230);
        }
        VehicleKind::Ferry => fill_rect(px, w, h, x, y - (5.0 * scale) as i32, (16.0 * scale) as i32, (5.0 * scale) as i32, 200, 200, 210, 230),
        VehicleKind::LanternBoat => {
            fill_rect(px, w, h, x, y - 2, (8.0 * scale) as i32, 3, 120, 70, 40, 230);
            if lights > 0.2 {
                blend(px, w, h, x + 3, y - 4, 255, 160, 60, 200);
            }
        }
        _ => fill_rect(px, w, h, x, y - 2, (10.0 * scale) as i32, 3, 50, 60, 70, 230),
    }
}

fn draw_passengers(px: &mut [u8], w: u32, h: u32, train_x: i32, horizon: i32, scale: f32, alighting: f32, boarding: f32, plat_l: i32, plat_r: i32) {
    let shirts = [(214, 90, 80), (70, 130, 200), (232, 180, 60), (96, 170, 120), (170, 100, 190), (236, 236, 232)];
    let n = 6;
    for k in 0..n {
        let door = k / 2;
        let dir = if k % 2 == 0 { -1 } else { 1 };
        let door_x = train_x + ((door * 40 + 19) as f32 * scale) as i32;
        if door_x < plat_l + 4 || door_x > plat_r - 4 {
            continue;
        }
        let room = if dir < 0 { door_x - plat_l - 4 } else { plat_r - door_x - 4 };
        let dist = (room as f32).clamp(5.0, 24.0 + 7.0 * (k / 2) as f32);
        let (progress, color_i) = if alighting > 0.0 && alighting < 1.0 {
            (transit::passenger_walk(alighting, k as i32, n), k)
        } else if boarding > 0.0 && boarding < 1.0 {
            (transit::passenger_walk(boarding, k as i32, n), k + 3)
        } else {
            continue;
        };
        if progress <= 0.0 || progress >= 1.0 {
            continue;
        }
        let x = door_x + dir * (dist * if boarding > 0.0 && boarding < 1.0 { 1.0 - progress } else { progress }) as i32;
        let (r, g, b) = shirts[(color_i as usize) % shirts.len()];
        let feet = horizon - 1;
        let body = (4.0 * scale).max(3.0) as i32;
        fill_rect(px, w, h, x - 1, feet - body - 2, 3, body, r, g, b, 230);
        blend(px, w, h, x, feet - body - 4, 238, 200, 164, 230);
    }
}

fn draw_station_lamps(px: &mut [u8], w: u32, h: u32, left: i32, right: i32, horizon: i32, scale: f32, lights: f32) {
    for x in [left + (5.0 * scale) as i32, right - (5.0 * scale) as i32] {
        line(px, w, h, x, horizon, x, horizon - (12.0 * scale) as i32, 30, 32, 40, 230);
        if lights > 0.05 {
            fill_circle(px, w, h, x, horizon - (14.0 * scale) as i32, (3.0 * scale).max(2.0) as i32, 255, 226, 150, (180.0 * lights) as u8);
        }
    }
    fill_rect(px, w, h, left + (8.0 * scale) as i32, horizon - (10.0 * scale) as i32, (10.0 * scale) as i32, (4.0 * scale).max(2.0) as i32, 36, 104, 170, 230);
}

fn draw_train(px: &mut [u8], w: u32, h: u32, x: i32, horizon: i32, scale: f32, doors: f32, lights: f32, speed: f32, stopped: bool) {
    let car_w = (22.0 * scale) as i32;
    let car_h = (8.0 * scale).max(4.0) as i32;
    for i in 0..4 {
        let cx = x + i * (car_w + 2);
        let body = if i == 0 { Rgba::rgb(180, 40, 40) } else { Rgba::rgb(50, 70, 90) };
        fill_rect(px, w, h, cx, horizon - car_h - 2, car_w, car_h, body.r, body.g, body.b, 240);
        fill_circle(px, w, h, cx + 4, horizon - 1, 2, 20, 20, 24, 255);
        fill_circle(px, w, h, cx + car_w - 4, horizon - 1, 2, 20, 20, 24, 255);
        if lights > 0.2 && i == 0 {
            blend(px, w, h, cx + car_w, horizon - car_h / 2, 255, 230, 150, (lights * 255.0) as u8);
        }
        if doors > 0.2 && i > 0 {
            fill_rect(px, w, h, cx + car_w / 2, horizon - car_h, 2, car_h, 20, 20, 24, (doors * 255.0) as u8);
        }
    }
    if speed > 0.15 && !stopped {
        blend(px, w, h, x - 4, horizon - car_h, 180, 180, 180, (speed * 120.0) as u8);
    }
}

fn draw_plane(px: &mut [u8], w: u32, h: u32, x: i32, y: i32, scale: f32, pitch: f32) {
    let len = (16.0 * scale).max(8.0) as i32;
    let dy = (pitch * 0.15) as i32;
    line(px, w, h, x - len / 2, y + dy, x + len / 2, y - dy, 230, 232, 236, 240);
    line(px, w, h, x, y, x - 2, y + (5.0 * scale) as i32, 200, 206, 214, 230);
    line(px, w, h, x - 2, y, x + 4, y - (3.0 * scale) as i32, 210, 214, 220, 220);
}

pub fn write_bmp(path: &std::path::Path, bgra: &[u8], w: u32, h: u32) -> std::io::Result<()> {
    let row = (w * 4) as usize;
    let mut pixels = Vec::with_capacity(row * h as usize);
    // BMP is bottom-up BGRA.
    for y in (0..h).rev() {
        let start = y as usize * row;
        pixels.extend_from_slice(&bgra[start..start + row]);
    }
    let file_size = 54 + pixels.len() as u32;
    let mut header = vec![0u8; 54];
    header[0] = b'B';
    header[1] = b'M';
    header[2..6].copy_from_slice(&file_size.to_le_bytes());
    header[10..14].copy_from_slice(&54u32.to_le_bytes());
    header[14..18].copy_from_slice(&40u32.to_le_bytes());
    header[18..22].copy_from_slice(&w.to_le_bytes());
    header[22..26].copy_from_slice(&h.to_le_bytes());
    header[26..28].copy_from_slice(&1u16.to_le_bytes());
    header[28..30].copy_from_slice(&32u16.to_le_bytes());
    let mut file = header;
    file.extend_from_slice(&pixels);
    std::fs::write(path, file)
}
