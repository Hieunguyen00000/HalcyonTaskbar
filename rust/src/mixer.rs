//! Ambient mixer. Work is done in fixed 256-frame blocks so the output does not
//! depend on the device's chunk size. A source whose gain is 0 is not rendered.
//! The output device is represented by `DeviceGate`: it opens only while something
//! can be heard and closes after two quiet seconds. Dropping the gate is the exit path.
//!
//! `AmbientMixer::studio` wires the v5.4 sources (recordings in `src/Sounds` plus the
//! synthesized wind, train and jet) so a buffer can be rendered without WASAPI.

use crate::config::AppConfig;
use crate::lightning::{self, LightningSchedule, LightningStrike};
use crate::regions::RegionProfile;
use crate::scene::SceneMood;
use crate::seasons::SeasonId;
use crate::sounds;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub const BLOCK: usize = 256;
pub const RATE: f32 = 44100.0;

pub trait SoundSource: Send {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, aux: f32);
}

struct Slot {
    src: Box<dyn SoundSource + Send>,
    left: Vec<f32>,
    right: Vec<f32>,
    level: f32,
    aux: f32,
    target_level: f32,
    target_aux: f32,
    gain: f32,
    target_gain: f32,
    render_calls: u64,
}

pub struct AmbientMixer {
    slots: Vec<(&'static str, Slot)>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    carry: usize,
    paused: bool,
    gain_k: f32,
    level_k: f32,
    train: Option<TrainControl>,
    airplane: Option<AirplaneControl>,
    thunder: Option<Arc<ThunderShared>>,
}

impl AmbientMixer {
    pub fn new(sources: Vec<(&'static str, Box<dyn SoundSource + Send>)>) -> Self {
        let gain_k = 1.0 - (-1.0 / (0.18 * RATE)).exp();
        let level_k = 1.0 - (-(BLOCK as f32) / (2.5 * RATE)).exp();
        let slots = sources
            .into_iter()
            .map(|(id, src)| {
                (id, Slot {
                    src,
                    left: vec![0.0; BLOCK],
                    right: vec![0.0; BLOCK],
                    level: 0.0,
                    aux: 0.0,
                    target_level: 0.0,
                    target_aux: 0.0,
                    gain: 0.0,
                    target_gain: 0.0,
                    render_calls: 0,
                })
            })
            .collect();
        Self {
            slots,
            out_l: vec![0.0; BLOCK],
            out_r: vec![0.0; BLOCK],
            carry: 0,
            paused: false,
            gain_k,
            level_k,
            train: None,
            airplane: None,
            thunder: None,
        }
    }

    /// Rain, thunder, wind, traffic, horns, train, airplane, birds, insects, animals, waves.
    pub fn studio() -> Self {
        let train = TrainControl::new();
        let airplane = AirplaneControl::new();
        let thunder = Arc::new(ThunderShared::new());
        let sources: Vec<(&'static str, Box<dyn SoundSource + Send>)> = vec![
            ("rain", Box::new(LoopSource::new("rain", 1.0))),
            ("thunder", Box::new(ThunderSource::new(thunder.clone()))),
            ("wind", Box::new(WindSource::new())),
            ("traffic", Box::new(LoopSource::new("traffic", 0.9))),
            ("horns", Box::new(HornSource::new())),
            ("train", Box::new(TrainSource::new(train.clone()))),
            ("airplane", Box::new(AirplaneSource::from_control(airplane.clone()))),
            ("birds", Box::new(LoopSource::new("birds", 1.0))),
            ("insects", Box::new(InsectSource::new())),
            ("animals", Box::new(AnimalSource::new())),
            ("waves", Box::new(LoopSource::new("waves", 0.9))),
        ];
        let mut m = Self::new(sources);
        m.train = Some(train);
        m.airplane = Some(airplane);
        m.thunder = Some(thunder);
        m
    }

    pub fn train(&self) -> TrainControl {
        self.train.clone().unwrap_or_else(TrainControl::new)
    }

    pub fn airplane_control(&self) -> AirplaneControl {
        self.airplane.clone().unwrap_or_else(AirplaneControl::new)
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Master and per-effect volumes are 0..100. A missing map, or a missing key, is 0.
    pub fn set_volume_map(&mut self, master: i32, per: Option<&BTreeMap<String, i32>>) {
        let master = master.clamp(0, 100) as f32 / 100.0;
        for (id, slot) in &mut self.slots {
            let v = per.and_then(|m| m.get(*id)).copied().unwrap_or(0).clamp(0, 100) as f32 / 100.0;
            slot.target_gain = master * v;
        }
    }

    pub fn strike(&mut self, strike: LightningStrike, age_seconds: f64) {
        let Some(th) = &self.thunder else { return };
        let allow = !self.paused
            && self.slots.iter().any(|(id, s)| *id == "thunder" && s.target_gain > 0.0 && s.target_level > 0.05);
        if allow {
            th.enqueue(strike, age_seconds);
        }
    }

    pub fn thunder_heard(&self) -> i64 {
        self.thunder.as_ref().map(|t| t.heard.load(Ordering::SeqCst)).unwrap_or(0)
    }

    pub fn thunder_plays(&self) -> Vec<(i64, f64)> {
        self.thunder.as_ref().map(|t| t.plays.lock().unwrap().clone()).unwrap_or_default()
    }

    pub fn set_volumes(&mut self, gains: &[(&str, f32)]) {
        for (id, slot) in &mut self.slots {
            slot.target_gain = gains.iter().find(|(k, _)| *k == *id).map(|(_, g)| *g).unwrap_or(0.0);
        }
    }

    pub fn set_scene(&mut self, levels: &[(&str, f32, f32)]) {
        for (id, slot) in &mut self.slots {
            if let Some((_, level, aux)) = levels.iter().find(|(k, _, _)| *k == *id) {
                slot.target_level = level.clamp(0.0, 1.0);
                slot.target_aux = aux.clamp(0.0, 1.0);
            } else {
                slot.target_level = 0.0;
            }
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn render_calls(&self, id: &str) -> u64 {
        self.slots.iter().find(|(k, _)| *k == id).map(|(_, s)| s.render_calls).unwrap_or(0)
    }

    pub fn wants_audio(&self) -> bool {
        !self.paused && self.slots.iter().any(|(_, s)| s.target_gain > 0.0)
    }

    pub fn has_activity(&self) -> bool {
        self.slots.iter().any(|(_, s)| s.gain > 1e-4 || (!self.paused && s.target_gain > 0.0 && s.target_level > 0.001))
    }

    /// Interleaved stereo. `count` is the number of floats (frames * 2).
    pub fn read(&mut self, buffer: &mut [f32]) -> usize {
        let frames = buffer.len() / 2;
        let mut done = 0;
        while done < frames {
            if self.carry == 0 {
                self.render_block();
                self.carry = BLOCK;
            }
            let take = (frames - done).min(self.carry);
            let from = BLOCK - self.carry;
            for i in 0..take {
                buffer[(done + i) * 2] = self.out_l[from + i];
                buffer[(done + i) * 2 + 1] = self.out_r[from + i];
            }
            self.carry -= take;
            done += take;
        }
        frames * 2
    }

    fn render_block(&mut self) {
        self.out_l.fill(0.0);
        self.out_r.fill(0.0);
        let gain_k = self.gain_k;
        let level_k = self.level_k;
        let paused = self.paused;
        for (_, slot) in &mut self.slots {
            let target = if paused { 0.0 } else { slot.target_gain };
            slot.level += (slot.target_level - slot.level) * level_k;
            slot.aux += (slot.target_aux - slot.aux) * level_k;
            if target == 0.0 && slot.gain < 1e-5 {
                slot.gain = 0.0;
                continue;
            }
            if slot.level < 1e-3 && slot.target_level < 1e-3 {
                slot.gain += (target - slot.gain) * (gain_k * BLOCK as f32).min(1.0);
                continue;
            }
            slot.left.fill(0.0);
            slot.right.fill(0.0);
            let level = slot.level;
            let aux = slot.aux;
            slot.src.render(&mut slot.left, &mut slot.right, level, aux);
            slot.render_calls += 1;
            let mut g = slot.gain;
            for i in 0..BLOCK {
                g += (target - g) * gain_k;
                self.out_l[i] += slot.left[i] * g;
                self.out_r[i] += slot.right[i] * g;
            }
            slot.gain = g;
        }
        for i in 0..BLOCK {
            self.out_l[i] = self.out_l[i].tanh();
            self.out_r[i] = self.out_r[i].tanh();
        }
    }

    /// Thunder follows a flashed strike. Ignored while thunder's target gain or level is ~0.
    pub fn strike_allowed(&self, _strike: LightningStrike) -> bool {
        if self.paused {
            return false;
        }
        self.slots.iter().any(|(id, s)| *id == "thunder" && s.target_gain > 0.0 && s.target_level > 0.05)
    }
}

/// Opens only while audio is wanted, closes 2 seconds after the fade is gone, and never retries after a failure.
#[derive(Clone, Debug)]
pub struct DeviceGate {
    pub open: bool,
    pub failed: bool,
    quiet_since: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceEvent {
    None,
    Opened,
    Closed,
}

impl DeviceGate {
    pub fn new() -> Self {
        Self { open: false, failed: false, quiet_since: None }
    }

    pub fn fail(&mut self) {
        self.failed = true;
        self.open = false;
        self.quiet_since = None;
    }

    pub fn update(&mut self, wants: bool, has_activity: bool, now: f64) -> DeviceEvent {
        if self.failed {
            return DeviceEvent::None;
        }
        if wants {
            self.quiet_since = None;
            if !self.open {
                self.open = true;
                return DeviceEvent::Opened;
            }
            return DeviceEvent::None;
        }
        if self.open {
            if !has_activity {
                match self.quiet_since {
                    None => self.quiet_since = Some(now),
                    Some(t) if now - t > 2.0 => {
                        self.open = false;
                        self.quiet_since = None;
                        return DeviceEvent::Closed;
                    }
                    _ => {}
                }
            } else {
                self.quiet_since = None;
            }
        }
        DeviceEvent::None
    }
}

/// Deterministic tone used by tests and as the synthesized wind/jet stand-in.
pub struct Tone {
    phase: f32,
    freq: f32,
}

impl Tone {
    pub fn new(freq: f32) -> Self {
        Self { phase: 0.0, freq }
    }
}

impl SoundSource for Tone {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, _aux: f32) {
        let step = self.freq / RATE;
        for i in 0..left.len() {
            let s = (self.phase * std::f32::consts::TAU).sin() * 0.2 * level;
            left[i] = s;
            right[i] = s * 0.9;
            self.phase = (self.phase + step).fract();
        }
    }
}

/// CC0 recordings live in the existing `src/Sounds` folder. They are decoded only
/// while an effect is audible, and the PCM is dropped when the cache is cleared.
pub struct SampleCache {
    pcm: Vec<(String, Vec<f32>)>,
}

impl SampleCache {
    pub fn new() -> Self {
        Self { pcm: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.pcm.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pcm.is_empty()
    }

    pub fn clear(&mut self) {
        self.pcm.clear();
    }

    pub fn decode_ogg(&mut self, id: &str, bytes: &[u8]) -> Result<usize, String> {
        if let Some((_, buf)) = self.pcm.iter().find(|(k, _)| k == id) {
            return Ok(buf.len());
        }
        let mut reader = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let mut pcm = Vec::new();
        while let Some(pkt) = reader.read_dec_packet_itl().map_err(|e| e.to_string())? {
            for s in pkt {
                pcm.push(s as f32 / 32768.0);
            }
            if pcm.len() > 44100 * 30 {
                break;
            }
        }
        let n = pcm.len();
        self.pcm.push((id.to_string(), pcm));
        Ok(n)
    }
}

// ── recordings and the procedural sources (no output device) ──────────────

#[derive(Clone)]
pub struct PcmClip {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl PcmClip {
    pub fn frames(&self) -> usize {
        self.l.len()
    }
}

pub fn bundled_sound_path(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/Sounds").join(format!("{name}.ogg"))
}

pub fn load_bundled_clip(name: &str) -> Option<Arc<PcmClip>> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, Option<Arc<PcmClip>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    let mut g = cache.lock().unwrap();
    if let Some(hit) = g.get(name) {
        return hit.clone();
    }
    let loaded = std::fs::read(bundled_sound_path(name)).ok().and_then(|b| decode_ogg_bytes(&b).ok()).map(Arc::new);
    g.insert(name.to_string(), loaded.clone());
    loaded
}

pub fn decode_ogg_bytes(bytes: &[u8]) -> Result<PcmClip, String> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let rate = reader.ident_hdr.audio_sample_rate as usize;
    let ch = (reader.ident_hdr.audio_channels as usize).max(1);
    let mut interleaved = Vec::new();
    while let Some(pkt) = reader.read_dec_packet_itl().map_err(|e| e.to_string())? {
        interleaved.extend(pkt);
    }
    let mut l = Vec::new();
    let mut r = Vec::new();
    let mut i = 0;
    while i + ch <= interleaved.len() {
        l.push(interleaved[i] as f32 / 32768.0);
        if ch >= 2 {
            r.push(interleaved[i + 1] as f32 / 32768.0);
        }
        i += ch;
    }
    if ch < 2 {
        r = l.clone();
    }
    if rate != RATE as usize && l.len() > 1 {
        l = resample(&l, rate);
        r = resample(&r, rate);
    }
    Ok(PcmClip { l, r })
}

fn resample(a: &[f32], rate: usize) -> Vec<f32> {
    let n = ((a.len() as u64) * (RATE as u64) / (rate as u64)) as usize;
    let mut o = vec![0.0f32; n];
    if a.is_empty() || n == 0 {
        return o;
    }
    let step = rate as f64 / RATE as f64;
    for (i, slot) in o.iter_mut().enumerate() {
        let p = i as f64 * step;
        let j = p as usize;
        let fr = (p - j as f64) as f32;
        let a0 = a[j.min(a.len() - 1)];
        let a1 = if j + 1 < a.len() { a[j + 1] } else { a0 };
        *slot = a0 + (a1 - a0) * fr;
    }
    o
}

fn one_pole(cutoff_hz: f32) -> f32 {
    1.0 - (-2.0 * std::f32::consts::PI * cutoff_hz.clamp(5.0, RATE * 0.45) / RATE).exp()
}

fn pan(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * 0.25 * std::f32::consts::PI;
    (a.cos(), a.sin())
}

struct Rng(u32);

impl Rng {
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
    fn noise(&mut self) -> f32 {
        (self.next_u() >> 8) as f32 * (2.0 / 16777216.0) - 1.0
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

struct Svf {
    low: f32,
    band: f32,
}

impl Svf {
    fn new() -> Self {
        Self { low: 0.0, band: 0.0 }
    }
    fn band(&mut self, x: f32, cutoff_hz: f32, q: f32) -> f32 {
        let f = 2.0 * (std::f32::consts::PI * cutoff_hz.clamp(20.0, RATE * 0.16) / RATE).sin();
        let damp = 1.0 / q.max(0.5);
        self.low += f * self.band;
        let high = x - self.low - damp * self.band;
        self.band += f * high;
        self.band
    }
}

struct Voice {
    clip: Option<Arc<PcmClip>>,
    pos: f64,
    rate: f64,
    delay: f64,
    lp_coef: f32,
    lp_l: f32,
    lp_r: f32,
    gl: f32,
    gr: f32,
}

impl Voice {
    fn new() -> Self {
        Self { clip: None, pos: 0.0, rate: 1.0, delay: 0.0, lp_coef: 1.0, lp_l: 0.0, lp_r: 0.0, gl: 1.0, gr: 1.0 }
    }
    fn active(&self) -> bool {
        self.clip.is_some()
    }
    fn start(&mut self, clip: Arc<PcmClip>, rate: f32, delay_seconds: f32, lp: f32) {
        let rate = if rate <= 0.0 { 1.0 } else { rate };
        let frames = clip.frames();
        self.rate = rate as f64;
        self.pos = if delay_seconds < 0.0 { (-delay_seconds) as f64 * RATE as f64 } else { 0.0 };
        self.delay = if delay_seconds > 0.0 { delay_seconds as f64 * RATE as f64 } else { 0.0 };
        self.lp_coef = lp;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
        if frames < 2 || self.pos >= frames as f64 - 1.0 {
            self.clip = None;
        } else {
            self.clip = Some(clip);
        }
    }
    fn mix(&mut self, left: &mut [f32], right: &mut [f32], gl: f32, gr: f32) {
        let Some(c) = self.clip.clone() else { return };
        let last = c.frames() - 1;
        let mono = c.l.len() == c.r.len() && c.l.as_ptr() == c.r.as_ptr();
        for i in 0..left.len() {
            if self.delay > 0.0 {
                self.delay -= 1.0;
                continue;
            }
            let j = self.pos as usize;
            if j >= last {
                self.clip = None;
                return;
            }
            let f = (self.pos - j as f64) as f32;
            let mut sl = c.l[j] + (c.l[j + 1] - c.l[j]) * f;
            let mut sr = if mono { sl } else { c.r[j] + (c.r[j + 1] - c.r[j]) * f };
            if self.lp_coef < 1.0 {
                self.lp_l += self.lp_coef * (sl - self.lp_l);
                self.lp_r += self.lp_coef * (sr - self.lp_r);
                sl = self.lp_l;
                sr = self.lp_r;
            }
            left[i] += sl * gl;
            right[i] += sr * gr;
            self.pos += self.rate;
        }
    }
}

struct LoopSource {
    name: &'static str,
    trim: f32,
    pos: usize,
}

impl LoopSource {
    fn new(name: &'static str, trim: f32) -> Self {
        Self { name, trim, pos: 0 }
    }
}

impl SoundSource for LoopSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, _aux: f32) {
        if level < 0.001 {
            return;
        }
        let Some(c) = load_bundled_clip(self.name) else { return };
        if c.frames() < 2 {
            return;
        }
        let g = level * self.trim;
        let n = c.frames();
        let mut p = self.pos % n;
        for i in 0..left.len() {
            left[i] += c.l[p] * g;
            right[i] += c.r[p] * g;
            p += 1;
            if p == n {
                p = 0;
            }
        }
        self.pos = p;
    }
}

struct WindSource {
    rng: Rng,
    band_l: Svf,
    band_r: Svf,
    whistle: Svf,
    gust: f32,
    gust_target: f32,
    timer: f32,
}

impl WindSource {
    fn new() -> Self {
        Self { rng: Rng::new(21), band_l: Svf::new(), band_r: Svf::new(), whistle: Svf::new(), gust: 0.3, gust_target: 0.4, timer: 0.0 }
    }
}

impl SoundSource for WindSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, _aux: f32) {
        for i in 0..left.len() {
            if self.timer <= 0.0 {
                self.gust_target = self.rng.range(0.25, 1.0);
                self.timer = self.rng.range(1.5, 5.0) * RATE;
            }
            self.timer -= 1.0;
            self.gust += (self.gust_target - self.gust) * 0.00004;
            let fc = 220.0 + 700.0 * self.gust;
            let amp = level * (0.3 + 0.7 * self.gust);
            let nl = self.rng.noise();
            let nr = self.rng.noise();
            let bl = self.band_l.band(nl, fc, 0.9) * amp * 0.9;
            let br = self.band_r.band(nr, fc * 1.07, 0.9) * amp * 0.9;
            let wh = self.whistle.band((nl + nr) * 0.5, 800.0 + 500.0 * self.gust, 14.0) * amp * self.gust * 0.5;
            left[i] += bl + wh;
            right[i] += br + wh;
        }
    }
}

#[derive(Clone)]
pub struct TrainControl(Arc<Mutex<TrainKnobs>>);

struct TrainKnobs {
    proximity: f32,
    pan: f32,
}

impl TrainControl {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(TrainKnobs { proximity: 0.0, pan: 0.0 })))
    }
    pub fn set_proximity(&self, v: f32) {
        self.0.lock().unwrap().proximity = v;
    }
    pub fn set_pan(&self, v: f32) {
        self.0.lock().unwrap().pan = v;
    }
}

