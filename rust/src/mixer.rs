//! Ambient mixer. Work is done in fixed 256-frame blocks so the output does not
//! depend on the device's chunk size. A source whose gain is 0 is not rendered.
//! The output device is represented by `DeviceGate`: it opens only while something
//! can be heard and closes after two quiet seconds. Dropping the gate is the exit path.

use crate::lightning::LightningStrike;

pub const BLOCK: usize = 256;
pub const RATE: f32 = 44100.0;

pub trait SoundSource {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, aux: f32);
}

struct Slot {
    src: Box<dyn SoundSource>,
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
}

impl AmbientMixer {
    pub fn new(sources: Vec<(&'static str, Box<dyn SoundSource>)>) -> Self {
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
        }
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
