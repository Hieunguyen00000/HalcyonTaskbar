//! Playback of the portable mixer. The device is closed when the gate says so
//! and when this value is dropped. Linux uses ALSA. macOS uses AudioQueue.

use crate::effects;
use crate::mixer::{AmbientMixer, DeviceEvent, DeviceGate};
use crate::sounds;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub struct AudioOut {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    gate: DeviceGate,
    mixer: Arc<Mutex<AmbientMixer>>,
}

impl AudioOut {
    pub fn new() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
            gate: DeviceGate::new(),
            mixer: Arc::new(Mutex::new(AmbientMixer::studio())),
        }
    }

    pub fn set_gains(&self, master: i32, volumes: &std::collections::BTreeMap<String, i32>) {
        let gains: Vec<(&str, f32)> = effects::IDS.iter().map(|id| {
            let v = volumes.get(*id).copied().unwrap_or(0);
            (*id, sounds::gain(master, v))
        }).collect();
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.set_volumes(&gains);
        }
    }

    pub fn update(&mut self, wants: bool, now: f64) {
        match self.gate.update(wants, wants, now) {
            DeviceEvent::Opened => self.start(),
            DeviceEvent::Closed => self.stop(),
            DeviceEvent::None => {}
        }
    }

    fn start(&mut self) {
        if self.thread.is_some() {
            return;
        }
        self.stop.store(false, Ordering::Relaxed);
        let stop = Arc::clone(&self.stop);
        let mixer = Arc::clone(&self.mixer);
        match std::thread::Builder::new().name("halcyon-audio".into()).spawn(move || play_loop(stop, mixer)) {
            Ok(handle) => self.thread = Some(handle),
            Err(_) => self.gate.fail(),
        }
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        self.stop();
    }
}