struct TrainSource {
    ctrl: TrainControl,
    rng: Rng,
    lp: f32,
    lp_rumble: f32,
    clack_phase: f64,
    click_t: f32,
    horned: bool,
    horn: Voice,
    prox: f32,
}

impl TrainSource {
    fn new(ctrl: TrainControl) -> Self {
        Self {
            ctrl,
            rng: Rng::new(101),
            lp: 0.0,
            lp_rumble: 0.0,
            clack_phase: 0.0,
            click_t: 9.0,
            horned: false,
            horn: Voice::new(),
            prox: 0.0,
        }
    }
}

impl SoundSource for TrainSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, _aux: f32) {
        let (target, pan_v) = {
            let k = self.ctrl.0.lock().unwrap();
            (k.proximity.clamp(0.0, 1.0), k.pan)
        };
        if target < 0.04 {
            self.horned = false;
        }
        if !self.horned && target > 0.3 && level > 0.05 {
            self.horned = true;
            if let Some(clip) = load_bundled_clip("trainhorn") {
                self.horn.start(clip, 1.0, 0.0, 1.0);
            }
        }
        let (gl, gr) = pan(pan_v);
        for i in 0..left.len() {
            self.prox += (target - self.prox) * 0.0006;
            let p = self.prox * self.prox * level;
            if p < 1e-4 {
                continue;
            }
            let n = self.rng.noise();
            let cut = one_pole(300.0 + 5200.0 * self.prox);
            self.lp_rumble += one_pole(150.0) * (n - self.lp_rumble);
            let mut s = self.lp_rumble * 1.4;
            self.clack_phase += 4.3 / RATE as f64;
            let ph = self.clack_phase % 1.0;
            if ph < 4.3 / RATE as f64 {
                self.click_t = 0.0;
            }
            if (ph - 0.18).abs() < 4.3 / RATE as f64 {
                self.click_t = 0.0;
            }
            self.click_t += 1.0 / RATE;
            let click = n * (-self.click_t / 0.02).exp() * 0.6 + (2.0 * std::f32::consts::PI * 72.0 * self.click_t).sin() * (-self.click_t / 0.07).exp() * 0.5;
            s += click;
            self.lp += cut * (s - self.lp);
            let o = self.lp * p;
            left[i] += o * gl;
            right[i] += o * gr;
        }
        if self.horn.active() {
            let g = self.prox.clamp(0.0, 1.0) * level * 0.9 * 1.41;
            let gl = g * gl;
            let gr = g * gr;
            self.horn.mix(left, right, gl, gr);
        }
    }
}

