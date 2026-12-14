//! Scene clock and mood. Sky colours are the v5.1 keyframes, tinted by weather and season.

use crate::color::Rgba;
use crate::config::{normalize_weather_preview, AppConfig, WEATHER_RANDOM};
use crate::seasons::SeasonId;
use crate::time::CivilTime;
use crate::weather::{snow_amount, WeatherKind, WeatherSnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPhase {
    Night,
    Dawn,
    Day,
    Golden,
    Dusk,
}

#[derive(Clone, Debug)]
pub struct SceneMood {
    pub phase: DayPhase,
    pub kind: WeatherKind,
    pub is_day: bool,
    pub is_night: bool,
    pub is_rainy: bool,
    pub is_storm: bool,
    pub is_fog: bool,
    pub is_cloudy: bool,
    pub is_clear: bool,
    pub cloudiness: f32,
    pub rain_amt: f32,
    pub sky_top: Rgba,
    pub sky_mid: Rgba,
    pub sky_bot: Rgba,
    pub horizon_glow: Rgba,
    pub ground: Rgba,
    pub ground_hi: Rgba,
    pub silhouette: Rgba,
    pub accent: Rgba,
    pub condition: String,
    pub temperature_text: String,
    pub place: String,
    pub ok: bool,
    pub sun_x: f32,
    pub moon_phase: f32,
    pub hour: f32,
    pub day_k: f32,
    pub lights_k: f32,
    pub stars_k: f32,
    pub warm_k: f32,
    pub sun_t: f32,
    pub moon_t: f32,
    pub is_snow: bool,
    pub snow_amt: f32,
    pub season: SeasonId,
    pub snow_cover: f32,
}

pub const SUN_RISE: f32 = 5.5;
pub const SUN_SET: f32 = 18.5;
pub const FIXED_DAY_FROM: f32 = 10.5;
pub const FIXED_DAY_TO: f32 = 12.0;
pub const FIXED_NIGHT_FROM: f32 = 23.5;
pub const FIXED_NIGHT_TO: f32 = 23.98;
pub const FIXED_DRIFT_MINUTES: f64 = 30.0;

pub fn virtual_hour(cfg: &AppConfig, local: CivilTime, hour_override: Option<f32>) -> f32 {
    if let Some(ho) = hour_override {
        return ho.rem_euclid(24.0);
    }
    if cfg.time_mode == "day" || cfg.time_mode == "night" {
        let period = FIXED_DRIFT_MINUTES * 60.0;
        let secs = local.unix_seconds();
        let frac = secs.rem_euclid(period) / period;
        let pp = (0.5 - 0.5 * (2.0 * std::f64::consts::PI * frac).cos()) as f32;
        return if cfg.time_mode == "day" {
            FIXED_DAY_FROM + (FIXED_DAY_TO - FIXED_DAY_FROM) * pp
        } else {
            FIXED_NIGHT_FROM + (FIXED_NIGHT_TO - FIXED_NIGHT_FROM) * pp
        };
    }
    if cfg.time_mode == "cycle" {
        let period = cycle_period_seconds(cfg);
        let secs = local.unix_seconds() + cfg.day_cycle_offset_hours as f64 / 24.0 * period;
        let frac = secs.rem_euclid(period) / period;
        return (frac * 24.0) as f32;
    }
    local.hour_f()
}

/// Tray / panel label for a cycle length, in the current language (`30 phút`, `30 min`, `30 giây`, `30 s`).
pub fn cycle_label(minutes: f32) -> String {
    if minutes < 1.0 {
        let n = format!("{}", (minutes * 60.0).round() as i32);
        crate::i18n::format_key("Seconds", &[&n])
    } else {
        let mut s = format!("{minutes:.4}");
        while s.contains('.') && (s.ends_with('0') || s.ends_with('.')) {
            s.pop();
        }
        crate::i18n::format_key("Minutes", &[&s])
    }
}

pub fn cycle_period_seconds(cfg: &AppConfig) -> f64 {
    let m = if cfg.day_cycle_minutes.is_finite() && cfg.day_cycle_minutes > 0.0 {
        cfg.day_cycle_minutes
    } else {
        30.0
    };
    m.clamp(crate::config::MIN_DAY_CYCLE_MINUTES, crate::config::MAX_DAY_CYCLE_MINUTES) as f64 * 60.0
}

/// Change the cycle length without the sky jumping.
pub fn set_cycle_minutes(cfg: &mut AppConfig, minutes: f32, now: CivilTime) {
    let before = virtual_hour_cycle(cfg, now);
    cfg.day_cycle_minutes = minutes;
    cfg.normalize();
    let period = cycle_period_seconds(cfg);
    let secs = now.unix_seconds();
    let base = secs.rem_euclid(period) / period;
    let off = (before as f64 / 24.0 - base) * 24.0;
    cfg.day_cycle_offset_hours = crate::config::round_cycle_offset(off as f32);
}

fn virtual_hour_cycle(cfg: &AppConfig, local: CivilTime) -> f32 {
    let period = cycle_period_seconds(cfg);
    let secs = local.unix_seconds() + cfg.day_cycle_offset_hours as f64 / 24.0 * period;
    (secs.rem_euclid(period) / period * 24.0) as f32
}

pub fn phase_at_hour(h: f32) -> DayPhase {
    if h < 5.0 || h >= 19.5 {
        DayPhase::Night
    } else if h < 7.0 {
        DayPhase::Dawn
    } else if h < 16.5 {
        DayPhase::Day
    } else if h < 18.2 {
        DayPhase::Golden
    } else {
        DayPhase::Dusk
    }
}

fn on_sky_arc(t: f32) -> bool {
    t > 0.02 && t < 0.98
}

/// Where the cycle-mode moon is drawn, and how strongly sunset should show it.
/// Before moonrise the moon holds at the left horizon (the place it will rise
/// from) while the sun is still up, so the sky is never empty.
pub fn cycle_moon_slot(sun_t: f32, moon_t: f32) -> (f32, f32) {
    let set = smoothstep(0.78, 1.05, sun_t);
    let pos = if moon_t < 0.02 && set > 0.05 { 0.02 } else { moon_t };
    (pos, set)
}

/// How bright the sun disc is. It is full through the afternoon and gone just
/// past the right horizon (`sun_t` 1.02, about 18.8 h).
pub fn sun_disc_alpha(sun_t: f32) -> f32 {
    smoothstep(-0.02, 0.05, sun_t) * (1.0 - smoothstep(0.95, 1.02, sun_t))
}

pub const LOGICAL_H: f32 = 48.0;
pub const GROUND_Y: f32 = LOGICAL_H * 0.72;
/// Bodies whose center is at or below this logical y are behind the skyline.
pub const SKYLINE_Y: f32 = GROUND_Y - 10.0;

pub fn moon_radius() -> f32 {
    LOGICAL_H * 0.115
}

pub fn sun_radius(t: f32) -> f32 {
    let r0 = LOGICAL_H * 0.13;
    let elev = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0);
    r0 * (1.0 + 0.25 * (1.0 - elev))
}

