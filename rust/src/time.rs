//! Civil clock used by the scene, seasons, and weather scheduler.
//! Times are a clock face (year-month-day hour:minute), the same way the C# app
//! subtracts `DateTime` ticks without applying a timezone.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivilTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millis: u32,
}

impl CivilTime {
    pub fn new(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Self {
        Self { year, month, day, hour, minute, second, millis: 0 }
    }

    pub fn unix_seconds(self) -> f64 {
        let days = days_from_civil(self.year, self.month, self.day);
        days as f64 * 86400.0
            + self.hour as f64 * 3600.0
            + self.minute as f64 * 60.0
            + self.second as f64
            + self.millis as f64 / 1000.0
    }

    pub fn from_unix_seconds(secs: f64) -> Self {
        let secs = if secs.is_finite() { secs } else { 0.0 };
        let mut whole = secs.floor() as i64;
        let mut millis = ((secs - secs.floor()) * 1000.0).round() as u32;
        if millis >= 1000 {
            whole += 1;
            millis = 0;
        }
        let mut days = whole.div_euclid(86400);
        let mut sod = whole.rem_euclid(86400) as u32;
        if millis == 1000 {
            sod += 1;
            millis = 0;
        }
        if sod >= 86400 {
            days += 1;
            sod -= 86400;
        }
        let (year, month, day) = civil_from_days(days);
        let hour = sod / 3600;
        let minute = (sod % 3600) / 60;
        let second = sod % 60;
        Self { year, month, day, hour, minute, second, millis }
    }

    pub fn add_seconds(self, seconds: f64) -> Self {
        Self::from_unix_seconds(self.unix_seconds() + seconds)
    }

    pub fn add_minutes(self, minutes: f64) -> Self {
        self.add_seconds(minutes * 60.0)
    }

    /// Fractional hour 0..24 of this clock face, including seconds.
    pub fn hour_f(self) -> f32 {
        self.hour as f32
            + self.minute as f32 / 60.0
            + self.second as f32 / 3600.0
            + self.millis as f32 / 3_600_000.0
    }
}

/// Days since Unix epoch (Howard Hinnant).
pub fn days_from_civil(mut y: i32, m: u32, d: u32) -> i64 {
    y -= if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let doy = ((153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1) as u64;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era as i64 * 146097 + doe as i64 - 719468
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_epoch_and_known_date_roundtrip() {
        let e = CivilTime::from_unix_seconds(0.0);
        assert_eq!((e.year, e.month, e.day, e.hour), (1970, 1, 1, 0));
        let t = CivilTime::new(2026, 6, 15, 12, 30, 0);
        let back = CivilTime::from_unix_seconds(t.unix_seconds());
        assert_eq!((back.year, back.month, back.day, back.hour, back.minute), (2026, 6, 15, 12, 30));
    }
}