#[derive(Clone)]
pub struct AirplaneControl(Arc<Mutex<AirKnobs>>);

struct AirKnobs {
    proximity: f32,
    thrust: f32,
    pan: f32,
}

impl AirplaneControl {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(AirKnobs { proximity: 0.0, thrust: 0.0, pan: 0.0 })))
    }
    pub fn set(&self, proximity: f32, thrust: f32, pan: f32) {
        let mut k = self.0.lock().unwrap();
        k.proximity = proximity;
        k.thrust = thrust;
        k.pan = pan;
    }
}

/// Jet rush. Silent while proximity is 0. The direct unit test drives the public fields;
/// the studio mixer drives the shared control instead.
pub struct AirplaneSource {
    pub proximity: f32,
    pub thrust: f32,
    pub pan: f32,
    ctrl: Option<AirplaneControl>,
    rng: Rng,
    lp1: f32,
    lp2: f32,
    prox: f32,
    thr: f32,
    ph: f64,
}

impl AirplaneSource {
    pub fn standalone() -> Self {
        Self {
            proximity: 0.0,
            thrust: 0.0,
            pan: 0.0,
            ctrl: None,
            rng: Rng::new(313),
            lp1: 0.0,
            lp2: 0.0,
            prox: 0.0,
            thr: 0.0,
            ph: 0.0,
        }
    }
    fn from_control(ctrl: AirplaneControl) -> Self {
        let mut s = Self::standalone();
        s.ctrl = Some(ctrl);
        s
    }
}