/// Wide halo ellipse the painter fills around the sun. Its surround alpha is 0,
/// so the ellipse edge is not a visible tip. The solid disc is.
pub fn sun_halo_radius(t: f32) -> f32 {
    let radius = sun_radius(t);
    let elev = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0);
    radius * (3.4 + 0.8 * (1.0 - elev))
}

/// Top of the solid sun disc in logical pixels, and the x it is drawn at.
/// Y grows downward, so the top edge is the center minus the radius.
pub fn sun_disc_top(t: f32, logical_w: f32) -> (f32, f32) {
    let radius = sun_radius(t);
    let (x, y, _) = arc_point(t, radius, logical_w, GROUND_Y);
    (x, y - radius)
}

/// Opaque roof the setting disc sinks behind, in logical pixels.
///
/// Landmark blocks are filled as a 16px rectangle standing on `ground + 0.6`
/// (`sil.rect(x, b - 16, …)`). That roof is higher than [`SKYLINE_Y`], which is
/// only the centre line a body clears when it first shows. The last tip is this
/// roof at the disc's own x. The soft rim (1.3×) and the halo are dimmer than
/// this edge, so they are not added to the radius.
pub fn drawn_skyline_y(x: f32, logical_w: f32) -> f32 {
    let _ = (x, logical_w);
    GROUND_Y + 0.6 - 16.0
}

/// The solid disc still clears the roof at this arc position.
pub fn sun_still_showing(t: f32, logical_w: f32) -> bool {
    if !(0.0..1.05).contains(&t) || sun_disc_alpha(t) < 0.05 {
        return false;
    }
    let (x, top) = sun_disc_top(t, logical_w);
    top < drawn_skyline_y(x, logical_w)
}

/// Same point the Windows painter uses. `logical_w` is the bar width in the
/// 48 px space; multiply by `bar_scale` for screen pixels.
pub fn arc_point(t: f32, radius: f32, logical_w: f32, ground: f32) -> (f32, f32, f32) {
    let t = t.clamp(-0.05, 1.05);
    let elev = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0);
    let inset = radius * 1.2;
    let len = logical_w - inset * 2.0;
    let x = if len > radius * 2.0 {
        inset + t.clamp(0.0, 1.0) * len
    } else {
        logical_w * (0.03 + 0.94 * t.clamp(0.0, 1.0))
    };
    let horizon = ground + radius * 0.35;
    let top = radius + 1.6;
    let y = horizon - elev * (horizon - top);
    (x, y, elev)
}

pub fn bar_scale(height: f32) -> f32 {
    (height / LOGICAL_H).max(0.5)
}

pub fn logical_width(width: f32, height: f32) -> f32 {
    (width / bar_scale(height)).ceil()
}

/// Screen pixel of an orb. This is what a screen grab measures.
pub fn orb_screen(t: f32, radius: f32, width: f32, height: f32) -> (f32, f32) {
    let scale = bar_scale(height);
    let (x, y, _) = arc_point(t, radius, logical_width(width, height), GROUND_Y);
    (x * scale, y * scale)
}

pub fn above_skyline(screen_y: f32, height: f32) -> bool {
    screen_y < SKYLINE_Y * bar_scale(height)
}

fn first_t_above_skyline(radius: f32) -> f32 {
    let mut t = 0.02_f32;
    while t < 0.45 {
        let (_, y, _) = arc_point(t, radius, 1920.0, GROUND_Y);
        if y < SKYLINE_Y {
            return t;
        }
        t += 0.005;
    }
    0.2
}

fn moon_geom_alpha(t: f32) -> f32 {
    if t <= -0.02 || t >= 1.02 {
        return 0.0;
    }
    smoothstep(-0.02, 0.08, t) * (1.0 - smoothstep(0.94, 1.02, t))
}

/// Last moment the solid disc still clears the drawn roof. Disc y does not
/// depend on width; 1920 is the same arc the painter evaluates.
pub fn sun_last_tip_t() -> f32 {
    let mut best = 0.5_f32;
    let mut t = 0.5_f32;
    while t < 1.05 {
        if sun_still_showing(t, 1920.0) {
            best = t;
        }
        t += 0.001;
    }
    best
}

/// Real seconds the cycle moon is brought in before [`sun_last_tip_t`].
/// Long enough that the disc is already bright (smoothstep is still near 0
/// at the very start) about three seconds before the roof covers the sun.
const DUSK_FADE_SECS: f32 = 3.47;

/// Halo strength used by the painter. Full brightness is this at alpha 1.
pub fn moon_halo_alpha(body: f32, phase: f32) -> f32 {
    (45.0 + 45.0 * phase.clamp(0.0, 1.0)) * body.clamp(0.0, 1.0)
}

/// Which moon the live painter draws. Cycle mode may use the moving dusk
/// stand-in. Manual day and night keep the real arc, so the handoff moon and
/// the steady night moon are the same disc.
pub fn live_moon(time_mode: &str, sun_t: f32, moon_t: f32, cycle_secs: f32) -> (f32, f32, u8) {
    if time_mode == "cycle" {
        let (pos, alpha) = cycle_dusk_moon(sun_t, moon_t, cycle_secs);
        let sprite = if (pos - moon_t).abs() < 1.0e-3 { 0 } else { 1 };
        (pos, alpha, sprite)
    } else {
        (moon_t, moon_geom_alpha(moon_t), 0)
    }
}

