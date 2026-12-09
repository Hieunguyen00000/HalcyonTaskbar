//! Seasons: fixed, rotating ("Tự đổi mùa"), and real (by date and latitude).

use crate::regions;
use crate::time::CivilTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeasonId {
    Spring = 0,
    Summer = 1,
    Autumn = 2,
    Winter = 3,
}

pub const ALL: [SeasonId; 4] = [SeasonId::Spring, SeasonId::Summer, SeasonId::Autumn, SeasonId::Winter];
pub const CYCLE: &str = "cycle";
pub const REAL: &str = "real";
pub const FALLBACK_LATITUDE: f64 = 10.7769;
pub const TEMPERATE_FROM_LATITUDE: f64 = 18.0;

impl SeasonId {
    pub fn id(self) -> &'static str {
        match self {
            SeasonId::Spring => "spring",
            SeasonId::Autumn => "autumn",
            SeasonId::Winter => "winter",
            SeasonId::Summer => "summer",
        }
    }

    pub fn next(self) -> Self {
        ALL[((self as usize) + 1) % 4]
    }
}

pub fn normalize(text: &str) -> String {
    parse(text).id().into()
}

pub fn parse(text: &str) -> SeasonId {
    match regions::fold(text.trim()).as_str() {
        "spring" | "xuan" | "mua xuan" => SeasonId::Spring,
        "autumn" | "fall" | "thu" | "mua thu" => SeasonId::Autumn,
        "winter" | "dong" | "mua dong" => SeasonId::Winter,
        _ => SeasonId::Summer,
    }
}

pub fn normalize_mode(text: &str) -> String {
    match regions::fold(text.trim()).as_str() {
        "cycle" | "auto" | "tu doi mua" | "tu doi" => CYCLE.into(),
        "real" | "live" | "thuc te" => REAL.into(),
        _ => parse(text).id().into(),
    }
}

pub fn is_fixed(mode: &str) -> bool {
    let m = normalize_mode(mode);
    m != CYCLE && m != REAL
}

pub fn at(start: SeasonId, mut elapsed_minutes: f64, period_minutes: f32) -> SeasonId {
    if !(period_minutes > 0.0) || !period_minutes.is_finite() {
        return start;
    }
    if !elapsed_minutes.is_finite() || elapsed_minutes < 0.0 {
        elapsed_minutes = 0.0;
    }
    let steps = (elapsed_minutes / period_minutes as f64).floor() as i64;
    let idx = ((start as i64) + steps).rem_euclid(4) as usize;
    ALL[idx]
}

pub fn real_at(date: CivilTime, mut latitude: f64) -> SeasonId {
    if !latitude.is_finite() {
        latitude = FALLBACK_LATITUDE;
    }
    let mut m = date.month as i32;
    if latitude < 0.0 {
        m = (m + 5) % 12 + 1;
    }
    if latitude.abs() >= TEMPERATE_FROM_LATITUDE {
        return match m {
            3 | 4 | 5 => SeasonId::Spring,
            6 | 7 | 8 => SeasonId::Summer,
            9 | 10 | 11 => SeasonId::Autumn,
            _ => SeasonId::Winter,
        };
    }
    match m {
        1 | 2 => SeasonId::Spring,
        3..=7 => SeasonId::Summer,
        _ => SeasonId::Autumn,
    }
}

pub fn scene_latitude(region: &crate::regions::RegionProfile, weather_ok: bool, weather_lat: f64) -> f64 {
    if region.id != regions::DEFAULT.id && region.lat != 0.0 {
        return region.lat;
    }
    if weather_ok && weather_lat != 0.0 && weather_lat.is_finite() {
        return weather_lat;
    }
    FALLBACK_LATITUDE
}

/// Runtime season. A period change restarts the cycle at the real season.
#[derive(Clone, Debug)]
pub struct SeasonCycler {
    start: SeasonId,
    anchor_unix: f64,
    active: bool,
    period: f32,
}

impl Default for SeasonCycler {
    fn default() -> Self {
        Self { start: SeasonId::Summer, anchor_unix: 0.0, active: false, period: 0.0 }
    }
}

impl SeasonCycler {
    pub fn new() -> Self {
        Self::default()
    }

    /// `now` is local civil time (the host converts UTC before calling).
    pub fn current(&mut self, now: CivilTime, mode: &str, period_minutes: f32, latitude: f64) -> SeasonId {
        let mode = normalize_mode(mode);
        if mode == REAL {
            self.active = false;
            return real_at(now, latitude);
        }
        if mode != CYCLE {
            self.active = false;
            return parse(&mode);
        }
        if !self.active || (self.period - period_minutes).abs() > 1e-4 {
            self.active = true;
            self.start = real_at(now, latitude);
            self.period = period_minutes;
            self.anchor_unix = now.unix_seconds();
        }
        let elapsed = (now.unix_seconds() - self.anchor_unix) / 60.0;
        at(self.start, elapsed, self.period)
    }
}