impl SoundSource for AirplaneSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, _aux: f32) {
        let (target_prox, target_thr, pan_v) = if let Some(ctrl) = &self.ctrl {
            let k = ctrl.0.lock().unwrap();
            (k.proximity, k.thrust, k.pan)
        } else {
            (self.proximity, self.thrust, self.pan)
        };
        let target_prox = target_prox.clamp(0.0, 1.0);
        let target_thr = target_thr.clamp(0.0, 1.0);
        let (gl, gr) = pan(pan_v);
        for i in 0..left.len() {
            self.prox += (target_prox - self.prox) * 0.0005;
            self.thr += (target_thr - self.thr) * 0.0004;
            let amp = self.prox * self.prox * level * (0.12 + 0.88 * self.thr);
            if amp < 1e-4 {
                continue;
            }
            let n = self.rng.noise();
            let cut = one_pole(220.0 + 2800.0 * self.thr);
            self.lp1 += cut * (n - self.lp1);
            self.lp2 += cut * (self.lp1 - self.lp2);
            let rush = self.lp2 * (2.5 + 0.5 * self.thr);
            self.ph += (520.0 + 780.0 * self.thr as f64) / RATE as f64;
            if self.ph > 1.0 {
                self.ph -= 1.0;
            }
            let whine = (2.0 * std::f32::consts::PI * self.ph as f32).sin() * 0.06 * self.thr;
            let o = (rush + whine) * amp;
            left[i] += o * gl;
            right[i] += o * gr;
        }
    }
}