/// Cycle-mode moon through sunset. The stand-in starts just above the skyline,
/// already moving, and is fully bright when the sun's last tip leaves. It eases
/// from a quarter of the night-arc speed up to that speed and meets the real
/// arc with no jump. A moon already on that arc is returned unchanged.
/// `cycle_secs` is the real length of one day, so the fade stays about three
/// seconds on a one-minute day and on the default thirty-minute day.
pub fn cycle_dusk_moon(sun_t: f32, moon_t: f32, cycle_secs: f32) -> (f32, f32) {
    let _ = sun_t;
    let clear = first_t_above_skyline(moon_radius());
    let tip = sun_last_tip_t();
    let span = 24.0 - (SUN_SET - SUN_RISE);
    let v_nat = 1.0 / span;
    let period = if cycle_secs.is_finite() { cycle_secs.max(30.0) } else { 60.0 };
    let fade_hours = DUSK_FADE_SECS / period * 24.0;
    let h_tip = SUN_RISE + tip * (SUN_SET - SUN_RISE);
    let h0 = h_tip - fade_hours;
    let moon_h0 = (h0 - SUN_SET) / span;
    let gap = (clear - moon_h0).max(0.02);
    let speed0 = 0.25_f32;
    let mean = speed0 + (1.0 - speed0) * 0.5;
    let merge_h = gap / (v_nat * (1.0 - mean));
    let hour = SUN_SET + moon_t * span;
    if hour < h0 {
        return (moon_t, moon_geom_alpha(moon_t));
    }
    let dt = hour - h0;
    let eased = if dt >= merge_h {
        moon_t
    } else {
        let u = (dt / merge_h).clamp(0.0, 1.0);
        let curve = u * u * u - 0.5 * u * u * u * u;
        let integral = speed0 * u + (1.0 - speed0) * curve;
        clear + v_nat * merge_h * integral
    };
    let pos = if moon_t >= eased { moon_t } else { eased };
    let rise = smoothstep(h0, h_tip, hour);
    let alpha = if hour >= h_tip { moon_geom_alpha(pos).max(rise) } else { rise };
    (pos, alpha)
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bump(h: f32, c: f32, w: f32) -> f32 {
    let d = (h - c) / w;
    (-d * d).exp()
}

fn c(r: u8, g: u8, b: u8) -> Rgba {
    Rgba::rgb(r, g, b)
}

struct Key {
    h: f32,
    p: [Rgba; 8],
}

fn key(h: f32, v: [u8; 24]) -> Key {
    let mut p = [Rgba::rgb(0, 0, 0); 8];
    for i in 0..8 {
        p[i] = Rgba::rgb(v[i * 3], v[i * 3 + 1], v[i * 3 + 2]);
    }
    Key { h, p }
}

fn keys() -> [Key; 13] {
    [
        key(0.0, [6, 8, 22, 14, 18, 40, 24, 30, 56, 80, 90, 130, 8, 10, 18, 22, 26, 40, 4, 6, 12, 230, 226, 200]),
        key(4.4, [8, 10, 28, 18, 22, 48, 30, 36, 66, 90, 100, 140, 10, 12, 20, 24, 28, 42, 5, 7, 14, 230, 226, 200]),
        key(5.3, [30, 30, 74, 72, 60, 112, 150, 100, 122, 255, 150, 120, 20, 18, 30, 44, 36, 48, 14, 12, 22, 255, 180, 120]),
        key(6.1, [140, 110, 155, 232, 170, 150, 255, 214, 180, 255, 190, 140, 62, 48, 52, 96, 70, 64, 44, 32, 40, 255, 186, 120]),
        key(7.3, [72, 138, 210, 142, 192, 232, 232, 226, 208, 255, 226, 170, 44, 56, 44, 70, 88, 58, 30, 36, 34, 255, 214, 130]),
        key(9.0, [62, 132, 210, 118, 186, 232, 196, 226, 245, 255, 236, 170, 46, 58, 44, 72, 92, 58, 28, 36, 32, 255, 220, 120]),
        key(12.5, [48, 124, 216, 108, 184, 242, 200, 232, 252, 255, 244, 200, 48, 62, 44, 76, 98, 60, 28, 38, 32, 255, 224, 130]),
        key(15.6, [62, 132, 210, 118, 186, 232, 196, 226, 245, 255, 236, 170, 46, 58, 44, 72, 92, 58, 28, 36, 32, 255, 220, 120]),
        key(17.0, [168, 72, 58, 232, 122, 58, 255, 188, 110, 255, 200, 110, 52, 32, 30, 92, 52, 36, 38, 22, 26, 255, 196, 110]),
        key(18.1, [70, 42, 92, 196, 92, 82, 255, 160, 100, 255, 150, 90, 36, 22, 28, 70, 40, 40, 24, 14, 22, 255, 170, 100]),
        key(19.0, [28, 24, 62, 74, 48, 96, 176, 86, 78, 255, 140, 90, 22, 18, 28, 48, 32, 42, 12, 10, 20, 255, 176, 110]),
        key(20.0, [8, 10, 26, 16, 20, 44, 28, 34, 62, 84, 94, 134, 9, 11, 19, 22, 26, 40, 4, 6, 12, 230, 226, 200]),
        key(24.0, [6, 8, 22, 14, 18, 40, 24, 30, 56, 80, 90, 130, 8, 10, 18, 22, 26, 40, 4, 6, 12, 230, 226, 200]),
    ]
}

pub fn palette_at(mut h: f32) -> [Rgba; 8] {
    h = h.rem_euclid(24.0);
    let keys = keys();
    for i in 0..keys.len() - 1 {
        let h0 = keys[i].h;
        let h1 = keys[i + 1].h;
        if h < h0 || h > h1 {
            continue;
        }
        let t = smoothstep(0.0, 1.0, (h - h0) / (h1 - h0).max(0.001));
        let mut r = keys[i].p;
        for k in 0..8 {
            r[k] = keys[i].p[k].mix(keys[i + 1].p[k], t);
        }
        return r;
    }
    keys[0].p
}

pub fn sun_arc_t(h: f32) -> f32 {
    (h - SUN_RISE) / (SUN_SET - SUN_RISE)
}

pub fn moon_arc_t(h: f32) -> f32 {
    let span = 24.0 - (SUN_SET - SUN_RISE);
    let mut d = h - SUN_SET;
    if d < -(SUN_SET - SUN_RISE) / 2.0 {
        d += 24.0;
    }
    d / span
}

pub fn moon_amount(local: CivilTime) -> f32 {
    let origin = CivilTime::new(2026, 11, 9, 0, 0, 0);
    let days = (days_date(local) - days_date(origin)) as f64;
    let phase = days.rem_euclid(29.53);
    (0.5 - 0.5 * (phase / 29.53 * std::f64::consts::PI * 2.0).cos()) as f32
}

fn days_date(t: CivilTime) -> i64 {
    crate::time::days_from_civil(t.year, t.month, t.day)
}

pub fn short_place(name: Option<&str>) -> String {
    let Some(name) = name else { return "Bà Rịa".into() };
    if name.trim().is_empty() {
        return "Bà Rịa".into();
    }
    let mut n = name.trim().to_string();
    let f = crate::regions::fold(&n);
    if f.contains("ho chi minh") || f.contains("saigon") {
        return "TP.HCM".into();
    }
    if f.contains("ba ria") {
        return "Bà Rịa".into();
    }
    if f.contains("vung tau") {
        return "Vũng Tàu".into();
    }
    if f.contains("ha noi") || f.contains("hanoi") {
        return "Hà Nội".into();
    }
    if f.contains("da nang") {
        return "Đà Nẵng".into();
    }
    if f.contains("hoi an") {
        return "Hội An".into();
    }
    if n.to_ascii_lowercase().starts_with("thanh pho ") {
        n = n["Thanh Pho ".len()..].trim().to_string();
    }
    let lower = n.to_lowercase();
    if lower.starts_with("thành phố ") {
        n = n["Thành phố ".len()..].trim().to_string();
    }
    if let Some(comma) = n.find(',') {
        if comma > 0 {
            n = n[..comma].trim().to_string();
        }
    }
    if n.chars().count() > 18 {
        let s: String = n.chars().take(18).collect();
        format!("{s}…")
    } else {
        n
    }
}

pub struct ComposeInput<'a> {
    pub cfg: &'a AppConfig,
    pub local: CivilTime,
    pub hour_override: Option<f32>,
    pub live: Option<&'a WeatherSnapshot>,
    /// Resolved season id (spring/summer/autumn/winter), not "cycle"/"real".
    pub season: SeasonId,
    /// Effective weather preview, including a random pick when one exists.
    pub weather_preview: &'a str,
}

