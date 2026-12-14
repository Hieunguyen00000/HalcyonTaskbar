//! FFT spectrum. Buffers are sized in `configure` and reused by `process`.

use crate::color::Rgba;
use crate::config::AppConfig;

pub struct Analyzer {
    fft_size: usize,
    bar_count: usize,
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    mags: Vec<f32>,
    smoothed: Vec<f32>,
    peaks: Vec<f32>,
    bin_start: Vec<usize>,
    bin_end: Vec<usize>,
    sample_rate: f32,
    min_freq: f32,
    max_freq: f32,
    gain: f32,
    energy_env: f32,
    bass_env: f32,
    bass_slow: f32,
    beat_pulse: f32,
    pub energy: f32,
    pub bass: f32,
    pub beat: f32,
    pub wave_peak: f32,
    pub reallocs: u32,
}

impl Analyzer {
    pub fn new() -> Self {
        Self {
            fft_size: 0,
            bar_count: 0,
            window: Vec::new(),
            re: Vec::new(),
            im: Vec::new(),
            mags: Vec::new(),
            smoothed: Vec::new(),
            peaks: Vec::new(),
            bin_start: Vec::new(),
            bin_end: Vec::new(),
            sample_rate: 48000.0,
            min_freq: -1.0,
            max_freq: -1.0,
            gain: 4.0,
            energy_env: 0.0,
            bass_env: 0.0,
            bass_slow: 0.0,
            beat_pulse: 0.0,
            energy: 0.0,
            bass: 0.0,
            beat: 0.0,
            wave_peak: 0.0,
            reallocs: 0,
        }
    }

    pub fn bars(&self) -> &[f32] {
        &self.smoothed
    }

    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }

    pub fn gain(&self) -> f32 {
        self.gain
    }

    pub fn configure(&mut self, cfg: &AppConfig, sample_rate: f32) {
        let bins_changed = (self.min_freq - cfg.min_freq).abs() > 0.5 || (self.max_freq - cfg.max_freq).abs() > 0.5;
        let sr = if sample_rate > 0.0 { sample_rate } else { 48000.0 };
        let resize = self.fft_size != cfg.fft_size as usize
            || self.bar_count != cfg.bar_count as usize
            || (self.sample_rate - sr).abs() > 0.5
            || self.window.len() != cfg.fft_size as usize;
        self.fft_size = cfg.fft_size as usize;
        self.bar_count = cfg.bar_count as usize;
        self.sample_rate = sr;
        if resize {
            self.reallocs += 1;
            let n = self.fft_size;
            self.window = vec![0.0; n];
            self.re = vec![0.0; n];
            self.im = vec![0.0; n];
            self.mags = vec![0.0; n / 2];
            self.smoothed = vec![0.0; self.bar_count];
            self.peaks = vec![0.0; self.bar_count];
            self.bin_start = vec![0; self.bar_count];
            self.bin_end = vec![0; self.bar_count];
            for i in 0..n {
                self.window[i] = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (n as f32 - 1.0)).cos());
            }
            self.rebuild_bins(cfg.min_freq, cfg.max_freq);
        } else if bins_changed {
            self.rebuild_bins(cfg.min_freq, cfg.max_freq);
        }
    }

    fn rebuild_bins(&mut self, mut min_freq: f32, mut max_freq: f32) {
        self.min_freq = min_freq;
        self.max_freq = max_freq;
        let nyquist = self.fft_size / 2;
        let hz = self.sample_rate / self.fft_size as f32;
        min_freq = min_freq.max(hz);
        max_freq = max_freq.min(self.sample_rate / 2.0 - hz);
        if max_freq <= min_freq {
            max_freq = min_freq + hz * 2.0;
        }
        for b in 0..self.bar_count {
            let t0 = b as f32 / self.bar_count as f32;
            let t1 = (b + 1) as f32 / self.bar_count as f32;
            let f0 = min_freq * (max_freq / min_freq).powf(t0);
            let f1 = min_freq * (max_freq / min_freq).powf(t1);
            let mut i0 = (f0 / hz).floor() as usize;
            let mut i1 = (f1 / hz).ceil() as usize;
            i0 = i0.clamp(1, nyquist - 1);
            i1 = i1.clamp(i0 + 1, nyquist);
            self.bin_start[b] = i0;
            self.bin_end[b] = i1;
        }
    }

    pub fn process(&mut self, mono: &[f32], cfg: &AppConfig) {
        let n = self.fft_size;
        if mono.len() < n || n == 0 {
            return;
        }
        let mut wave_peak = 0.0f32;
        let mut rms_acc = 0.0f32;
        for i in 0..n {
            let s = mono[i];
            wave_peak = wave_peak.max(s.abs());
            rms_acc += s * s;
            self.re[i] = s * self.window[i];
            self.im[i] = 0.0;
        }
        self.wave_peak = wave_peak;
        let rms = (rms_acc / n as f32).sqrt();
        fft(&mut self.re, &mut self.im);
        let half = n / 2;
        for i in 0..half {
            let mag = (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt() / (n as f32 * 0.5);
            self.mags[i] = mag;
        }
        let hz = self.sample_rate / n as f32;
        let b0 = ((20.0 / hz) as usize).clamp(1, half - 1);
        let b1 = ((150.0 / hz) as usize).clamp(b0 + 1, half);
        let mut bass = 0.0f32;
        for i in b0..b1 {
            bass += self.mags[i];
        }
        bass /= (b1 - b0) as f32;
        if cfg.auto_gain {
            let mut peak_bar = 0.0f32;
            for b in 0..self.bar_count {
                peak_bar = peak_bar.max(self.average_bin(b));
            }
            if peak_bar > 1e-5 {
                let desired = (0.75 / peak_bar.max(1e-6)).clamp(0.4, 40.0);
                self.gain = self.gain * 0.98 + desired * 0.02;
            } else {
                self.gain = self.gain * 0.995 + 4.0 * 0.005;
            }
        } else {
            self.gain = 8.0;
        }
        let gain = self.gain * cfg.sensitivity;
        for b in 0..self.bar_count {
            let tilt = 0.7 + 0.6 * b as f32 / (self.bar_count as f32 - 1.0).max(1.0);
            let mut v = self.average_bin(b) * gain * tilt;
            v = compress(v).min(1.0);
            let sm = cfg.smoothing;
            self.smoothed[b] = self.smoothed[b] * sm + v * (1.0 - sm);
            self.peaks[b] = ease_peak(self.peaks[b], self.smoothed[b], cfg.peak_decay, cfg.peak_hold);
        }
        let energy = compress(rms * gain * 2.2).min(1.0);
        self.energy = envelope(&mut self.energy_env, energy, cfg.color_attack, cfg.color_release);
        self.bass = envelope(&mut self.bass_env, compress(bass * gain * 3.0).min(1.0), cfg.color_attack, cfg.color_release);
        self.bass_slow = self.bass_slow * 0.97 + self.bass * 0.03;
        let mut onset = 0.0;
        if self.bass > 0.08 && self.bass > self.bass_slow * 1.35 && self.bass - self.bass_slow > 0.05 {
            onset = ((self.bass - self.bass_slow) * 3.0).clamp(0.0, 1.0);
        }
        self.beat_pulse = (self.beat_pulse * 0.82).max(onset);
        self.beat = self.beat_pulse;
    }

    fn average_bin(&self, b: usize) -> f32 {
        let i0 = self.bin_start[b];
        let i1 = self.bin_end[b];
        let mut sum = 0.0;
        for i in i0..i1 {
            sum += self.mags[i];
        }
        sum / (i1 - i0).max(1) as f32
    }
}