struct ThunderShared {
    pending: Mutex<Vec<(LightningStrike, f64)>>,
    heard: AtomicI64,
    plays: Mutex<Vec<(i64, f64)>>,
}

impl ThunderShared {
    fn new() -> Self {
        Self { pending: Mutex::new(Vec::new()), heard: AtomicI64::new(0), plays: Mutex::new(Vec::new()) }
    }
    fn enqueue(&self, s: LightningStrike, age: f64) {
        let mut q = self.pending.lock().unwrap();
        if q.len() < 16 {
            q.push((s, age.max(0.0)));
        }
    }
}

const THUNDER_CLIPS: [&str; 8] = ["thunder1", "thunder2", "thunder3", "thunder4", "thunder5", "thunder6", "thunder7", "thunder8"];

struct ThunderSource {
    shared: Arc<ThunderShared>,
    voices: Vec<Voice>,
    rng: Rng,
    last: i32,
    rendered: i64,
}

impl ThunderSource {
    fn new(shared: Arc<ThunderShared>) -> Self {
        Self { shared, voices: (0..8).map(|_| Voice::new()).collect(), rng: Rng::new(41), last: -1, rendered: 0 }
    }
    fn spawn(&mut self, s: LightningStrike, age: f64) {
        let n = THUNDER_CLIPS.len();
        let mut k = (self.rng.unit() * n as f32) as usize % n;
        if k as i32 == self.last {
            k = (k + 1) % n;
        }
        self.last = k as i32;
        let Some(clip) = load_bundled_clip(THUNDER_CLIPS[k]) else { return };
        let Some(v) = self.voices.iter_mut().find(|v| !v.active()) else { return };
        let rate = lightning::thunder_rate_for(s.distance) * self.rng.range(0.97, 1.03);
        let gain = lightning::thunder_gain_for(s.distance) * 1.0 * 1.41;
        let (gl, gr) = pan((s.x01 * 2.0 - 1.0) * 0.7);
        let cutoff = lightning::thunder_cutoff_for(s.distance);
        let onset = 0.03f32;
        let delay = lightning::thunder_delay_for(s.distance) - age as f32 - onset / rate;
        let lp = if cutoff >= 19000.0 { 1.0 } else { one_pole(cutoff) };
        v.gl = gl * gain;
        v.gr = gr * gain;
        v.start(clip, rate, delay, lp);
        self.shared.heard.fetch_add(1, Ordering::SeqCst);
        let crack = self.rendered as f64 / RATE as f64 + lightning::thunder_delay_for(s.distance) as f64 - age;
        let mut plays = self.shared.plays.lock().unwrap();
        plays.push((s.id, crack));
        if plays.len() > 512 {
            plays.remove(0);
        }
    }
}