pub fn compose(input: ComposeInput<'_>) -> SceneMood {
    let cfg = input.cfg;
    let mut preview = normalize_weather_preview(input.weather_preview);
    if input.weather_preview == WEATHER_RANDOM {
        preview = WEATHER_RANDOM.into();
    }
    // normalize_weather_preview maps unknown to live, and "random" stays random.
    let season = input.season;
    let mut hour = virtual_hour(cfg, input.local, input.hour_override);
    if matches!(preview.as_str(), "night")
        && cfg.time_mode == "real"
        && input.hour_override.is_none()
        && hour > 5.0
        && hour < 19.5
    {
        hour = 0.5;
    }
    let mut phase = phase_at_hour(hour);
    let cycle = cfg.time_mode == "cycle" || cfg.time_mode == "day" || cfg.time_mode == "night" || input.hour_override.is_some();
    let live = input.live.filter(|w| w.ok);
    let mut kind = live.map(|w| w.kind()).unwrap_or(WeatherKind::Cloudy);
    let mut is_day = matches!(phase, DayPhase::Day | DayPhase::Dawn | DayPhase::Golden);
    let mut cloud = live.map(|w| (w.cloud_cover / 100.0).clamp(0.0, 1.0)).unwrap_or(0.55);
    let mut rain = 0.0;
    if let Some(w) = live {
        rain = match kind {
            WeatherKind::Storm => 1.0,
            WeatherKind::Rain => 0.7,
            _ => (w.precipitation / 6.0).clamp(0.0, 1.0),
        };
    }
    let mut snow = live
        .filter(|_| kind == WeatherKind::Snow)
        .map(|w| snow_amount(w.weather_code))
        .unwrap_or(0.0);
    let mut cond = live.map(|w| w.condition()).unwrap_or_else(|| "…".into());
    let temp = live
        .map(|w| w.temperature_text(cfg.weather_units == "fahrenheit"))
        .unwrap_or_else(|| "—".into());
    let place = short_place(live.map(|w| w.location_name.as_str()));

    match preview.as_str() {
        "sunny" => {
            kind = WeatherKind::Clear;
            cloud = 0.12;
            rain = 0.0;
            cond = crate::i18n::text("Weather.sunny");
        }
        "cloudy" => {
            kind = WeatherKind::Cloudy;
            cloud = 0.85;
            rain = 0.0;
            cond = crate::i18n::text("Weather.cloudy");
        }
        "rain" => {
            kind = WeatherKind::Rain;
            cloud = 0.9;
            rain = 0.85;
            cond = crate::i18n::text("Weather.rain");
        }
        "storm" => {
            kind = WeatherKind::Storm;
            cloud = 1.0;
            rain = 1.0;
            cond = crate::i18n::text("Weather.storm");
        }
        "snow" => {
            kind = WeatherKind::Snow;
            cloud = 0.85;
            rain = 0.0;
            snow = 0.75;
            cond = crate::i18n::text("Weather.snow");
        }
        "night" => {
            kind = WeatherKind::Clear;
            cloud = 0.15;
            rain = 0.0;
            cond = crate::i18n::text("Weather.night");
        }
        _ => {
            if kind == WeatherKind::Night {
                kind = WeatherKind::Clear;
            }
            if !cycle {
                if let Some(w) = live {
                    if !w.is_day && phase == DayPhase::Day {
                        phase = DayPhase::Dusk;
                    }
                }
            }
        }
    }

    let pal = palette_at(hour);
    let mut top = pal[0];
    let mut mid = pal[1];
    let mut bot = pal[2];
    let mut glow = pal[3];
    let mut ground = pal[4];
    let mut ground_hi = pal[5];
    let mut sil = pal[6];
    let accent = pal[7];

    if kind == WeatherKind::Snow {
        let dk = smoothstep(5.2, 7.0, hour) * (1.0 - smoothstep(17.6, 19.4, hour));
        let wk = bump(hour, 6.1, 0.9).max(bump(hour, 17.7, 0.9));
        let s_top = c(16, 20, 48).mix(c(98, 118, 144), dk);
        let s_mid = c(28, 34, 72).mix(c(122, 140, 162), dk);
        let s_bot = c(48, 56, 98).mix(c(150, 166, 186), dk);
        top = top.mix(s_top, 0.8);
        mid = mid.mix(s_mid, 0.82);
        bot = bot.mix(s_bot, 0.85);
        mid = mid.mix(c(168, 140, 170), 0.35 * wk);
        bot = bot.mix(c(212, 166, 186), 0.5 * wk);
        glow = glow.mix(c(150, 170, 230).mix(c(236, 214, 226), dk.max(wk)), 0.55);
        ground_hi = c(70, 80, 116).mix(c(160, 172, 190), dk);
        ground = c(40, 46, 76).mix(c(116, 128, 148), dk);
        ground_hi = ground_hi.mix(c(196, 160, 180), 0.3 * wk);
        sil = sil.mix(c(34, 40, 62), 0.35);
    } else if matches!(kind, WeatherKind::Cloudy | WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Fog) {
        let k = match kind {
            WeatherKind::Storm => 0.72,
            WeatherKind::Fog => 0.45,
            _ => 0.50,
        };
        top = top.mix(c(70, 80, 96), k);
        mid = mid.mix(c(110, 118, 128), k);
        bot = bot.mix(c(150, 156, 164), k * 0.8);
        glow = glow.mix(c(180, 186, 196), 0.4);
        if kind == WeatherKind::Storm {
            top = top.mix(c(24, 28, 40), 0.45);
            mid = mid.mix(c(40, 48, 64), 0.4);
            bot = bot.mix(c(58, 64, 78), 0.35);
        }
        if kind == WeatherKind::Fog {
            mid = mid.mix(c(190, 196, 202), 0.5);
            bot = bot.mix(c(210, 214, 216), 0.55);
        }
    }

    {
        let dk_s = smoothstep(5.2, 7.0, hour) * (1.0 - smoothstep(17.6, 19.4, hour));
        let k = 0.3 + 0.7 * dk_s;
        match season {
            SeasonId::Spring => {
                top = top.mix(c(112, 168, 220), 0.10 * k);
                bot = bot.mix(c(250, 204, 220), 0.16 * k);
                glow = glow.mix(c(255, 196, 214), 0.3 * k);
                ground = ground.mix(c(84, 146, 84), 0.26 * k);
                ground_hi = ground_hi.mix(c(128, 198, 112), 0.24 * k);
            }
            SeasonId::Autumn => {
                mid = mid.mix(c(216, 152, 86), 0.18 * k);
                bot = bot.mix(c(238, 162, 88), 0.24 * k);
                glow = glow.mix(c(255, 168, 78), 0.38 * k);
                ground = ground.mix(c(148, 94, 46), 0.34 * k);
                ground_hi = ground_hi.mix(c(198, 134, 64), 0.32 * k);
                sil = sil.mix(c(58, 40, 30), 0.10);
            }
            SeasonId::Winter if kind != WeatherKind::Snow => {
                top = top.mix(c(94, 114, 152), 0.24 * k);
                mid = mid.mix(c(138, 156, 186), 0.24 * k);
                bot = bot.mix(c(178, 192, 212), 0.26 * k);
                glow = glow.mix(c(190, 206, 238), 0.3 * k);
                ground = ground.mix(c(126, 138, 160), 0.38 * k);
                ground_hi = ground_hi.mix(c(172, 184, 204), 0.34 * k);
            }
            _ => {}
        }
    }

    if matches!(phase, DayPhase::Night | DayPhase::Dusk) {
        is_day = false;
    }
    let cloudiness = match kind {
        WeatherKind::Clear | WeatherKind::Night => cloud.min(0.25),
        WeatherKind::Cloudy => cloud.max(0.65),
        WeatherKind::Fog => 0.8,
        WeatherKind::Rain | WeatherKind::Storm => cloud.max(0.8),
        WeatherKind::Snow => cloud.max(0.7),
    };
    let rain_amt = match kind {
        WeatherKind::Storm => 1.0,
        WeatherKind::Rain => rain.max(0.55),
        _ => 0.0,
    };
    let day_k = smoothstep(5.2, 7.0, hour) * (1.0 - smoothstep(17.6, 19.4, hour));
    let mut lights_k = (1.0 - smoothstep(5.6, 6.9, hour)).max(smoothstep(17.3, 18.8, hour));
    lights_k = match kind {
        WeatherKind::Storm => lights_k.max(0.6),
        WeatherKind::Rain | WeatherKind::Fog => lights_k.max(0.3),
        WeatherKind::Snow => lights_k.max(0.25),
        _ => lights_k,
    };
    let stars_k = (1.0 - smoothstep(4.6, 5.9, hour)).max(smoothstep(18.7, 19.9, hour));
    let warm_k = bump(hour, 6.1, 0.9).max(bump(hour, 17.7, 0.9));
    let sun_t = sun_arc_t(hour);
    let moon_t = moon_arc_t(hour);
    let body_x = if (0.0..=1.0).contains(&sun_t) { sun_t } else { moon_t.clamp(0.0, 1.0) };
    let snow_amt = if kind == WeatherKind::Snow { if snow <= 0.0 { 0.7 } else { snow }.clamp(0.0, 1.0) } else { 0.0 };
    let snow_cover = if kind == WeatherKind::Snow {
        snow_amt
    } else if season == SeasonId::Winter {
        0.34
    } else {
        0.0
    };
    let is_night = matches!(phase, DayPhase::Night) || (phase == DayPhase::Dusk && !is_day);
    SceneMood {
        phase,
        kind,
        is_day,
        is_night,
        is_rainy: matches!(kind, WeatherKind::Rain | WeatherKind::Storm),
        is_storm: kind == WeatherKind::Storm,
        is_fog: kind == WeatherKind::Fog,
        is_cloudy: matches!(kind, WeatherKind::Cloudy | WeatherKind::Fog | WeatherKind::Storm | WeatherKind::Rain),
        is_clear: matches!(kind, WeatherKind::Clear | WeatherKind::Night),
        cloudiness,
        rain_amt,
        sky_top: top,
        sky_mid: mid,
        sky_bot: bot,
        horizon_glow: glow,
        ground,
        ground_hi,
        silhouette: sil,
        accent,
        condition: cond,
        temperature_text: temp,
        place,
        ok: live.is_some() || preview != "live",
        sun_x: 0.03 + 0.94 * body_x,
        moon_phase: moon_amount(input.local),
        hour,
        day_k,
        lights_k,
        stars_k,
        warm_k,
        sun_t,
        moon_t,
        is_snow: kind == WeatherKind::Snow,
        snow_amt,
        season,
        snow_cover,
    }
}

