//! Adaptive frame clock and per-monitor surface ownership.
//!
//! The configured FPS (15–90) is the frame clock, the same interval as the C#
//! timer (`max(8, 1000 / Fps)`). A locked session, a hidden overlay, or a
//! fullscreen app pauses painting entirely. Static sky caches are dropped while
//! paused, and a monitor that disappears drops its whole surface.

use crate::render::Diorama;

/// Same cadence as the C# `TaskbarLayoutProbe` (about 400 ms), not every frame.
/// A bounds change probes immediately so a resize is not a frame late.
/// Icon layout is probed about once a second. C# uses 400 ms on a background
/// thread. On this host the probe shares the frame thread, so a faster cadence
/// puts a slow frame inside the 95th percentile.
pub const PROBE_INTERVAL_MS: u64 = 1000;

pub fn probe_due(now_ms: u64, last_ms: Option<u64>, bounds_changed: bool) -> bool {
    if bounds_changed || last_ms.is_none() {
        return true;
    }
    now_ms.saturating_sub(last_ms.unwrap_or(0)) >= PROBE_INTERVAL_MS
}

/// `UpdateLayeredWindow` and `SetWindowPos` only when the strip or its place changed.
pub fn present_due(pixels_changed: bool, place_changed: bool) -> bool {
    pixels_changed || place_changed
}

pub fn next_delay_ms(target_fps: u32, _motion: f32, paused: bool) -> Option<u32> {
    if paused {
        return None;
    }
    let cap = target_fps.clamp(15, 90);
    Some((1000 / cap).max(8))
}

/// Milliseconds to wait after a frame so the start-to-start gap stays on the
/// period. A 33 ms wait that starts after the paint runs slower than 30 fps.
/// The floor of 1 ms keeps a slow frame from arming a zero delay.
pub fn wait_after_frame_ms(period_ms: u32, spent_ms: u32) -> u32 {
    period_ms.saturating_sub(spent_ms).max(1)
}

/// Absolute due time in 100 ns units. The anchor is the previous fire, so work
/// that finishes inside the period does not stretch the gap. A frame that
/// already ran past the deadline waits 1 ms instead of spinning.
pub fn next_deadline_100ns(previous: i64, now: i64, period_100ns: i64) -> i64 {
    let period = period_100ns.max(10_000);
    let anchor = if previous > 0 && now.saturating_sub(previous) < period.saturating_mul(4) { previous } else { now };
    let next = anchor.saturating_add(period);
    if next > now.saturating_add(10_000) { next } else { now.saturating_add(10_000) }
}

/// Convert a performance-counter reading to 100 ns units without overflowing `i64`.
/// `counter * 10_000_000` saturates once the machine has been up for about a day
/// at 10 MHz, and a saturated clock makes every later deadline one period later.
pub fn qpc_to_100ns(counter: i64, freq: i64) -> i64 {
    let freq = freq.max(1) as i128;
    let ticks = (counter.max(0) as i128).saturating_mul(10_000_000) / freq;
    if ticks >= i64::MAX as i128 {
        i64::MAX
    } else {
        ticks as i64
    }
}

/// How many 30 fps steps the weather should advance.
/// The first sample is exactly one step, so a single `--frames 1` picture matches
/// a painter that has not kept state. A later sample follows the wall-clock gap,
/// clamped so a stall cannot fast-forward the rain across the bar.
pub fn frame_steps(previous: Option<f64>, now: f64) -> f32 {
    let Some(previous) = previous else {
        return 1.0;
    };
    if !now.is_finite() || !previous.is_finite() {
        return 1.0;
    }
    let dt = (now - previous).clamp(0.0, 0.1);
    let steps = (dt * 30.0).clamp(0.0, 3.0);
    // A steady 30 fps clock stays on exactly one step, so the picture does not drift.
    if (steps - 1.0).abs() < 0.02 {
        1.0
    } else {
        steps as f32
    }
}

