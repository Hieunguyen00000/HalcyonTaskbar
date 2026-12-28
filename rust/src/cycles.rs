//! Random, season-aware weather ("Ngẫu nhiên").

use crate::config::{AppConfig, WEATHER_RANDOM};
use crate::seasons::SeasonId;
use crate::time::CivilTime;

pub fn pool(season: SeasonId) -> &'static [(&'static str, f32)] {
    match season {
        SeasonId::Winter => &[("sunny", 2.0), ("cloudy", 3.0), ("rain", 1.0), ("snow", 3.0)],
        SeasonId::Spring => &[("sunny", 3.0), ("cloudy", 2.0), ("rain", 2.0), ("storm", 0.5)],
        SeasonId::Autumn => &[("sunny", 2.0), ("cloudy", 3.0), ("rain", 2.5), ("storm", 0.6)],
        SeasonId::Summer => &[("sunny", 4.0), ("cloudy", 2.0), ("rain", 2.0), ("storm", 1.2)],
    }
}

pub fn in_pool(season: SeasonId, id: &str) -> bool {
    pool(season).iter().any(|(p, _)| *p == id)
}

/// Legacy v5.4 `weatherCycleMode` names.
pub fn normalize_mode(mode: &str) -> String {
    crate::config::normalize_weather_cycle_mode(mode)
}

pub fn pick_random(season: SeasonId, exclude: Option<&str>, rng: &mut Rng) -> String {
    let all = pool(season);
    let filtered: Vec<_> = all.iter().copied().filter(|(id, _)| Some(*id) != exclude).collect();
    let pool = if filtered.is_empty() { all.to_vec() } else { filtered };
    let total: f32 = pool.iter().map(|(_, w)| *w).sum();
    let mut r = rng.next_f64() as f32 * total;
    for (id, w) in &pool {
        r -= *w;
        if r <= 0.0 {
            return (*id).to_string();
        }
    }
    pool.last().map(|(id, _)| (*id).to_string()).unwrap_or_else(|| "sunny".into())
}

/// xorshift64, allocation-free. Not the .NET Random sequence; picks stay inside the season pool.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: i32) -> Self {
        let mut z = (seed as u32 as u64).wrapping_mul(0x9E3779B97F4A7C15).wrapping_add(0x6A09E667F3BCC909);
        if z == 0 {
            z = 0x123456789abcdef;
        }
        Self(z)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut z = self.0;
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        self.0 = z;
        z
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }
}

#[derive(Clone, Debug)]
pub struct WeatherScheduler {
    rng: Rng,
    active: bool,
    current: Option<String>,
    next_unix: f64,
    period: f32,
}

impl WeatherScheduler {
    pub fn new(seed: i32) -> Self {
        Self { rng: Rng::new(seed), active: false, current: None, next_unix: 0.0, period: 0.0 }
    }

    pub fn next_change(&self) -> f64 {
        self.next_unix
    }

    pub fn reset(&mut self) {
        self.current = None;
    }

    pub fn current(&mut self, now: CivilTime, cfg: &AppConfig, season: SeasonId) -> Option<String> {
        if cfg.weather_preview != WEATHER_RANDOM {
            self.active = false;
            self.current = None;
            self.period = 0.0;
            return None;
        }
        let now_u = now.unix_seconds();
        if self.current.is_none() || !self.active {
            self.active = true;
            self.current = Some(pick_random(season, None, &mut self.rng));
            self.arm(now_u, cfg);
            return self.current.clone();
        }
        if let Some(cur) = self.current.clone() {
            if !in_pool(season, &cur) {
                self.current = Some(pick_random(season, Some(cur.as_str()), &mut self.rng));
                self.arm(now_u, cfg);
                return self.current.clone();
            }
        }
        while now_u >= self.next_unix {
            let prev = self.current.clone();
            self.current = Some(pick_random(season, prev.as_deref(), &mut self.rng));
            self.period = cfg.weather_cycle_random_minutes;
            self.next_unix += span_secs(cfg);
            if self.next_unix <= now_u {
                self.next_unix = now_u + span_secs(cfg);
            }
        }
        if (self.period - cfg.weather_cycle_random_minutes).abs() > 1e-4 {
            self.arm(now_u, cfg);
        }
        self.current.clone()
    }

    fn arm(&mut self, now_u: f64, cfg: &AppConfig) {
        self.period = cfg.weather_cycle_random_minutes;
        self.next_unix = now_u + span_secs(cfg);
    }
}

fn span_secs(cfg: &AppConfig) -> f64 {
    cfg.weather_cycle_random_minutes as f64 * 60.0
}