/// How long a weather or season change takes to ease in.
pub const MOOD_FADE_SECS: f64 = 0.90;
/// Day to night (and night to day) eases the sky for three seconds, the same
/// span the sun and moon overlap.
pub const DAY_NIGHT_SECS: f64 = 3.0;

fn fade_secs(from: &SceneMood, to: &SceneMood) -> f64 {
    let crossed = (from.day_k - to.day_k).abs() >= 0.35 || from.is_night != to.is_night || from.is_day != to.is_day;
    if crossed { DAY_NIGHT_SECS } else { MOOD_FADE_SECS }
}

static REDUCED_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Windows sets this from `SPI_GETCLIENTAREAANIMATION`. Tests leave it off,
/// so the 0.9 s crossfade stays covered.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn set_reduced_motion(on: bool) {
    REDUCED_MOTION.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn reduced_motion() -> bool {
    REDUCED_MOTION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Blend a sun or moon parameter. Values on the arc take the short way, so a
/// change that crosses midnight does not fly the body back across the sky.
pub fn mix_arc(from: f32, to: f32, e: f32) -> f32 {
    let e = e.clamp(0.0, 1.0);
    let on = |v: f32| (-0.08..=1.08).contains(&v);
    if !on(from) || !on(to) {
        return crate::transit::lerp(from, to, e);
    }
    let mut d = to - from;
    if d > 0.5 {
        d -= 1.0;
    } else if d < -0.5 {
        d += 1.0;
    }
    from + d * e
}

/// Smoothstep blend between two settled moods. `e == 0` is `from`, `e >= 1` is `to`
/// with no leftover rounding, so a finished fade matches a scene that never faded.
pub fn blend_mood(from: &SceneMood, to: &SceneMood, e: f32) -> SceneMood {
    if e <= 0.0 {
        return from.clone();
    }
    if e >= 1.0 {
        return to.clone();
    }
    let mut mood = to.clone();
    let mix = |a: f32, b: f32| crate::transit::lerp(a, b, e);
    mood.cloudiness = mix(from.cloudiness, to.cloudiness);
    mood.rain_amt = mix(from.rain_amt, to.rain_amt);
    mood.snow_amt = mix(from.snow_amt, to.snow_amt);
    mood.snow_cover = mix(from.snow_cover, to.snow_cover);
    mood.sun_x = mix(from.sun_x, to.sun_x);
    mood.moon_phase = mix(from.moon_phase, to.moon_phase);
    mood.hour = mix(from.hour, to.hour);
    mood.day_k = mix(from.day_k, to.day_k);
    mood.lights_k = mix(from.lights_k, to.lights_k);
    mood.stars_k = mix(from.stars_k, to.stars_k);
    mood.warm_k = mix(from.warm_k, to.warm_k);
    // A jump (manual day to night) keeps the sun where it already is. Following
    // the hour walks it off the right edge in about two seconds. A cycle step
    // is small, so the sun keeps setting along its arc.
    let sun_jump = (to.sun_t - from.sun_t).abs() > 0.25 || (on_sky_arc(from.sun_t) && !on_sky_arc(to.sun_t));
    mood.sun_t = if sun_jump { from.sun_t } else { to.sun_t };
    mood.moon_t = to.moon_t;
    if sun_jump {
        mood.sun_x = from.sun_x;
    }
    mood.sky_top = from.sky_top.mix(to.sky_top, e);
    mood.sky_mid = from.sky_mid.mix(to.sky_mid, e);
    mood.sky_bot = from.sky_bot.mix(to.sky_bot, e);
    mood.horizon_glow = from.horizon_glow.mix(to.horizon_glow, e);
    mood.ground = from.ground.mix(to.ground, e);
    mood.ground_hi = from.ground_hi.mix(to.ground_hi, e);
    mood.silhouette = from.silhouette.mix(to.silhouette, e);
    mood.accent = from.accent.mix(to.accent, e);
    if e < 0.5 {
        mood.phase = from.phase;
        mood.kind = from.kind;
        mood.season = from.season;
        mood.is_day = from.is_day;
        mood.is_night = from.is_night;
        mood.is_rainy = from.is_rainy;
        mood.is_storm = from.is_storm;
        mood.is_fog = from.is_fog;
        mood.is_cloudy = from.is_cloudy;
        mood.is_clear = from.is_clear;
        mood.is_snow = from.is_snow;
        mood.condition = from.condition.clone();
        mood.temperature_text = from.temperature_text.clone();
        mood.place = from.place.clone();
        mood.ok = from.ok;
    }
    mood
}

fn mood_identity(mood: &SceneMood) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mix = |h: &mut u64, b: u8| {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100_0000_01b3);
    };
    mix(&mut h, mood.phase as u8);
    mix(&mut h, mood.kind as u8);
    mix(&mut h, mood.season as u8);
    h
}