/// Far clouds drift slower than near ones. The seed frame uses 1 so a single
/// still matches the picture without parallax.
/// Cyclists and road traffic use 1 on the seed frame. Later frames breathe
/// between 0.7 and 1 so the motion eases instead of holding a fixed step.
/// Extra lamp glow while audio is on. The seed frame and a silent level stay at 1.
pub fn audio_glow(enabled: bool, level: f32, live: bool) -> f32 {
    if !enabled || !live {
        return 1.0;
    }
    1.0 + 0.22 * level.clamp(0.0, 1.0)
}

pub fn motion_glide(live: bool, phase: f32) -> f32 {
    if !live {
        return 1.0;
    }
    let s = (phase.sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    0.7 + 0.3 * s
}

pub fn cloud_parallax(seed_frame: bool, far: bool) -> f32 {
    if seed_frame {
        1.0
    } else if far {
        0.45
    } else {
        1.35
    }
}

/// The conversion that stalled the host: `i64` multiplication saturates, and two
/// readings a second apart collapse to the same value.
pub fn saturating_i64_qpc_to_100ns(counter: i64, freq: i64) -> i64 {
    counter.saturating_mul(10_000_000) / freq.max(1)
}

/// Relative delay passed to `SetWaitableTimer`, in 100 ns units.
/// Negative means the deadline already passed. Anything past two periods is a
/// stale deadline, not a real wait.
pub fn relative_wait_100ns(due_100ns: i64, now_100ns: i64, period_100ns: i64) -> i64 {
    let cap = period_100ns.max(10_000).saturating_mul(2);
    let remain = due_100ns.saturating_sub(now_100ns);
    if remain <= 0 {
        0
    } else if remain > cap {
        cap
    } else {
        remain
    }
}

pub fn motion_of(rain: f32, snow: f32, storm: bool, train_visible: bool, plane_visible: bool, ambient: bool, cyclist: bool) -> f32 {
    let mut m: f32 = 0.04;
    if storm || rain > 0.2 || snow > 0.2 {
        m = m.max(1.0);
    }
    if train_visible || plane_visible {
        m = m.max(0.85);
    }
    if cyclist {
        m = m.max(0.45);
    }
    if ambient {
        m = m.max(0.22);
    }
    m
}

#[derive(Clone, Copy, Debug)]
pub struct PowerFlags {
    pub overlay_visible: bool,
    pub locked: bool,
    pub fullscreen: bool,
}

impl PowerFlags {
    pub fn paused(self) -> bool {
        !self.overlay_visible || self.locked || self.fullscreen
    }
}

pub struct MonitorSurface {
    pub id: u64,
    pub diorama: Diorama,
}

pub struct SurfaceSet {
    pub surfaces: Vec<MonitorSurface>,
}

impl SurfaceSet {
    pub fn new() -> Self {
        Self { surfaces: Vec::new() }
    }

    /// Keep surfaces whose ids are still present. New ids get a fresh diorama.
    /// Removed monitors drop their buffers immediately.
    pub fn sync(&mut self, ids: &[u64]) {
        self.surfaces.retain(|s| ids.contains(&s.id));
        for id in ids {
            if !self.surfaces.iter().any(|s| s.id == *id) {
                self.surfaces.push(MonitorSurface { id: *id, diorama: Diorama::new() });
            }
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused {
            for s in &mut self.surfaces {
                s.diorama.release_static();
            }
        }
    }

    pub fn live_buffers(&self) -> usize {
        self.surfaces.iter().filter(|s| s.diorama.buffer_bytes() > 0).count()
    }

    pub fn static_bytes(&self) -> usize {
        self.surfaces.iter().map(|s| s.diorama.static_bytes()).sum()
    }
}

/// Counts the resources a long-running session is allowed to hold.
#[derive(Clone, Debug, Default)]
pub struct ResourceLedger {
    pub frame_buffers: usize,
    pub static_caches: usize,
    pub audio_devices: usize,
    pub worker_threads: usize,
    pub weather_snapshots: usize,
    pub lightning_strikes: usize,
}

impl ResourceLedger {
    pub fn bounded(&self) -> bool {
        self.frame_buffers <= 16
            && self.static_caches <= 16
            && self.audio_devices <= 1
            && self.worker_threads <= 4
            && self.weather_snapshots <= 1
            && self.lightning_strikes <= 64
    }
}

#[cfg(test)]
mod tests {
    use super::{
        audio_glow, cloud_parallax, frame_steps, motion_glide, next_deadline_100ns, present_due, probe_due, qpc_to_100ns, relative_wait_100ns,
        saturating_i64_qpc_to_100ns,
        wait_after_frame_ms,
        PROBE_INTERVAL_MS,
    };

    #[test]
    fn the_next_wait_keeps_a_30_fps_period_after_the_paint() {
        assert_eq!(wait_after_frame_ms(33, 0), 33);
        assert_eq!(wait_after_frame_ms(33, 8), 25);
        assert_eq!(wait_after_frame_ms(33, 33), 1);
        assert_eq!(wait_after_frame_ms(33, 80), 1);
        assert_eq!(wait_after_frame_ms(250, 10), 240);
        let period = 330_000;
        assert_eq!(next_deadline_100ns(1_000_000, 1_050_000, period), 1_330_000);
        assert_eq!(next_deadline_100ns(1_000_000, 1_400_000, period), 1_410_000);
        assert_eq!(next_deadline_100ns(0, 5_000, period), 335_000);
    }

    #[test]
    fn qpc_conversion_survives_a_long_uptime_and_the_wait_stays_inside_two_periods() {
        let freq = 10_000_000;
        let day = 86_400 * freq;
        let later = day + freq;
        assert_eq!(qpc_to_100ns(later, freq) - qpc_to_100ns(day, freq), 10_000_000);
        // The i64 multiply of this counter saturates; the wide conversion must not.
        let huge = 3_000_000_000_000i64;
        assert_eq!(qpc_to_100ns(huge, freq), huge);
        let period = 330_000;
        let now = 50_000_000;
        assert_eq!(relative_wait_100ns(now + period, now, period), period);
        assert_eq!(relative_wait_100ns(now - 1, now, period), 0);
        assert_eq!(relative_wait_100ns(now + period * 10, now, period), period * 2);
        assert_eq!(frame_steps(None, 40.0), 1.0);
        assert_eq!(frame_steps(Some(40.0), 40.0 + 1.0 / 30.0), 1.0);
        assert_eq!(frame_steps(Some(0.0), 5.0), 3.0);
        assert_eq!(cloud_parallax(true, true), 1.0);
        assert_eq!(cloud_parallax(true, false), 1.0);
        assert!(cloud_parallax(false, true) < cloud_parallax(false, false));
        assert_eq!(audio_glow(false, 1.0, true), 1.0);
        assert_eq!(audio_glow(true, 1.0, false), 1.0);
        assert!((audio_glow(true, 1.0, true) - 1.22).abs() < 0.001);
        assert_eq!(motion_glide(false, 1.2), 1.0);
        let g = motion_glide(true, 0.4);
        assert!((0.7..=1.0).contains(&g), "{g}");
    }

    #[test]
    fn a_saturated_i64_multiply_freezes_the_clock() {
        let freq = 10_000_000i64;
        let early = 3_000_000_000_000i64;
        let later = early + freq;
        assert_eq!(saturating_i64_qpc_to_100ns(early, freq), saturating_i64_qpc_to_100ns(later, freq));
        assert!(qpc_to_100ns(later, freq) > qpc_to_100ns(early, freq));
        assert_eq!(qpc_to_100ns(later, freq) - qpc_to_100ns(early, freq), 10_000_000);
    }

    #[test]
    fn uia_is_not_every_frame_and_a_still_strip_is_not_presented() {
        assert!(probe_due(0, None, false));
        assert!(!probe_due(100, Some(0), false));
        assert!(probe_due(PROBE_INTERVAL_MS, Some(0), false));
        assert!(probe_due(10, Some(0), true));
        assert!(!present_due(false, false));
        assert!(present_due(true, false));
        assert!(present_due(false, true));
    }
}
