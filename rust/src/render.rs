//! Software diorama. One premultiplied BGRA buffer is reused every frame.
//! The sky, ground, water, and landmarks live in a second buffer that is rebuilt
//! only when the size, region, season, weather, or a coarse hour bucket changes.
//! Shapes are anti-aliased in the 48 px logical space and scaled to the bar,
//! the same way the C# host scales a GDI+ scene. `UpdateLayeredWindow` receives
//! this buffer already premultiplied.

#[path = "scene_paint.rs"]
mod scene_paint;
#[cfg(windows)]
#[path = "gdi_scene.rs"]
mod gdi_scene;

use crate::config::AppConfig;
use crate::layout::Rect;
use crate::regions;
use crate::scene::SceneMood;
use crate::lightning::LightningSchedule;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StaticKey {
    w: u32,
    h: u32,
    region: u8,
    season: u8,
    kind: u8,
    hour_q: i32,
    snow_q: i32,
    /// Coarse free-span fingerprint. Landmarks rebuild when the icon gaps move,
    /// not when a probe jitters by a pixel.
    span_q: u64,
}

pub struct Diorama {
    pixels: Vec<u8>,
    w: u32,
    h: u32,
    static_px: Vec<u8>,
    /// Straight working copy of `static_px` (premultiplied RGBA) for the frame.
    work: Vec<u8>,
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
    /// C# seeds the train so the first frame is at the platform, then it moves.
    train_phase0: Option<f64>,
    /// Smoothed platform left edge, and the time it was last updated.
    train_anchor: Option<(f32, f64)>,
    /// C# seeds the airplane a little into the climb, then it moves.
    plane_phase0: Option<f64>,
    /// TAP is behind the icons. Do not punch those columns out of the scene.
    pub present_behind_icons: bool,
    last_motion: Option<f64>,
    /// 1.0 at a steady 30 fps. A late frame advances movers by the gap.
    pub motion_steps: f32,
    /// Rain and cloud positions on the Windows painter. The first frame is one
    /// step from the seed, matching `--frames 1`. Later frames keep the state.
    #[cfg(windows)]
    weather_motion: gdi_scene::WeatherMotion,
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
            work: Vec::new(),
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
            train_phase0: None,
            train_anchor: None,
            plane_phase0: None,
            present_behind_icons: false,
            last_motion: None,
            motion_steps: 1.0,
            #[cfg(windows)]
            weather_motion: gdi_scene::WeatherMotion::new(),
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
        self.motion_steps = crate::pace::frame_steps(self.last_motion, time_secs);
        self.last_motion = Some(time_secs);
        #[cfg(windows)]
        {
            self.ensure(width, height);
            gdi_scene::render_gdi(self, cfg, mood, region_id, time_secs, width, height, cutouts, bar);
            self.frames += 1;
            return;
        }
        #[cfg(not(windows))]
        self.ensure(width, height);
        let key = static_key(width, height, region_id, mood, 0);
        if self.static_key != Some(key) || self.static_px.len() != self.pixels.len() {
            self.paint_static(cfg, mood, region_id);
            self.static_key = Some(key);
            self.static_rebuilds += 1;
        }
        let n = self.pixels.len();
        if self.work.len() != n {
            self.work = vec![0; n];
        }
        self.work.copy_from_slice(&self.static_px);
        self.paint_dynamic(cfg, mood, region_id, time_secs, cutouts, bar);
        scene_paint::to_bgra(&self.work, &mut self.pixels);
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

    fn paint_static(&mut self, cfg: &AppConfig, mood: &SceneMood, region_id: &str) {
        let n = self.pixels.len();
        if self.static_px.len() != n {
            self.static_px = vec![0; n];
        }
        scene_paint::draw_static(&mut self.static_px, self.w, self.h, cfg, mood, region_id);
    }

    fn paint_dynamic(&mut self, cfg: &AppConfig, mood: &SceneMood, region_id: &str, time_secs: f64, cutouts: &[Rect], bar: Rect) {
        scene_paint::draw_dynamic(self, cfg, mood, region_id, time_secs, cutouts, bar);
    }
}


fn static_key(w: u32, h: u32, region_id: &str, mood: &SceneMood, span_q: u64) -> StaticKey {
    StaticKey {
        w,
        h,
        region: region_code(region_id),
        season: mood.season as u8,
        kind: mood.kind as u8,
        hour_q: (mood.hour * 4.0) as i32,
        snow_q: (mood.snow_cover * 10.0) as i32,
        span_q,
    }
}

fn region_code(id: &str) -> u8 {
    regions::ALL.iter().position(|r| r.id == id).unwrap_or(8) as u8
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