/// Crossfade state for one overlay host. A settled scene is returned unchanged,
/// so a still frame never depends on the fade.
#[derive(Clone, Debug)]
pub struct MoodFade {
    key: u64,
    source: Option<SceneMood>,
    toward: Option<SceneMood>,
    started: f64,
    secs: f64,
}

impl MoodFade {
    pub const fn idle() -> Self {
        Self { key: 0, source: None, toward: None, started: 0.0, secs: MOOD_FADE_SECS }
    }

    fn ease(now: f64, started: f64, secs: f64) -> f32 {
        let t = ((now - started) / secs).clamp(0.0, 1.0) as f32;
        if t >= 1.0 {
            1.0
        } else {
            // Quintic smootherstep: flat at both ends, exact 0 and 1, so the
            // settled frame matches a scene that never faded.
            let v = crate::transit::clamp01(t);
            v * v * v * (v * (v * 6.0 - 15.0) + 10.0)
        }
    }

    fn busy(&self, now: f64) -> bool {
        self.source.is_some() && now - self.started < self.secs
    }

    /// `now` is seconds on the same clock as the frame. The first sample, and any
    /// sample whose phase, weather, and season match the one on screen, is exact.
    pub fn present(&mut self, now: f64, mood: SceneMood) -> SceneMood {
        if reduced_motion() {
            let key = mood_identity(&mood);
            self.key = key;
            self.source = Some(mood.clone());
            self.toward = Some(mood.clone());
            self.secs = MOOD_FADE_SECS;
            self.started = now - self.secs;
            return mood;
        }
        let key = mood_identity(&mood);
        if self.source.is_none() {
            self.key = key;
            self.source = Some(mood.clone());
            self.toward = Some(mood.clone());
            self.secs = MOOD_FADE_SECS;
            self.started = now - self.secs;
            return mood;
        }
        if key == self.key {
            if !self.busy(now) {
                self.source = Some(mood.clone());
                self.toward = Some(mood.clone());
                return mood;
            }
            self.toward = Some(mood.clone());
            let e = Self::ease(now, self.started, self.secs);
            if e >= 1.0 {
                self.source = Some(mood.clone());
                return mood;
            }
            return blend_mood(self.source.as_ref().unwrap(), &mood, e);
        }
        let shown = if self.busy(now) {
            blend_mood(self.source.as_ref().unwrap(), self.toward.as_ref().unwrap(), Self::ease(now, self.started, self.secs).min(0.999))
        } else {
            self.source.clone().unwrap()
        };
        self.source = Some(shown.clone());
        self.toward = Some(mood.clone());
        self.key = key;
        self.secs = fade_secs(&shown, &mood);
        self.started = now;
        crate::host_log::line("scene: crossfade");
        self.source.clone().unwrap()
    }
}

