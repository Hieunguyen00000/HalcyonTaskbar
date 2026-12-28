//! WASAPI loopback into the FFT, and a render client for the ambient mixer.
//! Both clients stop and release on drop. The mixer gate still closes the
//! output after two quiet seconds by dropping this device.

use crate::analyzer::Analyzer;
use crate::config::AppConfig;
use crate::mixer::AmbientMixer;
use crate::win_com::{self, ComPtr};
use std::ffi::c_void;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL};

const COINIT_MULTITHREADED: u32 = 0;
const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;

pub struct AudioIo {
    capture: Option<Client>,
    render: Option<Client>,
    pub capture_open: bool,
    pub render_open: bool,
}

struct Client {
    audio: ComPtr,
    service: ComPtr,
}

impl Drop for AudioIo {
    fn drop(&mut self) {
        self.capture.take();
        self.render.take();
        unsafe { CoUninitialize() };
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            type Stop = unsafe extern "system" fn(*mut c_void) -> i32;
            if !self.audio.is_null() {
                let stop: Stop = win_com::vtable_fn(self.audio.as_ptr(), 11);
                let _ = stop(self.audio.as_ptr());
            }
        }
    }
}

impl AudioIo {
    pub fn open_loopback_and_render() -> Self {
        unsafe { open_both() }
    }

    /// RMS of the capture buffer, no FFT and no extra allocation. 0 when capture is idle.
    pub fn pump_rms(&mut self) -> f32 {
        let Some(cap) = self.capture.as_ref() else { return 0.0 };
        if cap.service.is_null() {
            return 0.0;
        }
        unsafe {
            type Next = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
            type GetBuf = unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32, *mut u32, *mut u64, *mut u64) -> i32;
            type Rel = unsafe extern "system" fn(*mut c_void, u32) -> i32;
            let next: Next = win_com::vtable_fn(cap.service.as_ptr(), 5);
            let get: GetBuf = win_com::vtable_fn(cap.service.as_ptr(), 3);
            let rel: Rel = win_com::vtable_fn(cap.service.as_ptr(), 4);
            let mut frames = 0u32;
            if next(cap.service.as_ptr(), &mut frames) < 0 || frames == 0 {
                return 0.0;
            }
            let mut data = std::ptr::null_mut();
            let mut n = 0u32;
            let mut flags = 0u32;
            let mut pos = 0u64;
            let mut qpc = 0u64;
            if get(cap.service.as_ptr(), &mut data, &mut n, &mut flags, &mut pos, &mut qpc) < 0 || data.is_null() || n == 0 {
                return 0.0;
            }
            let samples = std::slice::from_raw_parts(data as *const f32, n.min(4096) as usize);
            let mut sum = 0.0f32;
            for s in samples {
                sum += s * s;
            }
            let _ = rel(cap.service.as_ptr(), n);
            if samples.is_empty() {
                0.0
            } else {
                (sum / samples.len() as f32).sqrt().clamp(0.0, 1.0)
            }
        }
    }

    pub fn pump_capture(&mut self, analyzer: &mut Analyzer, cfg: &AppConfig) {
        let Some(cap) = self.capture.as_ref() else { return };
        if cap.service.is_null() {
            return;
        }
        unsafe {
            type Next = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
            type GetBuf = unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32, *mut u32, *mut u64, *mut u64) -> i32;
            type Rel = unsafe extern "system" fn(*mut c_void, u32) -> i32;
            let next: Next = win_com::vtable_fn(cap.service.as_ptr(), 5);
            let get: GetBuf = win_com::vtable_fn(cap.service.as_ptr(), 3);
            let rel: Rel = win_com::vtable_fn(cap.service.as_ptr(), 4);
            let mut frames = 0u32;
            if next(cap.service.as_ptr(), &mut frames) < 0 || frames == 0 {
                return;
            }
            let mut data = std::ptr::null_mut();
            let mut n = 0u32;
            let mut flags = 0u32;
            let mut pos = 0u64;
            let mut qpc = 0u64;
            if get(cap.service.as_ptr(), &mut data, &mut n, &mut flags, &mut pos, &mut qpc) < 0 || data.is_null() || n == 0 {
                return;
            }
            let samples = std::slice::from_raw_parts(data as *const f32, n as usize);
            let mut mono = vec![0.0f32; samples.len()];
            mono.copy_from_slice(samples);
            analyzer.process(&mono, cfg);
            let _ = rel(cap.service.as_ptr(), n);
        }
    }

    pub fn write_render(&mut self, mixer: &mut AmbientMixer, frames: usize) {
        let Some(rend) = self.render.as_ref() else { return };
        if rend.service.is_null() || frames == 0 {
            return;
        }
        unsafe {
            type GetBuf = unsafe extern "system" fn(*mut c_void, u32, *mut *mut u8) -> i32;
            type Rel = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
            let get: GetBuf = win_com::vtable_fn(rend.service.as_ptr(), 3);
            let rel: Rel = win_com::vtable_fn(rend.service.as_ptr(), 4);
            let mut data = std::ptr::null_mut();
            if get(rend.service.as_ptr(), frames as u32, &mut data) < 0 || data.is_null() {
                return;
            }
            let mut interleaved = vec![0.0f32; frames * 2];
            mixer.read(&mut interleaved);
            std::ptr::copy_nonoverlapping(interleaved.as_ptr(), data as *mut f32, interleaved.len());
            let _ = rel(rend.service.as_ptr(), frames as u32, 0);
        }
    }
}