fn play_loop(stop: Arc<AtomicBool>, mixer: Arc<Mutex<AmbientMixer>>) {
    #[cfg(target_os = "linux")]
    {
        if linux_play(&stop, &mixer).is_err() {
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if macos_play(&stop, &mixer).is_err() {
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_play(stop: &AtomicBool, mixer: &Mutex<AmbientMixer>) -> Result<(), String> {
    use alsa::pcm::{Access, Format, HwParams, PCM};
    use alsa::{Direction, ValueOr};
    let pcm = PCM::new("default", Direction::Playback, false).map_err(|e| e.to_string())?;
    {
        let hwp = HwParams::any(&pcm).map_err(|e| e.to_string())?;
        hwp.set_channels(2).map_err(|e| e.to_string())?;
        hwp.set_rate(44100, ValueOr::Nearest).map_err(|e| e.to_string())?;
        hwp.set_format(Format::FloatLE).map_err(|e| e.to_string())?;
        hwp.set_access(Access::RWInterleaved).map_err(|e| e.to_string())?;
        pcm.hw_params(&hwp).map_err(|e| e.to_string())?;
    }
    pcm.prepare().map_err(|e| e.to_string())?;
    let io = pcm.io_f32().map_err(|e| e.to_string())?;
    let mut block = vec![0.0f32; 1024];
    while !stop.load(Ordering::Relaxed) {
        if let Ok(mut mixer) = mixer.lock() {
            mixer.read(&mut block);
        } else {
            block.fill(0.0);
        }
        let mut wrote = 0;
        while wrote < block.len() {
            match io.writei(&block[wrote..]) {
                Ok(n) if n > 0 => wrote += n * 2,
                Ok(_) => break,
                Err(e) => {
                    let _ = e;
                    let _ = pcm.prepare();
                    break;
                }
            }
        }
    }
    let _ = pcm.drain();
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_play(stop: &AtomicBool, mixer: &Mutex<AmbientMixer>) -> Result<(), String> {
    macos_queue::play(stop, mixer)
}

#[cfg(target_os = "macos")]
mod macos_queue {
    use super::*;
    use std::os::raw::{c_char, c_void};

    #[repr(C)]
    struct StreamDesc {
        sample_rate: f64,
        format_id: u32,
        format_flags: u32,
        bytes_per_packet: u32,
        frames_per_packet: u32,
        bytes_per_frame: u32,
        channels: u32,
        bits: u32,
        reserved: u32,
    }

    #[repr(C)]
    struct QueueBuffer {
        capacity: u32,
        data: *mut c_void,
        size: u32,
        user: *mut c_void,
        packet_capacity: u32,
        packets: *mut c_void,
    }

    type Queue = *mut c_void;
    type Callback = unsafe extern "C" fn(*mut c_void, Queue, *mut QueueBuffer);

    #[link(name = "AudioToolbox", kind = "framework")]
    extern "C" {
        fn AudioQueueNewOutput(
            format: *const StreamDesc,
            callback: Callback,
            user: *mut c_void,
            run_loop: *mut c_void,
            mode: *const c_void,
            flags: u32,
            out_queue: *mut Queue,
        ) -> i32;
        fn AudioQueueAllocateBuffer(queue: Queue, size: u32, out_buf: *mut *mut QueueBuffer) -> i32;
        fn AudioQueueEnqueueBuffer(queue: Queue, buf: *mut QueueBuffer, packets: u32, descs: *const c_void) -> i32;
        fn AudioQueueStart(queue: Queue, start_time: *const c_void) -> i32;
        fn AudioQueueStop(queue: Queue, immediate: u8) -> i32;
        fn AudioQueueDispose(queue: Queue, immediate: u8) -> i32;
    }

    struct User {
        mixer: *const Mutex<AmbientMixer>,
        stop: *const AtomicBool,
    }

    unsafe impl Send for User {}

    pub fn play(stop: &AtomicBool, mixer: &Mutex<AmbientMixer>) -> Result<(), String> {
        let format = StreamDesc {
            sample_rate: 44100.0,
            format_id: u32::from_be_bytes(*b"lpcm"),
            format_flags: 9, // float | packed
            bytes_per_packet: 8,
            frames_per_packet: 1,
            bytes_per_frame: 8,
            channels: 2,
            bits: 32,
            reserved: 0,
        };
        let user = Box::new(User { mixer: mixer as *const _, stop: stop as *const _ });
        let user_ptr = Box::into_raw(user);
        let mut queue: Queue = std::ptr::null_mut();
        let status = unsafe {
            AudioQueueNewOutput(&format, fill, user_ptr.cast(), std::ptr::null_mut(), std::ptr::null(), 0, &mut queue)
        };
        if status != 0 || queue.is_null() {
            unsafe { drop(Box::from_raw(user_ptr)) };
            return Err(format!("AudioQueueNewOutput {status}"));
        }
        for _ in 0..3 {
            let mut buf: *mut QueueBuffer = std::ptr::null_mut();
            let alloc = unsafe { AudioQueueAllocateBuffer(queue, 4096, &mut buf) };
            if alloc != 0 || buf.is_null() {
                break;
            }
            unsafe { fill(user_ptr.cast(), queue, buf) };
        }
        let started = unsafe { AudioQueueStart(queue, std::ptr::null()) };
        if started != 0 {
            unsafe {
                AudioQueueDispose(queue, 1);
                drop(Box::from_raw(user_ptr));
            }
            return Err(format!("AudioQueueStart {started}"));
        }
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(40));
        }
        unsafe {
            AudioQueueStop(queue, 1);
            AudioQueueDispose(queue, 1);
            drop(Box::from_raw(user_ptr));
        }
        let _ = std::ptr::null::<c_char>();
        Ok(())
    }

    unsafe extern "C" fn fill(user: *mut c_void, queue: Queue, buf: *mut QueueBuffer) {
        if user.is_null() || buf.is_null() {
            return;
        }
        let user = &*(user as *const User);
        if (*user.stop).load(Ordering::Relaxed) {
            return;
        }
        let bytes = (*buf).capacity as usize;
        let samples = bytes / 4;
        let slice = std::slice::from_raw_parts_mut((*buf).data as *mut f32, samples);
        if let Ok(mut mixer) = (*user.mixer).lock() {
            mixer.read(slice);
        } else {
            slice.fill(0.0);
        }
        (*buf).size = bytes as u32;
        AudioQueueEnqueueBuffer(queue, buf, 0, std::ptr::null());
    }
}
