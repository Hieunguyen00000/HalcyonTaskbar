//! Train and airplane state machines. Pure functions of the cycle position.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrainPhase {
    Away = 0,
    Approach = 1,
    Alight = 2,
    Board = 3,
    Depart = 4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrainState {
    pub phase: TrainPhase,
    pub phase_t: f32,
    pub x: f32,
    pub speed: f32,
    pub doors: f32,
    pub alighting: f32,
    pub boarding: f32,
    pub visible: bool,
}

pub const TRAIN_PLAN: [(TrainPhase, f64); 5] = [
    (TrainPhase::Away, 0.04),
    (TrainPhase::Approach, 0.42),
    (TrainPhase::Alight, 0.06),
    (TrainPhase::Board, 0.06),
    (TrainPhase::Depart, 0.42),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanePhase {
    Away = 0,
    Climb = 1,
    Cruise = 2,
    Descent = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneState {
    pub phase: PlanePhase,
    pub phase_t: f32,
    pub x: f32,
    pub alt: f32,
    pub pitch_deg: f32,
    pub speed: f32,
    pub thrust: f32,
    pub visible: bool,
}

pub const PLANE_LEN: f32 = 34.0;
pub const CRUISE_ALT: f32 = 24.0;
pub const EDGE_ALT: f32 = 4.5;
pub const PLANE_PLAN: [(PlanePhase, f64); 4] = [
    (PlanePhase::Away, 0.20),
    (PlanePhase::Climb, 0.28),
    (PlanePhase::Cruise, 0.24),
    (PlanePhase::Descent, 0.28),
];

pub fn clamp01(v: f32) -> f32 {
    if v.is_nan() || v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

pub fn smooth(v: f32) -> f32 {
    let v = clamp01(v);
    v * v * (3.0 - 2.0 * v)
}

pub fn ease_out(v: f32) -> f32 {
    let v = clamp01(v);
    1.0 - (1.0 - v) * (1.0 - v)
}

pub fn ease_in(v: f32) -> f32 {
    let v = clamp01(v);
    v * v
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Pull a platform anchor toward a new measurement. A one-pixel icon jitter
/// barely moves; a real layout change glides instead of snapping the train.
pub fn ease_anchor(prev: f32, target: f32, dt: f32) -> f32 {
    let dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
    if dt <= 0.0 {
        return prev;
    }
    let k = 1.0 - (-dt / 0.30).exp();
    prev + (target - prev) * k
}

/// Follow a celestial parameter. A normal frame is already continuous, so it
/// is taken as-is. A jump (scene change, resume, a new exclusion span) eases.
pub fn follow_arc(prev: f32, target: f32, dt: f32) -> f32 {
    let on = |v: f32| (-0.08..=1.08).contains(&v);
    let mut d = target - prev;
    let wrapped = on(prev) && on(target);
    if wrapped {
        if d > 0.5 {
            d -= 1.0;
        } else if d < -0.5 {
            d += 1.0;
        }
    }
    if d.abs() <= 0.02 {
        return target;
    }
    let dt = if dt.is_finite() { dt.clamp(1.0 / 120.0, 0.1) } else { 1.0 / 30.0 };
    // A day-to-night jump is only a few hundredths of the arc, which is still
    // tens of pixels. Tau of a few seconds glides that instead of arriving in
    // under two seconds. A normal frame stays under the 0.02 threshold above.
    let k = 1.0 - (-dt / 2.8).exp();
    let next = prev + d * k;
    if wrapped && next < 0.0 {
        next + 1.0
    } else if wrapped && next > 1.0 {
        next - 1.0
    } else {
        next
    }
}

pub fn cycle(phase0: f64, time_seconds: f64, mut period_seconds: f64) -> f64 {
    if !period_seconds.is_finite() || period_seconds < 1.0 {
        period_seconds = 1.0;
    }
    let phase0 = if phase0.is_finite() { phase0 } else { 0.0 };
    let time_seconds = if time_seconds.is_finite() { time_seconds } else { 0.0 };
    let mut p = phase0 + time_seconds / period_seconds;
    p -= p.floor();
    if !p.is_finite() || p < 0.0 || p >= 1.0 {
        0.0
    } else {
        p
    }
}

pub fn locate(table: &[(i32, f64)], mut p: f64) -> (usize, f32) {
    if !p.is_finite() {
        p = 0.0;
    }
    p -= p.floor();
    let mut acc = 0.0;
    for (i, row) in table.iter().enumerate() {
        let end = acc + row.1;
        if p < end || i + 1 == table.len() {
            let t = ((p - acc) / row.1).clamp(0.0, 1.0) as f32;
            return (i, t);
        }
        acc = end;
    }
    (table.len().saturating_sub(1), 1.0)
}

pub fn start_of(table: &[(i32, f64)], index: usize) -> f64 {
    table.iter().take(index).map(|r| r.1).sum()
}

fn train_table() -> [(i32, f64); 5] {
    TRAIN_PLAN.map(|(p, f)| (p as i32, f))
}

pub fn train_phase_at(p: f64) -> (TrainPhase, f32) {
    let table = train_table();
    let (i, t) = locate(&table, p);
    (TRAIN_PLAN[i].0, t)
}

pub fn train_stop_start() -> f64 {
    start_of(&train_table(), TrainPhase::Alight as usize)
}

pub fn station_span(spans: &[(f32, f32)], bar_w: f32) -> (f32, f32) {
    spans
        .iter()
        .copied()
        .max_by(|a, b| (a.1 - a.0).partial_cmp(&(b.1 - b.0)).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((0.0, bar_w))
}

pub fn train_evaluate(p: f64, bar_w: f32, train_w: f32, stop_left: f32) -> TrainState {
    let (ph, t) = train_phase_at(p);
    let x0 = -train_w;
    let x1 = bar_w.max(stop_left + 1.0);
    match ph {
        TrainPhase::Away => TrainState {
            phase: ph, phase_t: t, x: x0, speed: 0.0, doors: 0.0, alighting: 0.0, boarding: 0.0, visible: false,
        },
        TrainPhase::Approach => TrainState {
            phase: ph,
            phase_t: t,
            x: lerp(x0, stop_left, ease_out(t)),
            speed: 1.0 - t,
            doors: 0.0,
            alighting: 0.0,
            boarding: 0.0,
            visible: true,
        },
        TrainPhase::Alight => TrainState {
            phase: ph,
            phase_t: t,
            x: stop_left,
            speed: 0.0,
            doors: clamp01(t / 0.18),
            alighting: t,
            boarding: 0.0,
            visible: true,
        },
        TrainPhase::Board => TrainState {
            phase: ph,
            phase_t: t,
            x: stop_left,
            speed: 0.0,
            doors: clamp01((1.0 - t) / 0.18),
            alighting: 1.0,
            boarding: t,
            visible: true,
        },
        TrainPhase::Depart => TrainState {
            phase: ph,
            phase_t: t,
            x: lerp(stop_left, x1, ease_in(t)),
            speed: t,
            doors: 0.0,
            alighting: 1.0,
            boarding: 1.0,
            visible: true,
        },
    }
}

pub fn passenger_walk(phase_progress: f32, i: i32, n: i32) -> f32 {
    let delay = if n <= 1 { 0.0 } else { 0.45 * i as f32 / (n - 1) as f32 };
    clamp01((phase_progress - delay) / 0.55)
}

fn plane_table() -> [(i32, f64); 4] {
    PLANE_PLAN.map(|(p, f)| (p as i32, f))
}

pub fn plane_phase_at(p: f64) -> (PlanePhase, f32) {
    let table = plane_table();
    let (i, t) = locate(&table, p);
    (PLANE_PLAN[i].0, t)
}

pub fn plane_marks(mut bar_w: f32) -> (f32, f32, f32, f32) {
    bar_w = bar_w.max(PLANE_LEN * 3.0);
    let enter = -PLANE_LEN * 0.5;
    let exit = bar_w + PLANE_LEN * 0.5;
    (enter, lerp(enter, exit, 0.34), lerp(enter, exit, 0.66), exit)
}

pub fn plane_evaluate(p: f64, bar_w: f32) -> PlaneState {
    let (ph, t) = plane_phase_at(p);
    let (enter, cruise_start, descent_start, exit) = plane_marks(bar_w);
    match ph {
        PlanePhase::Away => PlaneState {
            phase: ph, phase_t: t, x: enter, alt: EDGE_ALT, pitch_deg: 0.0, speed: 0.0, thrust: 0.0, visible: false,
        },
        PlanePhase::Climb => {
            let alt = lerp(EDGE_ALT, CRUISE_ALT, smooth(t));
            let pitch = 5.0 * (std::f32::consts::PI * (t * 1.15).clamp(0.0, 1.0)).sin() + 1.0;
            PlaneState {
                phase: ph,
                phase_t: t,
                x: lerp(enter, cruise_start, t),
                alt,
                pitch_deg: pitch,
                speed: 1.0,
                thrust: 0.92 - 0.12 * t,
                visible: true,
            }
        }
        PlanePhase::Cruise => {
            let bob = (t * 6.28 * 2.0).sin() * 0.6;
            PlaneState {
                phase: ph,
                phase_t: t,
                x: lerp(cruise_start, descent_start, t),
                alt: CRUISE_ALT + bob,
                pitch_deg: 1.0,
                speed: 1.0,
                thrust: 0.62,
                visible: true,
            }
        }
        PlanePhase::Descent => {
            let alt = lerp(CRUISE_ALT, EDGE_ALT, smooth(t));
            let pitch = -4.0 * (std::f32::consts::PI * (t * 1.15).clamp(0.0, 1.0)).sin();
            PlaneState {
                phase: ph,
                phase_t: t,
                x: lerp(descent_start, exit, t),
                alt,
                pitch_deg: pitch,
                speed: 1.0,
                thrust: 0.48 - 0.08 * t,
                visible: true,
            }
        }
    }
}

#[cfg(test)]
mod motion_tests {
    use super::{ease_anchor, follow_arc, train_evaluate};

    #[test]
    fn the_platform_anchor_glides_and_the_rail_position_stays_continuous() {
        let jumped = ease_anchor(100.0, 140.0, 1.0 / 30.0);
        assert!(jumped > 100.0 && jumped < 115.0, "{jumped}");
        assert!((ease_anchor(100.0, 101.0, 1.0 / 30.0) - 100.0).abs() < 0.2);
        let table = super::TRAIN_PLAN.map(|(ph, f)| (ph as i32, f));
        let mut prev = train_evaluate(super::start_of(&table, 1), 1200.0, 140.0, 400.0).x;
        let mut p = super::start_of(&table, 1);
        for _ in 0..90 {
            p += 1.0 / 30.0 / 120.0;
            let x = train_evaluate(p, 1200.0, 140.0, 400.0).x;
            assert!((x - prev).abs() < 8.0, "step {} from {prev}", x - prev);
            prev = x;
        }
    }

    #[test]
    fn a_moon_jump_eases_and_a_normal_step_is_exact() {
        let eased = follow_arc(0.10, 0.50, 1.0 / 30.0);
        assert!(eased > 0.10 && eased < 0.13, "one frame should barely move, got {eased}");
        let mut t = 0.10;
        for _ in 0..90 {
            t = follow_arc(t, 0.50, 1.0 / 30.0);
        }
        assert!(t > 0.28 && t < 0.50, "three seconds of easing, got {t}");
        assert!((follow_arc(0.40, 0.401, 1.0 / 30.0) - 0.401).abs() < 0.0001);
        let across = follow_arc(0.96, 0.04, 1.0 / 30.0);
        assert!(across > 0.96 || across < 0.08, "{across}");
    }
}