impl SoundSource for ThunderSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], _level: f32, _aux: f32) {
        let due: Vec<_> = std::mem::take(&mut *self.shared.pending.lock().unwrap());
        for (s, age) in due {
            self.spawn(s, age);
        }
        for v in &mut self.voices {
            if v.active() {
                let gl = v.gl;
                let gr = v.gr;
                v.mix(left, right, gl, gr);
            }
        }
        self.rendered += left.len() as i64;
    }
}

struct InsectSource {
    pa: f64,
    pb: f64,
    pc: f64,
}

impl InsectSource {
    fn new() -> Self {
        Self { pa: 0.0, pb: 11.0 * RATE as f64, pc: 0.0 }
    }
}

impl SoundSource for InsectSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, aux: f32) {
        if level < 0.001 {
            return;
        }
        let a = aux.clamp(0.0, 1.0) * (std::f32::consts::PI * 0.5);
        let night = a.cos();
        let day = a.sin();
        let cr = if night > 0.002 { load_bundled_clip("crickets") } else { None };
        let ci = if day > 0.002 { load_bundled_clip("cicadas") } else { None };
        let gc = level * night * 1.2;
        let gi = level * day * 0.8;
        const RATE_B: f64 = 0.975;
        for i in 0..left.len() {
            if let Some(cr) = &cr {
                if cr.frames() > 1 {
                    let x = sample_at(&cr.l, self.pa) * gc;
                    let y = sample_at(&cr.l, self.pb) * gc;
                    left[i] += x * 0.85 + y * 0.45;
                    right[i] += x * 0.45 + y * 0.85;
                    self.pa += 1.0;
                    self.pb += RATE_B;
                    let n = cr.frames() as f64;
                    if self.pa >= n {
                        self.pa -= n;
                    }
                    if self.pb >= n {
                        self.pb -= n;
                    }
                }
            }
            if let Some(ci) = &ci {
                if ci.frames() > 1 {
                    left[i] += sample_at(&ci.l, self.pc) * gi;
                    right[i] += sample_at(&ci.r, self.pc) * gi;
                    self.pc += 1.0;
                    let n = ci.frames() as f64;
                    if self.pc >= n {
                        self.pc -= n;
                    }
                }
            }
        }
    }
}