/// Host entry. One fade shared by every monitor, because they share one mood.
pub fn crossfade(mood: SceneMood, now: f64) -> SceneMood {
    use std::sync::Mutex;
    static FADE: Mutex<MoodFade> = Mutex::new(MoodFade::idle());
    FADE.lock().unwrap_or_else(|p| p.into_inner()).present(now, mood)
}

pub fn arc_screen(t: f32, width: f32, horizon: f32) -> (f32, f32) {
    let x = t.clamp(0.0, 1.0) * width;
    let rise = (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin();
    let y = horizon - rise * (horizon * 0.82);
    (x, y)
}

/// Bar geometry after `DioramaRenderer.Ensure`: size is at least 1×1 and the
/// horizon sits at 72% of the height. The celestial arc is the full width
/// (sky is not folded into icon gaps until a layout is applied).
#[derive(Clone, Copy, Debug)]
pub struct EnsuredBar {
    pub w: f32,
    pub h: f32,
    pub ground_top: f32,
}

impl EnsuredBar {
    pub fn ensure(width: i32, height: i32) -> Self {
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        Self { w, h, ground_top: h * 0.72 }
    }

    /// Point on the sun/moon arc. `t` is clamped to [-0.05, 1.05]. Elevation is
    /// 0 before rise and after set. Matches `DioramaRenderer.ArcPoint`.
    pub fn arc_point(self, mut t: f32, r: f32) -> (f32, f32, f32) {
        t = t.clamp(-0.05, 1.05);
        let elev = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0);
        let x = self.w * (0.03 + 0.94 * t);
        let horizon = self.ground_top + r * 0.35;
        let top = r + 1.6;
        let y = horizon - elev * (horizon - top);
        (x, y, elev)
    }
}