unsafe fn open_both() -> AudioIo {
    let _ = CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED);
    let capture = open_client(true);
    let render = open_client(false);
    AudioIo { capture_open: capture.is_some(), render_open: render.is_some(), capture, render }
}

unsafe fn open_client(loopback: bool) -> Option<Client> {
    let clsid = win_com::guid(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
    let iid_enum = win_com::guid(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
    let mut raw = std::ptr::null_mut();
    if CoCreateInstance(&clsid, std::ptr::null_mut(), CLSCTX_ALL, &iid_enum, &mut raw) < 0 || raw.is_null() {
        return None;
    }
    let enumerator = ComPtr::from_raw(raw);
    type GetEp = unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32;
    let get_ep: GetEp = win_com::vtable_fn(enumerator.as_ptr(), 4);
    let mut dev_raw = std::ptr::null_mut();
    // eRender = 0, eConsole = 0
    if get_ep(enumerator.as_ptr(), 0, 0, &mut dev_raw) < 0 || dev_raw.is_null() {
        return None;
    }
    let device = ComPtr::from_raw(dev_raw);
    type Activate = unsafe extern "system" fn(*mut c_void, *const windows_sys::core::GUID, u32, *mut c_void, *mut *mut c_void) -> i32;
    let activate: Activate = win_com::vtable_fn(device.as_ptr(), 3);
    let iid_client = win_com::guid(0x1CB9AD4C, 0xDBFA, 0x4C32, [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2]);
    let mut client_raw = std::ptr::null_mut();
    if activate(device.as_ptr(), &iid_client, CLSCTX_ALL, std::ptr::null_mut(), &mut client_raw) < 0 || client_raw.is_null() {
        return None;
    }
    let audio = ComPtr::from_raw(client_raw);
    type Mix = unsafe extern "system" fn(*mut c_void, *mut *mut WaveFormat) -> i32;
    let mix: Mix = win_com::vtable_fn(audio.as_ptr(), 8);
    let mut fmt = std::ptr::null_mut();
    if mix(audio.as_ptr(), &mut fmt) < 0 || fmt.is_null() {
        return None;
    }
    if (*fmt).format_tag != WAVE_FORMAT_IEEE_FLOAT && (*fmt).format_tag != 0xFFFE {
        CoTaskMemFree(fmt as *const c_void);
        return None;
    }
    type Init = unsafe extern "system" fn(*mut c_void, u32, u32, i64, i64, *const WaveFormat, *const windows_sys::core::GUID) -> i32;
    let init: Init = win_com::vtable_fn(audio.as_ptr(), 3);
    let flags = if loopback { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
    let init_hr = init(audio.as_ptr(), 0, flags, 1_000_000, 0, fmt, std::ptr::null());
    CoTaskMemFree(fmt as *const c_void);
    if init_hr < 0 {
        return None;
    }
    let iid_svc = if loopback {
        win_com::guid(0xC8ADBD64, 0xE71E, 0x48A0, [0xA4, 0xDE, 0x18, 0x5C, 0x39, 0x5C, 0xD3, 0x17])
    } else {
        win_com::guid(0xF294ACFC, 0x3146, 0x4483, [0xA7, 0xBF, 0xAD, 0xDC, 0xA7, 0xC2, 0x60, 0xE2])
    };
    type GetService = unsafe extern "system" fn(*mut c_void, *const windows_sys::core::GUID, *mut *mut c_void) -> i32;
    let get_svc: GetService = win_com::vtable_fn(audio.as_ptr(), 14);
    let mut svc_raw = std::ptr::null_mut();
    if get_svc(audio.as_ptr(), &iid_svc, &mut svc_raw) < 0 || svc_raw.is_null() {
        return None;
    }
    let service = ComPtr::from_raw(svc_raw);
    type Start = unsafe extern "system" fn(*mut c_void) -> i32;
    let start: Start = win_com::vtable_fn(audio.as_ptr(), 10);
    if start(audio.as_ptr()) < 0 {
        return None;
    }
    Some(Client { audio, service })
}

#[repr(C)]
struct WaveFormat {
    format_tag: u16,
    channels: u16,
    samples_per_sec: u32,
    avg_bytes: u32,
    block_align: u16,
    bits: u16,
    cb_size: u16,
}

static DEVICE_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True once after the default render device changes. The host drops its clients and opens them again.
pub fn take_device_change() -> bool {
    DEVICE_CHANGED.swap(false, std::sync::atomic::Ordering::SeqCst)
}

static AUDIO_LEVEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static BAR_CURSOR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static BARS: [std::sync::atomic::AtomicU32; 8] = [const { std::sync::atomic::AtomicU32::new(0) }; 8];

pub fn audio_level() -> f32 {
    AUDIO_LEVEL.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0
}

/// Recent RMS samples, oldest to newest is not required — each slot is one capture.
pub fn audio_bar(index: usize) -> f32 {
    BARS[index % 8].load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0
}

pub fn note_audio_level(level: f32) {
    let q = (level.clamp(0.0, 1.0) * 1000.0) as u32;
    AUDIO_LEVEL.store(q, std::sync::atomic::Ordering::Relaxed);
    let i = BAR_CURSOR.fetch_add(1, std::sync::atomic::Ordering::Relaxed) as usize % 8;
    BARS[i].store(q, std::sync::atomic::Ordering::Relaxed);
}

/// `IMMNotificationClient::OnDefaultDeviceChanged`. One process-lifetime callback.
pub fn watch_default_device() {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    unsafe { start_device_watch() }
}

unsafe fn start_device_watch() {
    let _ = CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED);
    let clsid = win_com::guid(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
    let iid_enum = win_com::guid(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
    let mut raw = std::ptr::null_mut();
    if CoCreateInstance(&clsid, std::ptr::null_mut(), CLSCTX_ALL, &iid_enum, &mut raw) < 0 || raw.is_null() {
        return;
    }
    let enumerator = ComPtr::from_raw(raw);
    let client = Box::leak(Box::new(NotifyClient { vtbl: &NOTIFY_VTBL, refs: std::sync::atomic::AtomicI32::new(1) }));
    type Reg = unsafe extern "system" fn(*mut c_void, *mut NotifyClient) -> i32;
    let reg: Reg = win_com::vtable_fn(enumerator.as_ptr(), 6);
    let _ = reg(enumerator.as_ptr(), client);
}

#[repr(C)]
struct NotifyClient {
    vtbl: *const NotifyVtbl,
    refs: std::sync::atomic::AtomicI32,
}

#[repr(C)]
struct NotifyVtbl {
    qi: unsafe extern "system" fn(*mut NotifyClient, *const windows_sys::core::GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut NotifyClient) -> u32,
    release: unsafe extern "system" fn(*mut NotifyClient) -> u32,
    state: unsafe extern "system" fn(*mut NotifyClient, *const u16, u32) -> i32,
    added: unsafe extern "system" fn(*mut NotifyClient, *const u16) -> i32,
    removed: unsafe extern "system" fn(*mut NotifyClient, *const u16) -> i32,
    default_changed: unsafe extern "system" fn(*mut NotifyClient, i32, i32, *const u16) -> i32,
    property: unsafe extern "system" fn(*mut NotifyClient, *const u16, windows_sys::core::GUID) -> i32,
}

static NOTIFY_VTBL: NotifyVtbl = NotifyVtbl {
    qi: notify_qi,
    add_ref: notify_add,
    release: notify_release,
    state: notify_ok,
    added: notify_ok_id,
    removed: notify_ok_id,
    default_changed: notify_default,
    property: notify_prop,
};

unsafe extern "system" fn notify_qi(this: *mut NotifyClient, iid: *const windows_sys::core::GUID, out: *mut *mut c_void) -> i32 {
    if iid.is_null() || out.is_null() {
        return -0x7FFFBFFD; // E_POINTER
    }
    let id = *iid;
    let note = win_com::guid(0x7991EEC9, 0x7E89, 0x4D85, [0x83, 0x90, 0x6C, 0x70, 0x3C, 0xEC, 0x60, 0xC0]);
    let unk = win_com::guid(0x00000000, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
    let same = |a: windows_sys::core::GUID, b: windows_sys::core::GUID| a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4;
    if same(id, note) || same(id, unk) {
        *out = this as *mut c_void;
        notify_add(this);
        0
    } else {
        *out = std::ptr::null_mut();
        -0x7FFFBFFE // E_NOINTERFACE
    }
}

unsafe extern "system" fn notify_add(this: *mut NotifyClient) -> u32 {
    (*this).refs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) as u32 + 1
}

unsafe extern "system" fn notify_release(this: *mut NotifyClient) -> u32 {
    let n = (*this).refs.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    n.saturating_sub(1) as u32
}

unsafe extern "system" fn notify_ok(_: *mut NotifyClient, _: *const u16, _: u32) -> i32 {
    0
}
unsafe extern "system" fn notify_ok_id(_: *mut NotifyClient, _: *const u16) -> i32 {
    0
}
unsafe extern "system" fn notify_default(_: *mut NotifyClient, _: i32, _: i32, _: *const u16) -> i32 {
    DEVICE_CHANGED.store(true, std::sync::atomic::Ordering::SeqCst);
    0
}
unsafe extern "system" fn notify_prop(_: *mut NotifyClient, _: *const u16, _: windows_sys::core::GUID) -> i32 {
    0
}