/// Peak caps rise part of the way toward a louder bar instead of snapping, and
/// fall by `decay` without dropping through the bar.
pub fn ease_peak(peak: f32, bar: f32, decay: f32, hold: bool) -> f32 {
    if !hold {
        return bar;
    }
    if bar >= peak {
        peak + (bar - peak) * 0.55
    } else {
        (peak - decay).max(bar).max(0.0)
    }
}

fn compress(x: f32) -> f32 {
    (1.0 + 6.0 * x.max(0.0)).ln() / 7.0f32.ln()
}

fn envelope(env: &mut f32, value: f32, attack: f32, release: f32) -> f32 {
    let coeff = if value > *env { attack } else { release };
    *env += (value - *env) * coeff;
    *env
}

pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            let half = len >> 1;
            for k in 0..half {
                let u = i + k;
                let v = u + half;
                let t_re = w_re * re[v] - w_im * im[v];
                let t_im = w_re * im[v] + w_im * re[v];
                re[v] = re[u] - t_re;
                im[v] = im[u] - t_im;
                re[u] += t_re;
                im[u] += t_im;
                let nw_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = nw_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

pub fn map_background(cfg: &AppConfig, energy: f32, bass: f32, beat: f32) -> (u8, u8, u8, u8) {
    let mut t = (energy * 0.55 + bass * 0.45).clamp(0.0, 1.0);
    t = (t + beat * 0.25).clamp(0.0, 1.0);
    let c = if t < 0.5 {
        lerp_color(cfg.rgba_low, cfg.rgba_mid, t * 2.0)
    } else {
        lerp_color(cfg.rgba_mid, cfg.rgba_high, (t - 0.5) * 2.0)
    };
    let boost = 1.0 + beat * 0.35;
    let r = (c.r as f32 * boost).clamp(0.0, 255.0) as u8;
    let g = (c.g as f32 * boost).clamp(0.0, 255.0) as u8;
    let b = (c.b as f32 * boost).clamp(0.0, 255.0) as u8;
    let a = ((0.35 + 0.65 * t) * 255.0).clamp(0.0, 255.0) as u8;
    (r, g, b, a)
}

pub fn lerp_color(a: Rgba, c: Rgba, t: f32) -> Rgba {
    a.mix(c, t)
}

pub fn bar_color_at(cfg: &AppConfig, index: usize, count: usize, height: f32) -> Rgba {
    if !cfg.bar_color_by_frequency {
        return Rgba::rgb(cfg.rgba_bar.r, cfg.rgba_bar.g, cfg.rgba_bar.b);
    }
    let mut t = if count <= 1 { 0.0 } else { index as f32 / (count - 1) as f32 };
    t = (t * 0.75 + height * 0.25).clamp(0.0, 1.0);
    if t < 0.5 {
        lerp_color(cfg.rgba_low, cfg.rgba_mid, t * 2.0)
    } else {
        lerp_color(cfg.rgba_mid, cfg.rgba_high, (t - 0.5) * 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::ease_peak;

    #[test]
    fn peak_caps_ease_up_and_do_not_fall_through_the_bar() {
        let up = ease_peak(0.2, 1.0, 0.025, true);
        assert!(up > 0.2 && up < 1.0, "{up}");
        assert!((up - 0.64).abs() < 0.001);
        let down = ease_peak(0.8, 0.2, 0.025, true);
        assert!((down - 0.775).abs() < 0.001);
        assert_eq!(ease_peak(0.4, 0.9, 0.025, false), 0.9);
    }
}