fn sample_at(a: &[f32], pos: f64) -> f32 {
    if a.is_empty() {
        return 0.0;
    }
    let n = a.len();
    let mut i = pos as usize % n;
    let f = (pos - pos.floor()) as f32;
    if pos < 0.0 {
        i = 0;
    }
    let j = if i + 1 == n { 0 } else { i + 1 };
    a[i] + (a[j] - a[i]) * f
}

struct EventVoices {
    voices: Vec<Voice>,
    rng: Rng,
    next_in: f64,
}

impl EventVoices {
    fn new(seed: i32, first_min: f32, first_max: f32, n: usize) -> Self {
        let mut rng = Rng::new(seed);
        let next_in = first_min as f64 + rng.unit() as f64 * (first_max - first_min) as f64;
        Self { voices: (0..n).map(|_| Voice::new()).collect(), rng, next_in }
    }
    fn play(&mut self, name: &str, gain: f32, pan_v: f32, rate: f32, delay: f32) -> bool {
        let Some(clip) = load_bundled_clip(name) else { return false };
        let Some(v) = self.voices.iter_mut().find(|v| !v.active()) else { return false };
        let (gl, gr) = pan(pan_v);
        v.gl = gl * 1.41 * gain;
        v.gr = gr * 1.41 * gain;
        v.start(clip, rate, delay, 1.0);
        true
    }
    fn mix(&mut self, left: &mut [f32], right: &mut [f32]) {
        for v in &mut self.voices {
            if v.active() {
                let gl = v.gl;
                let gr = v.gr;
                v.mix(left, right, gl, gr);
            }
        }
    }
}

struct HornSource {
    ev: EventVoices,
}

impl HornSource {
    fn new() -> Self {
        Self { ev: EventVoices::new(61, 0.6, 2.6, 12) }
    }
}

impl SoundSource for HornSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, _aux: f32) {
        if level > 0.01 {
            self.ev.next_in -= left.len() as f64 / RATE as f64;
            if self.ev.next_in <= 0.0 {
                let dist = self.ev.rng.range(0.1, 1.0);
                let pan_v = self.ev.rng.range(-0.9, 0.9);
                let amp = 1.0 - dist * 0.6;
                let rate = self.ev.rng.range(0.85, 1.2);
                let honks = if self.ev.rng.chance(0.55) {
                    1
                } else if self.ev.rng.chance(0.6) {
                    2
                } else {
                    3
                };
                let mut t = 0.0f32;
                for _ in 0..honks {
                    let r = rate * self.ev.rng.range(0.96, 1.04);
                    self.ev.play("horn", amp, pan_v, r, t);
                    t += self.ev.rng.range(0.45, 0.9);
                }
                let gap = self.ev.rng.range(2.5, 11.0) as f64 / (0.2 + level as f64 * 1.6);
                self.ev.next_in = gap;
            }
        }
        self.ev.mix(left, right);
    }
}

