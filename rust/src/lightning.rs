//! One lightning schedule shared by the diorama and the thunder bed.
//! The strike list is capped at 64 so a long storm cannot grow without bound.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightningStrike {
    pub id: i64,
    pub time: f64,
    pub x01: f32,
    pub distance: f32,
}

impl LightningStrike {
    pub fn thunder_delay(self) -> f32 {
        thunder_delay_for(self.distance)
    }
}

fn c(d: f32) -> f32 {
    d.clamp(0.0, 1.0)
}

pub fn thunder_delay_for(distance: f32) -> f32 {
    0.04 + 2.76 * c(distance).powf(1.2)
}
pub fn thunder_gain_for(distance: f32) -> f32 {
    1.0 - 0.62 * c(distance)
}
pub fn thunder_cutoff_for(distance: f32) -> f32 {
    20000.0 - 18600.0 * c(distance)
}
pub fn thunder_rate_for(distance: f32) -> f32 {
    1.0 - 0.07 * c(distance)
}
pub fn flash_power_for(distance: f32) -> f32 {
    1.0 - 0.45 * c(distance)
}

#[derive(Clone, Debug)]
struct FastRng(u32);

impl FastRng {
    fn new(seed: i32) -> Self {
        let mut s = (seed as u32).wrapping_mul(2654435761).wrapping_add(0x9E3779B9);
        if s == 0 {
            s = 1;
        }
        Self(s)
    }
    fn next_u(&mut self) -> u32 {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.0 = s;
        s
    }
    fn unit(&mut self) -> f32 {
        (self.next_u() >> 8) as f32 * (1.0 / 16777216.0)
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

type ShownListener = Box<dyn FnMut(LightningStrike, f64) + Send>;

pub struct LightningSchedule {
    rng: FastRng,
    all: Vec<LightningStrike>,
    next: f64,
    id: i64,
    shown_up_to: i64,
    now: f64,
    shown_raises: u64,
    listeners: Vec<(u64, ShownListener)>,
    next_listener: u64,
    dropped: Vec<u64>,
}

impl LightningSchedule {
    pub const MIN_GAP: f64 = 4.0;
    pub const MAX_GAP: f64 = 11.0;
    pub const CAP: usize = 64;

    pub fn new(seed: i32) -> Self {
        Self {
            rng: FastRng::new(seed),
            all: Vec::new(),
            next: f64::NAN,
            id: 0,
            shown_up_to: 0,
            now: 0.0,
            shown_raises: 0,
            listeners: Vec::new(),
            next_listener: 0,
            dropped: Vec::new(),
        }
    }

    pub fn last_id(&self) -> i64 {
        self.id
    }

    pub fn now(&self) -> f64 {
        self.now
    }

    /// How many times a strike was flashed for the first time (the C# `Shown` event).
    pub fn shown_raises(&self) -> u64 {
        self.shown_raises
    }

    pub fn subscribe(&mut self, f: ShownListener) -> u64 {
        self.next_listener += 1;
        let id = self.next_listener;
        self.listeners.push((id, f));
        id
    }

    pub fn unsubscribe(&mut self, id: u64) {
        self.listeners.retain(|(i, _)| *i != id);
        if !self.dropped.contains(&id) {
            self.dropped.push(id);
        }
    }

    pub fn advance(&mut self, now: f64, storm: bool) {
        self.now = now;
        if !storm {
            self.next = f64::NAN;
            return;
        }
        if self.next.is_nan() {
            self.next = now + self.rng.range(1.0, 4.0) as f64;
        }
        let mut guard = 0;
        while self.next <= now && guard < 4 {
            guard += 1;
            let d = if self.rng.chance(0.3) { self.rng.range(0.0, 0.2) } else { self.rng.range(0.2, 1.0) };
            self.id += 1;
            self.all.push(LightningStrike { id: self.id, time: self.next, x01: self.rng.range(0.0, 1.0), distance: d });
            if self.all.len() > Self::CAP {
                self.all.remove(0);
            }
            self.next += self.rng.range(Self::MIN_GAP as f32, Self::MAX_GAP as f32) as f64;
        }
        if self.next <= now {
            self.next = now + self.rng.range(Self::MIN_GAP as f32, Self::MAX_GAP as f32) as f64;
        }
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn strikes_since(&self, after_id: i64) -> Vec<LightningStrike> {
        self.all.iter().copied().filter(|s| s.id > after_id).collect()
    }

    pub fn mark_shown(&mut self, s: LightningStrike) -> bool {
        if s.id <= self.shown_up_to {
            return false;
        }
        self.shown_up_to = s.id;
        self.shown_raises += 1;
        let now = self.now;
        let mut listeners = std::mem::take(&mut self.listeners);
        for (id, f) in listeners.iter_mut() {
            if self.dropped.contains(id) {
                continue;
            }
            f(s, now);
        }
        listeners.retain(|(id, _)| !self.dropped.contains(id));
        let mut added = std::mem::take(&mut self.listeners);
        added.retain(|(id, _)| !self.dropped.contains(id));
        listeners.append(&mut added);
        self.listeners = listeners;
        self.dropped.clear();
        true
    }

    pub fn last_shown(&self) -> i64 {
        self.shown_up_to
    }
}