#[cfg(test)]
mod fade_tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::seasons::SeasonId;
    use crate::time::CivilTime;

    fn mood(preview: &str, hour: f32) -> SceneMood {
        let mut cfg = AppConfig::fresh();
        cfg.weather_preview = preview.into();
        cfg.time_mode = "day".into();
        cfg.normalize();
        compose(ComposeInput {
            cfg: &cfg,
            local: CivilTime::new(2026, 6, 21, 12, 0, 0),
            hour_override: Some(hour),
            live: None,
            season: SeasonId::Summer,
            weather_preview: preview,
        })
    }

    #[test]
    fn a_settled_scene_is_not_blended() {
        let sunny = mood("sunny", 11.0);
        let mut fade = MoodFade::idle();
        let first = fade.present(10.0, sunny.clone());
        assert_eq!(first.sky_top, sunny.sky_top);
        assert_eq!(first.kind, sunny.kind);
        let later = mood("sunny", 11.2);
        let shown = fade.present(40.0, later.clone());
        assert_eq!(shown.sky_top, later.sky_top);
        assert_eq!(shown.hour, later.hour);
        assert!(!shown.is_rainy);
    }

    #[test]
    fn weather_eases_and_then_matches_the_target() {
        let sunny = mood("sunny", 12.0);
        let rain = mood("rain", 12.0);
        assert_ne!(sunny.sky_top, rain.sky_top);
        let mut fade = MoodFade::idle();
        fade.present(0.0, sunny.clone());
        let start = fade.present(5.0, rain.clone());
        assert_eq!(start.sky_top, sunny.sky_top);
        assert!(!start.is_rainy);
        let mid = fade.present(5.0 + MOOD_FADE_SECS * 0.5, rain.clone());
        assert_ne!(mid.sky_top, sunny.sky_top);
        assert_ne!(mid.sky_top, rain.sky_top);
        let done = fade.present(5.0 + MOOD_FADE_SECS, rain.clone());
        assert_eq!(done.sky_top, rain.sky_top);
        assert_eq!(done.sky_bot, rain.sky_bot);
        assert_eq!(done.rain_amt, rain.rain_amt);
        assert_eq!(done.kind, rain.kind);
        assert!(done.is_rainy);
    }

    #[test]
    fn day_to_night_eases_the_sky_for_three_seconds() {
        let day = mood("sunny", 12.0);
        let night = mood("sunny", 23.0);
        assert_ne!(day.sky_top, night.sky_top);
        assert!(day.day_k > night.day_k);
        let mut fade = MoodFade::idle();
        fade.present(0.0, day.clone());
        let begin = fade.present(10.0, night.clone());
        assert_eq!(begin.sky_top, day.sky_top);
        let early = fade.present(10.0 + MOOD_FADE_SECS, night.clone());
        assert_ne!(early.sky_top, night.sky_top, "the sky must still be changing at 0.9 s");
        let done = fade.present(10.0 + DAY_NIGHT_SECS, night.clone());
        assert_eq!(done.sky_top, night.sky_top);
        assert_eq!(done.sky_bot, night.sky_bot);
    }

    #[test]
    fn a_manual_night_keeps_the_sun_still_and_puts_the_moon_at_its_destination() {
        let day = mood("sunny", 12.0);
        let night = mood("sunny", 23.0);
        assert!((day.sun_t - night.sun_t).abs() > 0.25);
        let mid = blend_mood(&day, &night, 0.5);
        assert!((mid.sun_t - day.sun_t).abs() < 0.001, "sun slides when it should stay, {}", mid.sun_t);
        assert!((mid.moon_t - night.moon_t).abs() < 0.001, "moon must appear where it will stay");
        assert!((mid.sun_x - day.sun_x).abs() < 0.001);
    }

    #[test]
    fn the_cycle_moon_is_already_up_while_the_sun_is_setting() {
        let (pos, set) = cycle_moon_slot(0.5, -0.2);
        assert_eq!(pos, -0.2);
        assert_eq!(set, 0.0);
        let (pos, set) = cycle_moon_slot(0.92, -0.08);
        assert!((pos - 0.02).abs() < 0.001, "held at the horizon it will rise from, {pos}");
        assert!(set > 0.4, "visible before the sun is gone, {set}");
        let (pos, _) = cycle_moon_slot(1.1, 0.2);
        assert!((pos - 0.2).abs() < 0.001, "once risen it follows the arc, {pos}");
    }

    #[test]
    fn the_cycle_moon_overlaps_the_drawn_sun_until_its_last_tip() {
        // Height 48 makes one logical pixel one screen pixel, the same mapping
        // as the painter. The last tip is scanned from the solid disc and the
        // roof, not taken from the fade's own clock.
        let height = 48.0_f32;
        let cycles = [60.0_f32, 30.0 * 60.0];
        for width in [1920.0_f32, 2560.0, 3440.0] {
            for &cycle_secs in &cycles {
                let step = 0.05_f32;
                let steps = (cycle_secs / step).round() as i32;
                let mut both = 0.0_f32;
                let mut prev_x = None;
                let mut flat_s = 0.0_f32;
                let mut moon_at_last_tip = None;
                let lw = logical_width(width, height);
                let scale = bar_scale(height);
                for i in 0..=steps {
                    let elapsed = i as f32 * step;
                    let hour = elapsed / cycle_secs * 24.0;
                    let sun_t = sun_arc_t(hour);
                    let moon_t = moon_arc_t(hour);
                    let (pos, moon_a) = cycle_dusk_moon(sun_t, moon_t, cycle_secs);
                    let (sx, top) = sun_disc_top(sun_t, lw);
                    let screen_x = sx * scale;
                    let roof = drawn_skyline_y(sx, lw) * scale;
                    let sun_on = sun_disc_alpha(sun_t) >= 0.05 && (0.0..width).contains(&screen_x) && top * scale < roof;
                    let (mx, my) = orb_screen(pos, moon_radius(), width, height);
                    let moon_on = moon_a >= 0.05 && (0.0..width).contains(&mx) && above_skyline(my, height);
                    if (8.0..22.0).contains(&hour) {
                        assert!(
                            sun_on || moon_on,
                            "empty sky at hour {hour:.2} width {width} cycle {cycle_secs:.0}s: sun x={screen_x:.0} top={top:.1} moon a={moon_a:.2} x={mx:.0}"
                        );
                    }
                    if sun_on && moon_on {
                        both += step;
                    }
                    if sun_on {
                        moon_at_last_tip = Some(moon_a);
                    }
                    if moon_on {
                        if let Some(prev) = prev_x {
                            assert!(mx + 1.0e-3 >= prev, "moon went backwards at {hour:.2}: {prev:.2} -> {mx:.2}");
                            // A one-minute day moves many pixels a second. A thirty-minute
                            // day is slower, but it must not sit still for half a second.
                            let min_step = if cycle_secs <= 90.0 { 0.2 } else { 0.01 };
                            if mx - prev < min_step {
                                flat_s += step;
                                assert!(flat_s <= 0.5, "moon parked for {flat_s:.2}s at hour {hour:.2} cycle {cycle_secs:.0}s");
                            } else {
                                flat_s = 0.0;
                            }
                        }
                        prev_x = Some(mx);
                    } else {
                        prev_x = None;
                        flat_s = 0.0;
                    }
                }
                assert!(
                    (2.5..=3.5).contains(&both),
                    "width {width} cycle {cycle_secs:.0}s: dusk overlap should be 2.5–3.5 s, got {both:.2} s"
                );
                let bright = moon_at_last_tip.expect("sun never set");
                assert!(
                    bright >= 0.9,
                    "width {width} cycle {cycle_secs:.0}s: moon alpha {bright:.2} at the sun's last tip"
                );
                let phase = 0.5_f32;
                assert!(
                    moon_halo_alpha(bright, phase) >= 0.9 * moon_halo_alpha(1.0, phase),
                    "width {width} cycle {cycle_secs:.0}s: halo is not full at the sun's last tip"
                );
            }
        }
    }

    #[test]
    fn a_manual_night_moon_stays_put_when_the_handoff_ends() {
        let night_t = moon_arc_t(23.5);
        let phase = 0.42_f32;
        let width = 1920.0_f32;
        let height = 48.0_f32;
        let mut prev: Option<(f32, f32, u8)> = None;
        // 30 fps for the 3 s handoff and 2 s of the steady night that follows.
        for frame in 0..=150 {
            let (pos, alpha, sprite) = live_moon("night", sun_arc_t(23.5), night_t, 60.0);
            assert!(
                (pos - night_t).abs() < 1.0e-4,
                "frame {frame} replaced the night moon with {pos}"
            );
            assert!(alpha >= 0.9, "frame {frame} dimmed the night moon to {alpha}");
            let (x, y) = orb_screen(pos, moon_radius(), width, height);
            if let Some((px, py, ps)) = prev {
                assert!((x - px).abs() <= 2.0, "dx {} at frame {frame}", x - px);
                assert!((y - py).abs() <= 2.0, "dy {} at frame {frame}", y - py);
                assert_eq!(sprite, ps, "sprite switched at frame {frame}");
            }
            assert!((phase - 0.42).abs() < 1.0e-6);
            prev = Some((x, y, sprite));
        }
    }

    #[test]
    fn the_moon_takes_the_short_way_across_midnight() {
        let mid = mix_arc(0.92, 0.08, 0.5);
        assert!(mid > 0.95 || mid < 0.05, "short arc {mid}");
        assert!((mix_arc(0.2, 0.6, 0.5) - 0.4).abs() < 0.001);
        let off = mix_arc(-0.4, 0.2, 0.5);
        assert!((off - (-0.1)).abs() < 0.001);
    }
}