struct AnimalSource {
    ev: EventVoices,
}

impl AnimalSource {
    fn new() -> Self {
        Self { ev: EventVoices::new(81, 0.6, 2.6, 12) }
    }
}

impl SoundSource for AnimalSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, aux: f32) {
        if level > 0.01 {
            self.ev.next_in -= left.len() as f64 / RATE as f64;
            if self.ev.next_in <= 0.0 {
                let dist = self.ev.rng.range(0.2, 1.0);
                let amp = 1.0 - dist * 0.55;
                let pan_v = self.ev.rng.range(-1.0, 1.0);
                let roll = self.ev.rng.unit();
                let day = aux > 0.55;
                if day && roll < 0.5 {
                    let r = self.ev.rng.range(0.94, 1.08);
                    self.ev.play("rooster", amp, pan_v, r, 0.0);
                } else if !day && roll < 0.62 {
                    self.frogs(amp, pan_v);
                } else if roll < 0.8 {
                    self.dog(amp, pan_v);
                } else if !day {
                    self.frogs(amp, pan_v);
                } else {
                    let r = self.ev.rng.range(0.94, 1.08);
                    self.ev.play("rooster", amp, pan_v, r, 0.0);
                }
                let gap = self.ev.rng.range(4.0, 15.0) as f64 / (0.3 + level as f64 * 1.5);
                self.ev.next_in = gap;
            }
        }
        self.ev.mix(left, right);
    }
}

impl AnimalSource {
    fn frogs(&mut self, amp: f32, pan_v: f32) {
        let name = if self.ev.rng.chance(0.5) { "frogs1" } else { "frogs2" };
        let r = self.ev.rng.range(0.97, 1.03);
        self.ev.play(name, amp * 0.9, pan_v, r, 0.0);
    }
    fn dog(&mut self, amp: f32, pan_v: f32) {
        let barks = 1 + (self.ev.rng.unit() * 3.0) as i32 % 3;
        let mut t = 0.0f32;
        for _ in 0..barks {
            let r = self.ev.rng.range(0.9, 1.1);
            self.ev.play("dog", amp, pan_v, r, t);
            t += self.ev.rng.range(0.55, 1.1);
        }
    }
}

/// Headless stand-in for `AmbientEngine`: the mix and the open/close decision, without a WASAPI device.
pub struct AmbientEngine {
    mixer: Arc<Mutex<AmbientMixer>>,
    disposed: Arc<std::sync::atomic::AtomicBool>,
    gate: DeviceGate,
    listener: u64,
}

impl AmbientEngine {
    pub fn new(sched: &mut LightningSchedule) -> Self {
        let mixer = Arc::new(Mutex::new(AmbientMixer::studio()));
        let disposed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = disposed.clone();
        let mix = mixer.clone();
        let listener = sched.subscribe(Box::new(move |s, now| {
            if flag.load(Ordering::SeqCst) {
                return;
            }
            let age = (now - s.time).max(0.0);
            if let Ok(mut m) = mix.lock() {
                m.strike(s, age);
            }
        }));
        Self { mixer, disposed, gate: DeviceGate::new(), listener }
    }

    pub fn with_mixer<R>(&self, f: impl FnOnce(&mut AmbientMixer) -> R) -> R {
        f(&mut self.mixer.lock().unwrap())
    }

    pub fn device_open(&self) -> bool {
        self.gate.open
    }

    pub fn dispose(&mut self, sched: &mut LightningSchedule) {
        self.disposed.store(true, Ordering::SeqCst);
        sched.unsubscribe(self.listener);
        if let Ok(mut m) = self.mixer.lock() {
            m.set_paused(true);
        }
    }

    /// Applies volumes, the scene, and the pause flag, then asks the device gate.
    /// No audio device is opened here; `device_open` follows the gate.
    pub fn update(&mut self, cfg: &AppConfig, region: &RegionProfile, mood: &SceneMood, season: SeasonId, effects_on: bool, now: f64) {
        if self.disposed.load(Ordering::SeqCst) {
            return;
        }
        let preset = sounds::preset(region, mood, season);
        let vols: BTreeMap<String, i32> = sounds::effective(cfg, Some(&preset)).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let targets = sounds::targets(region, mood, season);
        let scene: Vec<(&str, f32, f32)> = targets.iter().map(|(id, t)| (*id, t.level, t.aux)).collect();
        let wants;
        let activity;
        {
            let mut m = self.mixer.lock().unwrap();
            m.set_volume_map(cfg.sound_master_volume, Some(&vols));
            m.set_scene(&scene);
            m.set_paused(!effects_on);
            wants = m.wants_audio();
            activity = m.has_activity();
        }
        let _ = self.gate.update(wants, activity, now);
    }
}
