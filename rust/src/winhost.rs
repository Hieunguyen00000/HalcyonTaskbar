//! Windows host. One layered, click-through overlay per taskbar. Each overlay
//! owns a single DIB section that is recreated only when the taskbar size
//! changes, then released on drop.
//!
//! Taskbar transparency is still the C++ TaskbarTap.dll (XAML Diagnostics).
//! This host never calls CreateRemoteThread and never asks for Administrator.
//! F8 hides the overlay and does not detach the TAP. Exit signals Restore and
//! releases the host lease so the DLL writes the original taskbar back.

#![cfg(windows)]

use crate::config::{self, AppConfig};
use crate::i18n;
use crate::layout::Rect;
use crate::lifecycle::ShellSession;
use crate::pace::{self, PowerFlags};
use crate::regions;
use crate::render::Diorama;
use crate::lifecycle::HotkeyEffect;
use crate::safety::tap_events;
use crate::tap_host::TapSession;
use crate::tray_win::{self, TrayIcon};
use crate::wasapi::AudioIo;
use crate::scene::{self, ComposeInput};
use crate::seasons::{self, SeasonCycler};
use crate::time::CivilTime;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, CreateWaitableTimerExW, OpenProcess, QueryFullProcessImageNameW, SetWaitableTimer, WaitForSingleObject, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, GetDpiForSystem, GetDpiForWindow, GetThreadDpiAwarenessContext, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW, FindWindowW, GetClassNameW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, IsWindow, IsWindowVisible, MsgWaitForMultipleObjects,
    PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE, MSG, PM_REMOVE, QS_ALLINPUT, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, ULW_ALPHA,
    WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_HOTKEY, WM_QUIT, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

#[link(name = "user32")]
extern "system" {
    fn GetGuiResources(process: windows_sys::Win32::Foundation::HANDLE, flags: u32) -> u32;
}

#[link(name = "wtsapi32")]
extern "system" {
    fn WTSRegisterSessionNotification(hwnd: HWND, flags: u32) -> i32;
    fn WTSUnRegisterSessionNotification(hwnd: HWND) -> i32;
}

const AC_SRC_OVER: u8 = 0;
const AC_SRC_ALPHA: u8 = 1;

struct Dib {
    w: i32,
    h: i32,
    mem: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
}

impl Dib {
    fn empty() -> Self {
        Self { w: 0, h: 0, mem: std::ptr::null_mut(), bmp: std::ptr::null_mut(), old: std::ptr::null_mut(), bits: std::ptr::null_mut() }
    }

    /// Recreate the section only when the pixel size changes.
    unsafe fn ensure(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        if self.w == w && self.h == h && !self.bits.is_null() {
            return true;
        }
        self.destroy();
        let screen = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(screen);
        ReleaseDC(std::ptr::null_mut(), screen);
        if mem.is_null() {
            return false;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [windows_sys::Win32::Graphics::Gdi::RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 }],
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(mem, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(mem);
            return false;
        }
        let old = SelectObject(mem, bmp);
        self.w = w;
        self.h = h;
        self.mem = mem;
        self.bmp = bmp;
        self.old = old;
        self.bits = bits as *mut u8;
        true
    }

    /// Release GDI objects without assigning `*self`.
    ///
    /// `*self = Self::empty()` would drop the value currently in `self`. `Drop`
    /// calls `destroy`, so that assignment calls `Drop` again until the stack
    /// overflows (STATUS_STACK_OVERFLOW, thousands of identical frames).
    unsafe fn destroy(&mut self) {
        let mem = std::mem::replace(&mut self.mem, std::ptr::null_mut());
        let bmp = std::mem::replace(&mut self.bmp, std::ptr::null_mut());
        let old = std::mem::replace(&mut self.old, std::ptr::null_mut());
        self.bits = std::ptr::null_mut();
        self.w = 0;
        self.h = 0;
        if !mem.is_null() && !old.is_null() {
            SelectObject(mem, old);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe { self.destroy() }
    }
}

struct Overlay {
    id: u64,
    hwnd: HWND,
    dib: Dib,
    diorama: Diorama,
    last_hash: u64,
    last_place: Rect,
    last_probe_ms: Option<u64>,
    shown: bool,
    cutouts: Vec<Rect>,
    back: HWND,
    z_tick: u32,
    /// Last calm-scene time bucket that was actually drawn. Idle frames reuse it.
    painted_bucket: i64,
    last_alpha: u8,
}

const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const PBT_APMRESUMEAUTOMATIC: WPARAM = 0x12;
const PBT_APMRESUMESUSPEND: WPARAM = 0x7;
const WTS_SESSION_LOCK: WPARAM = 0x7;
const WTS_SESSION_UNLOCK: WPARAM = 0x8;

pub fn run(args: &[String]) -> Result<(), String> {
    let dpi_line = enable_per_monitor_v2();
    install_panic_log();
    crate::host_log::line("startup");
    crate::host_log::line(&dpi_line);
    if args.iter().any(|a| a == "--settings-probe") {
        return unsafe { crate::portal_win::run_probe() };
    }
    let smoke = smoke_seconds(args);
    if smoke.is_some() {
        crate::host_log::line("smoke: message loop without TAP");
    }
    let singleton = match acquire_singleton() {
        Some(h) => h,
        None => return Ok(()),
    };
    let config_path = config::local_config_path();
    let first_run = !config_path.exists();
    let (mut cfg, _) = config::load_path(&config_path);
    if first_run {
        let _ = config::save_path(&config_path, &cfg);
    }
    cfg.retire_audio_engine();
    i18n::set(&cfg.language);
    let mut session = ShellSession::new();
    let mut overlays: Vec<Overlay> = Vec::new();
    let mut cycler = SeasonCycler::new();
    let result = unsafe { message_loop(&mut cfg, &mut session, &mut overlays, &mut cycler, smoke, first_run) };
    unsafe { CloseHandle(singleton) };
    result
}

fn acquire_singleton() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    let name = wide(tap_events::SINGLETON);
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return None;
        }
        Some(handle)
    }
}

fn note_client_animation() {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, data: *mut std::ffi::c_void, ini: u32) -> i32;
    }
    let mut on = 1i32;
    let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut on as *mut i32 as *mut std::ffi::c_void, 0) };
    let enabled = ok == 0 || on != 0;
    crate::scene::set_reduced_motion(!enabled);
}

fn gui_objects(flag: u32) -> u32 {
    unsafe { GetGuiResources(windows_sys::Win32::System::Threading::GetCurrentProcess(), flag) }
}

unsafe fn apply_portal_config(cfg: &AppConfig) {
    let ctx = HOST.load(Ordering::SeqCst);
    if ctx.is_null() {
        return;
    }
    let ctx = &mut *ctx;
    let previous_hotkey = ctx.cfg.hotkey.clone();
    let lang_changed = ctx.cfg.language != cfg.language;
    *ctx.cfg = cfg.clone();
    ctx.cfg.retire_audio_engine();
    if lang_changed {
        i18n::set(&ctx.cfg.language);
    }
    if ctx.cfg.hotkey != previous_hotkey {
        if register_hotkey(ctx.host, &ctx.cfg.hotkey, &previous_hotkey) {
            crate::portal_win::set_hotkey_feedback(true, &ctx.cfg.hotkey);
            ctx.tray.set_tip(ctx.cfg);
        } else {
            let failed = ctx.cfg.hotkey.clone();
            ctx.cfg.hotkey = previous_hotkey.clone();
            crate::portal_win::set_hotkey_feedback(false, &previous_hotkey);
            ctx.tray.set_tip(ctx.cfg);
            let display = crate::hotkey::try_parse(&failed).map(|h| h.display).unwrap_or(failed);
            ctx.tray.balloon(i18n::APP_NAME, &i18n::format_key("BalloonHotkeyFailed", &[&display]));
        }
    }
    ctx.tray.set_tip(ctx.cfg);
    invalidate_overlays(ctx.overlays);
}

fn register_hotkey(host: HWND, requested: &str, previous: &str) -> bool {
    let Some(hk) = crate::hotkey::try_parse(requested) else {
        crate::host_log::line(&format!("hotkey: could not parse {requested}"));
        return false;
    };
    unsafe { UnregisterHotKey(host, 1) };
    let ok = unsafe { RegisterHotKey(host, 1, hk.modifiers, hk.vk) } != 0;
    if ok {
        crate::host_log::line(&format!("hotkey: RegisterHotKey({}) ok", hk.display));
        return true;
    }
    let err = unsafe { GetLastError() };
    crate::host_log::line(&format!("hotkey: RegisterHotKey({}) failed win32={err}", hk.display));
    if previous != requested {
        if let Some(prev) = crate::hotkey::try_parse(previous) {
            let restored = unsafe { RegisterHotKey(host, 1, prev.modifiers, prev.vk) } != 0;
            crate::host_log::line(&format!("hotkey: kept {} registered={restored}", prev.display));
        }
    }
    false
}

unsafe fn run_portal_update() {
    let ctx = HOST.load(Ordering::SeqCst);
    if ctx.is_null() {
        return;
    }
    try_self_update((*ctx).cfg);
}

fn invalidate_overlays(overlays: &mut [Overlay]) {
    for o in overlays {
        o.last_probe_ms = None;
        o.last_place = Rect::empty();
        o.shown = false;
    }
}

/// Create and destroy an overlay, cycle DIB sizes, and open and close settings.
/// GDI and USER counts must stay flat. This runs on Windows CI with no Explorer.
unsafe fn smoke_exercise(host: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE, overlay_class: *const u16, cfg: &AppConfig) -> Result<(), String> {
    crate::portal_win::set_portal_fade(false);
    // The first real window loads theme brushes that stay for the process.
    // Count objects only after that warmup, then require the stress pass to stay flat.
    cycle_overlay_and_settings(host, instance, overlay_class, cfg, 4)?;
    let pg0 = gui_objects(0);
    let pu0 = gui_objects(1);
    for _ in 0..50 {
        let settings = crate::portal_win::open(host, cfg);
        if settings.is_null() {
            return Err("settings window was not created".into());
        }
        DestroyWindow(settings);
    }
    let pg1 = gui_objects(0);
    let pu1 = gui_objects(1);
    crate::host_log::line(&format!("portal open/close x50 gdi {pg0}->{pg1} user {pu0}->{pu1}"));
    let tg0 = gui_objects(0);
    let tu0 = gui_objects(1);
    for _ in 0..30 {
        crate::tray_win::build_and_destroy_menu(cfg);
    }
    let tg1 = gui_objects(0);
    let tu1 = gui_objects(1);
    crate::host_log::line(&format!("tray menu x30 gdi {tg0}->{tg1} user {tu0}->{tu1}"));
    if tg1 > tg0 || tu1 > tu0 {
        return Err(format!("tray menu gui objects grew gdi {tg0}->{tg1} user {tu0}->{tu1}"));
    }
    if pg1 > pg0.saturating_add(2) || pu1 > pu0.saturating_add(2) {
        return Err(format!("portal gui objects grew gdi {pg0}->{pg1} user {pu0}->{pu1}"));
    }
    let g0 = gui_objects(0);
    let u0 = gui_objects(1);
    cycle_overlay_and_settings(host, instance, overlay_class, cfg, 4000)?;
    let g1 = gui_objects(0);
    let u1 = gui_objects(1);
    crate::host_log::line(&format!("smoke gdi {g0}->{g1} user {u0}->{u1}"));
    if g1 > g0.saturating_add(2) || u1 > u0.saturating_add(2) {
        return Err(format!("gui objects grew gdi {g0}->{g1} user {u0}->{u1}"));
    }
    Ok(())
}

unsafe fn cycle_overlay_and_settings(host: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE, overlay_class: *const u16, cfg: &AppConfig, passes: u32) -> Result<(), String> {
    let overlay = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        overlay_class,
        wide("HalcyonSmoke").as_ptr(),
        WS_POPUP,
        0,
        0,
        64,
        32,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    );
    if overlay.is_null() {
        return Err("smoke overlay was not created".into());
    }
    let mut dib = Dib::empty();
    for i in 0..passes {
        let w = 16 + (i % 17) as i32 * 8;
        let h = 8 + (i % 5) as i32 * 4;
        if !dib.ensure(w, h) {
            return Err(format!("dib ensure {w}x{h} failed"));
        }
        SetWindowPos(overlay, std::ptr::null_mut(), 0, 0, w, h, SWP_NOMOVE | SWP_NOACTIVATE);
    }
    dib.destroy();
    drop(dib);
    DestroyWindow(overlay);
    let settings = crate::portal_win::open(host, cfg);
    if settings.is_null() {
        return Err("settings window was not created".into());
    }
    let mut suggested = RECT { left: 80, top: 80, right: 600, bottom: 720 };
    SendMessageW(settings, WM_DPICHANGED, 144, &mut suggested as *mut RECT as isize);
    DestroyWindow(settings);
    let mut tray = TrayIcon::add(host);
        if let Some(line) = tray.ensure(cfg) {
        crate::host_log::line(&line);
    }
    drop(tray);
    let mut msg = MSG { hwnd: std::ptr::null_mut(), message: 0, wParam: 0, lParam: 0, time: 0, pt: POINT { x: 0, y: 0 } };
    while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
        if msg.message == WM_DESTROY && msg.hwnd == host {
            PostQuitMessage(0);
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(())
}

fn smoke_seconds(args: &[String]) -> Option<u64> {
    let i = args.iter().position(|a| a == "--smoke")?;
    args.get(i + 1).and_then(|s| s.parse().ok()).or(Some(3))
}

unsafe fn message_loop(cfg: &mut AppConfig, mut session: &mut ShellSession, mut overlays: &mut Vec<Overlay>, cycler: &mut SeasonCycler, smoke: Option<u64>, first_run: bool) -> Result<(), String> {
    let class_host = wide(crate::host_logic::HOST_CLASS);
    let class_overlay = wide("HalcyonRustOverlay");
    let instance = GetModuleHandleW(std::ptr::null());
    register(&class_host, instance, Some(host_proc))?;
    register(&class_overlay, instance, Some(overlay_proc))?;
    // The crashing path is Dib::ensure. Exercise it even when no taskbar exists.
    {
        let mut probe = Dib::empty();
        if probe.ensure(32, 16) {
            crate::host_log::line("dib: 32x16 created");
        } else {
            crate::host_log::line("dib: create failed");
            return Err("dib create failed".into());
        }
    }
    let host_title = wide(crate::host_logic::HOST_CLASS);
    let host = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class_host.as_ptr(),
        host_title.as_ptr(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    );
    if host.is_null() {
        crate::host_log::line("host window failed");
        return Err("host window failed".into());
    }
    // Realize a hidden top-level window. A never-shown 0×0 popup is invisible to
    // FindWindow, so WM_CLOSE from another process never arrives.
    ShowWindow(host, 0);
    let found = FindWindowW(class_host.as_ptr(), std::ptr::null());
    if found != host {
        crate::host_log::line(&format!("FindWindow HalcyonRustHost failed found={found:?} host={host:?}"));
        return Err("FindWindow HalcyonRustHost failed".into());
    }
    crate::host_log::line("host window created");
    note_client_animation();
    crate::host_log::line("FindWindow HalcyonRustHost ok");
    let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
    let _ = WTSRegisterSessionNotification(host, 0);
    if smoke.is_some() {
        smoke_exercise(host, instance, class_overlay.as_ptr(), cfg)?;
        let mut suggested = RECT { left: 0, top: 0, right: 64, bottom: 32 };
        SendMessageW(host, WM_DPICHANGED, 96, &mut suggested as *mut RECT as isize);
        PostMessageW(host, WM_DISPLAYCHANGE, 0, 0);
        if taskbar_created != 0 {
            PostMessageW(host, taskbar_created, 0, 0);
        }
    }
    unsafe { crate::portal_win::prime_common_controls() };
    let hotkey_ok = register_hotkey(host, &cfg.hotkey, &cfg.hotkey);
    let primary = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
    let mut pid = 0u32;
    if !primary.is_null() {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(primary, &mut pid);
    }
    let mut tap = if smoke.is_some() {
        crate::host_log::line("smoke: skipping TAP attach");
        TapSession::detached()
    } else {
        let path = tap_dll_path();
        crate::host_log::line(&format!("tap attach pid={pid} dll={path}"));
        let tap = TapSession::attach(pid, &path);
        crate::host_log::line(&format!("tap {}", tap.status));
        tap
    };
    if tap.attached {
        session.note_attached(pid);
    } else {
        session.note_safe();
    }
    let mut tray = TrayIcon::add(host);
        if let Some(line) = tray.ensure(cfg) {
        crate::host_log::line(&line);
    }
    if smoke.is_none() {
        if !hotkey_ok {
            let display = crate::hotkey::try_parse(&cfg.hotkey).map(|h| h.display).unwrap_or_else(|| cfg.hotkey.clone());
            tray.balloon(crate::i18n::APP_NAME, &crate::i18n::format_key("BalloonHotkeyFailed", &[&display]));
        }
        if !cfg.start_minimized {
            let settings = crate::portal_win::open(host, cfg);
            crate::host_log::line(&format!("portal: opened at startup because start is not minimized hwnd={settings:?}"));
        }
        if first_run {
            let display = crate::hotkey::try_parse(&cfg.hotkey).map(|h| h.display).unwrap_or_else(|| cfg.hotkey.clone());
            tray.balloon(crate::i18n::APP_NAME, &crate::i18n::format_key("StatusLine", &[crate::i18n::APP_NAME, &display]));
            crate::host_log::line("tray: first-run hint");
        }
    }
    let mut audio: Option<AudioIo> = None;
    let mut session_locked = false;
    let mut layouts: std::collections::HashMap<u64, crate::layout::LayoutSnapshot> = std::collections::HashMap::new();
    let started = unix_now();
    let smoke_deadline = smoke.map(|secs| started + secs as f64);
    let synthetic = if smoke.is_some() {
        CreateWindowExW(0, class_overlay.as_ptr(), wide("HalcyonSmokeBar").as_ptr(), WS_POPUP, 0, 0, 320, 48, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null())
    } else {
        std::ptr::null_mut()
    };
    let mut breaker = crate::safety::CrashLoopBreaker::new();
    if tap.attached {
        breaker.record_attach(crate::time::CivilTime::from_unix_seconds(unix_now()));
    }
    crate::wasapi::watch_default_device();
    if smoke.is_some() {
        cfg.hide_when_fullscreen = true;
    }
    {
    let mut host_ctx = HostCtx {
        host,
        tray: &mut tray,
        session: &mut session,
        cfg,
        overlays: &mut overlays,
        tap: &mut tap,
        audio: &mut audio,
        layouts: &mut layouts,
        cycler,
        locked: &mut session_locked,
        taskbar_msg: taskbar_created,
        instance,
        overlay_class: class_overlay.as_ptr(),
        started,
        breaker: &mut breaker,
        synthetic,
    };
    HOST.store(&mut host_ctx as *mut HostCtx<'_> as *mut HostCtx<'static>, Ordering::SeqCst);
    HOST_HWND.store(host as *mut c_void, Ordering::SeqCst);
    crate::portal_win::set_applier(apply_portal_config);
    crate::portal_win::set_updater(run_portal_update);
    let winevent = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, Some(on_foreground), 0, 0, WINEVENT_SKIPOWNPROCESS);
    let mut smoke_phase = 0u8;
    let mut probe: HWND = std::ptr::null_mut();
    let mut msg = MSG { hwnd: std::ptr::null_mut(), message: 0, wParam: 0, lParam: 0, time: 0, pt: POINT { x: 0, y: 0 } };
    let period = pace::next_delay_ms(host_ctx.cfg.fps as u32, 0.0, false).unwrap_or(33);
    let frame_timer = CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
    let _timer_guard = FrameTimerGuard(frame_timer);
    if frame_timer.is_null() {
        FRAME_CLOCK.store(CLOCK_SETTIMER, Ordering::Relaxed);
        crate::host_log::line(&format!("frame clock: settimer period_ms={period} (high-resolution timer unavailable, err={})", GetLastError()));
        SetTimer(host, 1, period, None);
    } else {
        FRAME_CLOCK.store(CLOCK_HIRES, Ordering::Relaxed);
        FRAME_TIMER.store(frame_timer as *mut c_void, Ordering::SeqCst);
        crate::host_log::line(&format!("frame clock: waitable-hires period_ms={period}"));
        schedule_frame(period);
    }
    let timer_count = if frame_timer.is_null() { 0 } else { 1 };
    // SetTimer's WM_TIMER is coalesced onto the 15.6 ms system tick, so a 33 ms
    // period lands near 47 ms and missed ticks push p95 to ~100 ms. The
    // high-resolution waitable timer wakes this thread directly. Animation time
    // is the wall clock, so a late frame still moves the scene by the real gap.
    'messages: loop {
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                break 'messages;
            }
            if crate::portal_win::filter_dialog(&msg) {
                // Scrolling the settings window must not drain the queue
                // until the scene frame is late. A minute of wheel input
                // otherwise pushes p95 out past 200 ms.
                paint_if_frame_due(&mut host_ctx);
                continue;
            }
            if smoke_deadline.is_some_and(|deadline| unix_now() >= deadline) {
                note_quit("smoke deadline");
                PostQuitMessage(0);
            }
            // Display, lock, and power are handled in host_proc. Logging them here as
            // well doubled every event, because the broadcast also reaches the overlay.
            // Dispatch first so a timer that hides the overlay is applied before the
            // smoke check below reads IsWindowVisible.
            if !(msg.message == WM_DPICHANGED && msg.lParam == 0) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            paint_if_frame_due(&mut host_ctx);
        }
        // Advance the smoke script on the frame clock too. It used to ride
        // WM_TIMER, and this loop no longer delivers one unless something posts it.
        if let Some(err) = smoke_step(smoke, started, &mut smoke_phase, &mut probe, host, instance, &host_ctx) {
            return Err(err);
        }
        if smoke_deadline.is_some_and(|deadline| unix_now() >= deadline) {
            note_quit("smoke deadline");
            PostQuitMessage(0);
            continue;
        }
        let wake = MsgWaitForMultipleObjects(timer_count, &frame_timer, 0, 500, QS_ALLINPUT);
        // 0 is the timer. 0x102 is the timeout: the one-shot was not re-armed or
        // its due time was stale, so paint and arm again instead of sleeping on.
        if timer_count == 1 && (wake == WAIT_OBJECT_0 || wake == 0x102) {
            on_timer(&mut host_ctx);
        } else if wake == 0xFFFF_FFFF {
            schedule_frame(period);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    if winevent != 0 {
        UnhookWinEvent(winevent);
    }
    HOST_HWND.store(std::ptr::null_mut(), Ordering::SeqCst);
    HOST.store(std::ptr::null_mut(), Ordering::SeqCst);
    if smoke.is_some() && smoke_phase < 5 {
        return Err(format!("smoke: ended in phase {smoke_phase} before close"));
    }
    if !probe.is_null() {
        DestroyWindow(probe);
    }
    if !synthetic.is_null() {
        DestroyWindow(synthetic);
    }
    }
    let _ = WTSUnRegisterSessionNotification(host);
    let reason = quit_reason();
    let reason = if reason.is_empty() { "WM_QUIT with no local reason".to_string() } else { reason };
    crate::host_log::line(&format!("message loop ended: {reason}"));
    session.exit();
    tap.signal_restore();
    drop(tray);
    drop(audio);
    drop(tap);
    overlays.clear();
    Ok(())
}

fn try_self_update(cfg: &AppConfig) {
    if cfg.update_feed_url.is_empty() {
        return;
    }
    let Ok(feed) = crate::updater_win::download(&cfg.update_feed_url) else { return };
    let Ok(text) = String::from_utf8(feed) else { return };
    let Ok(info) = crate::updater::parse_latest_json(&text) else { return };
    let Some(current) = crate::updater::SemVer::parse(crate::VERSION) else { return };
    if crate::updater::decide_install(false, &current, &info, None) != crate::updater::InstallDecision::InstallRustBinary {
        return;
    }
    let Some(sha) = info.sha256.clone() else { return };
    let Ok(bytes) = crate::updater_win::download(&info.setup_url) else { return };
    let dir = crate::config::local_config_path().parent().unwrap_or(std::path::Path::new(".")).to_path_buf();
    let _ = crate::updater::commit_download(&dir, &info.setup_name, &bytes, &sha);
}

fn tap_dll_path() -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
    if n > 0 {
        let exe = String::from_utf16_lossy(&buf[..n as usize]);
        if let Some(dir) = std::path::Path::new(&exe).parent() {
            let beside = dir.join("TaskbarTap.dll");
            if beside.exists() {
                return beside.to_string_lossy().into_owned();
            }
        }
    }
    crate::config::local_config_path().parent().unwrap_or(std::path::Path::new(".")).join("TaskbarTap.dll").to_string_lossy().into_owned()
}

unsafe fn register(class: &[u16], instance: windows_sys::Win32::Foundation::HINSTANCE, proc: windows_sys::Win32::UI::WindowsAndMessaging::WNDPROC) -> Result<(), String> {
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: proc,
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    if RegisterClassExW(&wc) == 0 && GetLastError() != 1410 {
        return Err("RegisterClassExW failed".into());
    }
    Ok(())
}

struct HostCtx<'a> {
    host: HWND,
    tray: &'a mut TrayIcon,
    session: &'a mut ShellSession,
    cfg: &'a mut AppConfig,
    overlays: &'a mut Vec<Overlay>,
    tap: &'a mut TapSession,
    audio: &'a mut Option<AudioIo>,
    layouts: &'a mut std::collections::HashMap<u64, crate::layout::LayoutSnapshot>,
    cycler: &'a mut SeasonCycler,
    locked: &'a mut bool,
    taskbar_msg: u32,
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    overlay_class: *const u16,
    started: f64,
    breaker: &'a mut crate::safety::CrashLoopBreaker,
    synthetic: HWND,
}

static HOST: AtomicPtr<HostCtx<'static>> = AtomicPtr::new(std::ptr::null_mut());
static HOST_HWND: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static TASK_VIEW_HOLD: AtomicBool = AtomicBool::new(false);
static OVERLAY_RECT_LOGGED: AtomicBool = AtomicBool::new(false);
static FRAME_TIMER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static FRAME_CLOCK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const CLOCK_HIRES: u8 = 1;
const CLOCK_SETTIMER: u8 = 2;
static QUIT_REASON: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn note_quit(reason: &str) {
    let mut slot = QUIT_REASON.lock().unwrap_or_else(|p| p.into_inner());
    if !slot.is_empty() {
        return;
    }
    *slot = reason.to_string();
    drop(slot);
    crate::host_log::line(&format!("quit: {reason}"));
}

fn quit_reason() -> String {
    QUIT_REASON.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;

#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(min: u32, max: u32, module: isize, proc: Option<unsafe extern "system" fn(isize, u32, HWND, i32, i32, u32, u32)>, pid: u32, tid: u32, flags: u32) -> isize;
    fn UnhookWinEvent(hook: isize) -> i32;
}

unsafe extern "system" fn on_foreground(hook: isize, event: u32, hwnd: HWND, id_object: i32, id_child: i32, tid: u32, time_ms: u32) {
    let _ = (hook, id_object, id_child, tid, time_ms);
    if event != EVENT_SYSTEM_FOREGROUND || hwnd.is_null() {
        return;
    }
    if !crate::host_logic::is_task_view_class(&window_class(hwnd)) {
        return;
    }
    let host = HOST_HWND.load(Ordering::SeqCst) as HWND;
    if !host.is_null() {
        // Wake the paint loop now. Waiting for the calm timer leaves the scene
        // under the blur for a whole tick after Win+Tab opens.
        PostMessageW(host, 0x0113, 1, 0);
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        note_quit("WM_DESTROY on the host window");
        PostQuitMessage(0);
        return 0;
    }
    if msg == 0x0011 {
        // WM_QUERYENDSESSION: allow logoff and shut down.
        return 1;
    }
    if msg == 0x0016 {
        note_quit(&format!("WM_ENDSESSION wparam={wparam}"));
        let ctx = HOST.load(Ordering::SeqCst);
        if !ctx.is_null() {
            (*ctx).tap.signal_restore();
            (*ctx).session.exit();
        }
        PostQuitMessage(0);
        return 0;
    }
    let ctx = HOST.load(Ordering::SeqCst);
    if ctx.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_CLOSE {
        let sender = foreground_label();
        note_quit(&format!("WM_CLOSE foreground={sender}"));
        crate::host_log::line("tap restore on close");
        (*ctx).tap.signal_restore();
        (*ctx).session.exit();
        DestroyWindow(hwnd);
        return 0;
    }
    if msg == WM_DISPLAYCHANGE || msg == WM_DPICHANGED {
        if msg == WM_DPICHANGED && lparam != 0 {
            let dpi = (wparam & 0xffff) as u32;
            let suggested = &*(lparam as *const RECT);
            let w = suggested.right - suggested.left;
            let h = suggested.bottom - suggested.top;
            crate::host_log::line(&format!("dpi change: dpi={dpi} suggested={},{} {w}x{h}", suggested.left, suggested.top));
            SetWindowPos(hwnd, std::ptr::null_mut(), suggested.left, suggested.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        } else {
            crate::host_log::line("display or dpi change");
        }
        invalidate_overlays((*ctx).overlays);
        return 0;
    }
    if msg == WM_WTSSESSION_CHANGE {
        if wparam == WTS_SESSION_LOCK {
            *(*ctx).locked = true;
            crate::host_log::line("session lock");
        } else if wparam == WTS_SESSION_UNLOCK {
            *(*ctx).locked = false;
            crate::host_log::line("session unlock");
            invalidate_overlays((*ctx).overlays);
        }
        return 0;
    }
    if msg == WM_POWERBROADCAST && (wparam == PBT_APMRESUMEAUTOMATIC || wparam == PBT_APMRESUMESUSPEND) {
        crate::host_log::line("resume");
        *(*ctx).locked = false;
        invalidate_overlays((*ctx).overlays);
        return 0;
    }
    if msg == 0x001A {
        note_client_animation();
    }
    match crate::host_logic::route_host_message(msg, tray_win::CALLBACK, (*ctx).taskbar_msg) {
        crate::host_logic::HostRoute::Tray => {
            on_tray(&mut *ctx, lparam);
            0
        }
        crate::host_logic::HostRoute::TaskbarCreated => {
            on_taskbar_created(&mut *ctx);
            0
        }
        crate::host_logic::HostRoute::Timer => {
            on_timer(&mut *ctx);
            0
        }
        crate::host_logic::HostRoute::Hotkey => {
            on_hotkey(&mut *ctx);
            0
        }
        crate::host_logic::HostRoute::Other => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn on_hotkey(ctx: &mut HostCtx<'_>) {
    let effect = ctx.session.toggle_hotkey();
    let applied = ctx.session.gate.tap_applied;
    let now = unix_now();
    match effect {
        HotkeyEffect::HiddenRestore => {
            // Keep painting through a short fade, then restore the stock bar.
            ctx.session.gate.overlay_visible = true;
            begin_reveal(current_reveal(now), 0.0, true, true);
            invalidate_overlays(ctx.overlays);
        }
        HotkeyEffect::Shown => {
            begin_reveal(current_reveal(now), 1.0, false, false);
            if applied {
                ctx.tap.signal_apply();
            }
            invalidate_overlays(ctx.overlays);
        }
        HotkeyEffect::Hidden => {
            ctx.session.gate.overlay_visible = true;
            begin_reveal(current_reveal(now), 0.0, true, false);
            invalidate_overlays(ctx.overlays);
        }
        HotkeyEffect::Debounced => {}
    }
}

const REVEAL_SECS: f64 = 0.28;

fn reveal_secs() -> f64 {
    if crate::scene::reduced_motion() { 0.0 } else { REVEAL_SECS }
}

struct Reveal {
    from: f32,
    to: f32,
    started: f64,
    hide: bool,
    restore: bool,
}

fn reveal_slot() -> std::sync::MutexGuard<'static, Reveal> {
    use std::sync::Mutex;
    static REVEAL: Mutex<Reveal> = Mutex::new(Reveal { from: 1.0, to: 1.0, started: 0.0, hide: false, restore: false });
    REVEAL.lock().unwrap_or_else(|p| p.into_inner())
}

fn current_reveal(now: f64) -> f32 {
    let r = reveal_slot();
    let secs = reveal_secs();
    if secs <= 0.0 {
        return r.to;
    }
    let t = ((now - r.started) / secs).clamp(0.0, 1.0) as f32;
    let e = if t >= 1.0 { 1.0 } else { t * t * (3.0 - 2.0 * t) };
    (r.from + (r.to - r.from) * e).clamp(0.0, 1.0)
}

fn begin_reveal(from: f32, to: f32, hide: bool, restore: bool) {
    let mut r = reveal_slot();
    r.from = from.clamp(0.0, 1.0);
    r.to = to.clamp(0.0, 1.0);
    r.started = unix_now();
    r.hide = hide;
    r.restore = restore;
}

fn finish_reveal(ctx: &mut HostCtx<'_>) {
    let now = unix_now();
    let mut r = reveal_slot();
    let secs = reveal_secs();
    if !r.hide || (secs > 0.0 && now - r.started < secs) {
        return;
    }
    r.hide = false;
    r.from = 0.0;
    r.to = 0.0;
    let restore = r.restore;
    r.restore = false;
    drop(r);
    ctx.session.gate.overlay_visible = false;
    if restore {
        ctx.tap.signal_restore();
    }
}

unsafe fn on_taskbar_created(ctx: &mut HostCtx<'_>) {
    crate::host_log::line("TaskbarCreated");
    ctx.overlays.retain(|o| IsWindow(o.hwnd) != 0);
    invalidate_overlays(ctx.overlays);
    ctx.tray.reset();
    let again = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
    let mut new_pid = 0u32;
    if !again.is_null() {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(again, &mut new_pid);
    }
    if new_pid != 0 && ctx.session.explorer_pid != Some(new_pid) {
        let now = crate::time::CivilTime::from_unix_seconds(unix_now());
        if ctx.breaker.on_explorer_exited(now) {
            crate::host_log::line("tap left off after two quick explorer exits");
        } else if ctx.breaker.allows_attach() {
            crate::host_log::line(&format!("explorer pid {new_pid}, reattaching tap"));
            let path = tap_dll_path();
            *ctx.tap = TapSession::attach(new_pid, &path);
            if ctx.tap.attached {
                ctx.session.note_attached(new_pid);
                ctx.breaker.record_attach(now);
            }
        }
    }
}

unsafe fn on_tray(ctx: &mut HostCtx<'_>, lparam: LPARAM) {
    let Some(id) = ctx.tray.on_callback(lparam, ctx.cfg) else { return };
    if id == "refresh" {
        crate::host_log::line("tray: refresh");
        return;
    }
    if crate::portal_catalog::apply_action(ctx.cfg, &id) {
        ctx.cfg.retire_audio_engine();
        if config::save_path(&config::local_config_path(), ctx.cfg).is_err() {
            crate::host_log::line(&format!("tray: {id} save failed"));
        } else {
            crate::host_log::line(&format!("tray: {id}"));
        }
        ctx.tray.set_tip(ctx.cfg);
        invalidate_overlays(ctx.overlays);
        return;
    }
    match id.as_str() {
        "open" => {
            let hwnd = crate::portal_win::open(ctx.host, &*ctx.cfg);
            if !hwnd.is_null() {
                windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
            }
        }
        "update" => try_self_update(&*ctx.cfg),
        "exit" => {
            note_quit("tray menu exit");
            ctx.session.exit();
            ctx.tap.signal_restore();
            PostQuitMessage(0);
        }
        "reload" => {
            let g0 = gui_objects(0);
            let u0 = gui_objects(1);
            let (fresh, err) = config::load_path(&config::local_config_path());
            if err.is_none() {
                *ctx.cfg = fresh;
                ctx.cfg.retire_audio_engine();
                i18n::set(&ctx.cfg.language);
                crate::portal_win::adopt(ctx.cfg);
                ctx.tray.set_tip(ctx.cfg);
                invalidate_overlays(ctx.overlays);
                let g1 = gui_objects(0);
                let u1 = gui_objects(1);
                crate::host_log::line(&format!("config reloaded gdi {g0}->{g1} user {u0}->{u1}"));
            } else {
                crate::host_log::line(&format!("config reload failed {err:?}"));
            }
        }
        _ => {}
    }
}

unsafe fn on_timer(ctx: &mut HostCtx<'_>) {
    if crate::portal_win::take_deferred_trim() {
        crate::portal_win::release_working_set();
    }
    let started = unix_now();
    ctx.tap.poll_signals();
    if !tray_win::MENU_OPEN.load(Ordering::SeqCst) {
        if let Some(line) = ctx.tray.ensure(ctx.cfg) {
            crate::host_log::line(&line);
        }
    }
    if crate::wasapi::take_device_change() {
        crate::host_log::line("audio device changed");
        *ctx.audio = None;
    }
    let volume = ctx.cfg.sound_master_volume;
    let visible = ctx.session.gate.overlay_visible;
    if volume > 0 && ctx.audio.is_none() && visible {
        *ctx.audio = Some(AudioIo::open_loopback_and_render());
    }
    if !visible {
        *ctx.audio = None;
    }
    finish_reveal(ctx);
    if ctx.cfg.enable_audio {
        static LEVEL_TICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if LEVEL_TICK.fetch_add(1, Ordering::Relaxed) % 4 == 0 {
            let level = match ctx.audio.as_mut() {
                Some(audio) => audio.pump_rms(),
                None => 0.0,
            };
            crate::wasapi::note_audio_level(level);
        }
    } else {
        crate::wasapi::note_audio_level(0.0);
    }
    let delay = paint(
        ctx.cfg,
        ctx.session,
        ctx.overlays,
        ctx.cycler,
        ctx.instance,
        ctx.overlay_class,
        ctx.started,
        ctx.layouts,
        *ctx.locked,
        ctx.synthetic,
        ctx.tap.attached,
    );
    let spent_ms = ((unix_now() - started) * 1000.0).max(0.0) as f32;
    note_render_cost(spent_ms);
    if FRAME_TIMER.load(Ordering::SeqCst).is_null() {
        SetTimer(ctx.host, 1, pace::wait_after_frame_ms(delay, spent_ms.round() as u32), None);
    } else {
        schedule_frame(delay);
    }
}

/// Overlay windows share no quit. Destroying one monitor must not re-enter the
/// host proc or post quit, and must not run Drop on the window itself.
unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DPICHANGED {
        let ctx = HOST.load(Ordering::SeqCst);
        if !ctx.is_null() {
            invalidate_overlays((*ctx).overlays);
        }
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn install_panic_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        crate::host_log::line(&format!("panic: {info}"));
        previous(info);
    }));
}

#[cfg(test)]
mod dib_tests {
    use super::Dib;

    #[test]
    fn ensure_and_drop_do_not_recurse() {
        unsafe {
            let mut dib = Dib::empty();
            dib.destroy();
            assert!(dib.ensure(64, 32), "CreateDIBSection");
            assert!(dib.ensure(64, 32));
            assert!(dib.ensure(80, 32));
            dib.destroy();
        }
    }
}

fn paint(cfg: &AppConfig, session: &ShellSession, overlays: &mut Vec<Overlay>, cycler: &mut SeasonCycler, instance: windows_sys::Win32::Foundation::HINSTANCE, overlay_class: *const u16, started: f64, layouts: &mut std::collections::HashMap<u64, crate::layout::LayoutSnapshot>, locked: bool, synthetic: HWND, fused: bool) -> u32 {
    note_frame_pace(unix_now());
    let mut bars = Vec::new();
    unsafe {
        let mut prev: HWND = std::ptr::null_mut();
        let primary = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
        if !primary.is_null() {
            bars.push(primary);
        }
        if bars.is_empty() && !synthetic.is_null() {
            bars.push(synthetic);
        }
        if cfg.show_on_all_monitors {
            loop {
                let next = FindWindowExW(std::ptr::null_mut(), prev, wide("Shell_SecondaryTrayWnd").as_ptr(), std::ptr::null());
                if next.is_null() {
                    break;
                }
                bars.push(next);
                prev = next;
            }
        }
    }
    let mut kept: Vec<HWND> = Vec::new();
    for o in overlays.iter() {
        let bar = o.id as HWND;
        if !bars.contains(&bar) && unsafe { IsWindow(bar) } != 0 {
            kept.push(bar);
        }
    }
    bars.extend(kept);
    let ids: Vec<u64> = bars.iter().map(|h| *h as u64).collect();
    overlays.retain(|o| ids.contains(&o.id));
    let snap = unsafe { foreground_snap(&bars) };
    let primary = bars.first().copied().unwrap_or(std::ptr::null_mut());
    let taskbar_visible = !primary.is_null() && unsafe { IsWindowVisible(primary) } != 0;
    let taskbar_cloaked = window_cloaked(primary);
    let bar_rect = if primary.is_null() { Rect::empty() } else { window_rect(primary) };
    let raise = crate::host_logic::raise_scene_over_task_view(snap.hold_band, snap.alt_held);
    if snap.hold_band && !TASK_VIEW_HOLD.swap(true, Ordering::Relaxed) {
        crate::host_log::line(&format!(
            "task view: class={} frame={},{} {}x{} monitor={},{} {}x{} taskbar={},{} {}x{} alt={} taskbar_visible={} cloaked={}; {}",
            snap.frame_class,
            snap.frame.x,
            snap.frame.y,
            snap.frame.w,
            snap.frame.h,
            snap.monitor.x,
            snap.monitor.y,
            snap.monitor.w,
            snap.monitor.h,
            bar_rect.x,
            bar_rect.y,
            bar_rect.w,
            bar_rect.h,
            snap.alt_held as u8,
            taskbar_visible as u8,
            taskbar_cloaked as u8,
            if raise { "raising the scene over the frame" } else { "keeping the scene under the taskbar" }
        ));
    } else if !snap.hold_band && TASK_VIEW_HOLD.swap(false, Ordering::Relaxed) {
        crate::host_log::line("task view: released the z-order hold");
    }
    let fullscreen = cfg.hide_when_fullscreen && snap.hide;
    let reveal = current_reveal(unix_now());
    let fading = reveal_slot().hide && reveal > 0.01;
    let paused = PowerFlags { overlay_visible: session.gate.overlay_visible, locked, fullscreen }.paused() && !fading;
    if paused {
        for o in overlays.iter_mut() {
            o.diorama.release_static();
            o.shown = crate::host_logic::shown_after_pause();
            unsafe {
                ShowWindow(o.hwnd, 0);
                if !o.back.is_null() {
                    ShowWindow(o.back, 0);
                }
            }
        }
        return 250;
    }
    let now = CivilTime::from_unix_seconds(unix_now());
    let season = cycler.current(now, &cfg.season, cfg.season_cycle_minutes, seasons::FALLBACK_LATITUDE);
    let preview = cfg.effective_weather(None);
    let mood = scene::compose(ComposeInput { cfg, local: now, hour_override: None, live: None, season, weather_preview: preview });
    let mood = scene::crossfade(mood, unix_now());
    let region = regions::resolve(&cfg.region_mode, &cfg.weather_city, None, 0.0, 0.0, false);
    let t = unix_now() - started;
    let mut motion = 0.0f32;
    for hwnd in bars {
        let rect = window_rect(hwnd);
        match crate::host_logic::bar_visibility(rect.w, rect.h) {
            crate::host_logic::BarVisibility::Skip => continue,
            crate::host_logic::BarVisibility::AutoHidden => {
                if let Some(slot) = overlays.iter_mut().find(|o| o.id == hwnd as u64) {
                    slot.shown = false;
                    unsafe {
                        ShowWindow(slot.hwnd, 0);
                        if !slot.back.is_null() {
                            ShowWindow(slot.back, 0);
                        }
                    }
                }
                continue;
            }
            crate::host_logic::BarVisibility::Shown => {}
        }
        let id = hwnd as u64;
        if !overlays.iter().any(|o| o.id == id) {
            let created = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                    overlay_class,
                    wide("Halcyon").as_ptr(),
                    WS_POPUP,
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    instance,
                    std::ptr::null(),
                )
            };
            if !created.is_null() {
                overlays.push(Overlay {
                    id,
                    hwnd: created,
                    dib: Dib::empty(),
                    diorama: Diorama::new(),
                    last_hash: 0,
                    last_place: Rect::empty(),
                    last_probe_ms: None,
                    shown: false,
                    cutouts: Vec::new(),
                    back: std::ptr::null_mut(),
                    z_tick: 0,
                    painted_bucket: -1,
                    last_alpha: 255,
                });
            }
        }
        let Some(slot) = overlays.iter_mut().find(|o| o.id == id) else { continue };
        let now_ms = (unix_now() * 1000.0) as u64;
        let bounds_changed = layouts.get(&id).map(|p| bounds_shifted(p.bounds, rect)).unwrap_or(true);
        // UIA FindAll walks Explorer. The C# probe does this about every 400 ms,
        // on a background thread, not on every paint.
        if let Some(snap) = take_probe(hwnd) {
            layouts.insert(id, snap);
        }
        // The icon walk takes 60–100 ms. Running it on this thread made one
        // frame a second exceed 50 ms (slow50 ≈ 60). The paint only collects
        // a result the background thread already finished.
        if pace::probe_due(now_ms, slot.last_probe_ms, bounds_changed) {
            let previous = layouts.get(&id).cloned();
            kick_probe(hwnd, previous);
            slot.last_probe_ms = Some(now_ms);
        }
        let mut cutouts = std::mem::take(&mut slot.cutouts);
        if let Some(s) = layouts.get(&id) {
            cutouts.clear();
            cutouts.extend_from_slice(&s.items);
        } else {
            cutouts.clear();
        }
        let vertical = rect.h > rect.w;
        let (pw, ph) = if vertical { (rect.h as u32, rect.w as u32) } else { (rect.w as u32, rect.h as u32) };
        let bar = if vertical { Rect::new(0, 0, rect.h, rect.w) } else { rect };
        let cuts: &[Rect] = if vertical { &[] } else { &cutouts };
        let place_changed = slot.last_place != rect;
        if OVERLAY_RECT_LOGGED.compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            crate::host_log::line(&format!("overlay: taskbar={},{} {}x{} window_dpi={dpi}", rect.x, rect.y, rect.w, rect.h));
        }
        // C# redraws every timer tick at Fps. The skyline buffer is still rebuilt
        // only when static_key changes; clouds, the train and the stars move.
        // Fused: the scene stays continuous behind icons (C# does not punch).
        // Task View raises that same full-width picture, because Windows has
        // taken the real taskbar off the strip. Alt+Tab does not raise.
        let behind = fused || raise;
        slot.diorama.present_behind_icons = behind;
        slot.diorama.render(cfg, &mood, region.id, t, pw, ph, cuts, bar);
        slot.painted_bucket = crate::host_logic::frame_bucket(t, false);
        slot.cutouts = cutouts;
        motion = motion.max(pace::motion_of(mood.rain_amt, mood.snow_amt, mood.is_storm, cfg.show_train, cfg.show_airplane, cfg.show_ambient_details, cfg.show_cyclist));
        let hash = fnv_pixels(slot.diorama.pixels());
        slot.z_tick = slot.z_tick.wrapping_add(1);
        let show = crate::host_logic::needs_show(slot.shown, place_changed);
        let reassert = crate::host_logic::needs_z_order(place_changed || show, slot.z_tick, snap.hold_band);
        let alpha = (reveal.clamp(0.0, 1.0) * 255.0).round() as u8;
        if pace::present_due(hash != slot.last_hash || alpha != slot.last_alpha, show) {
            unsafe {
                if slot.dib.ensure(rect.w, rect.h) {
                    copy_scene(slot.dib.bits, slot.diorama.pixels(), rect.w, rect.h);
                    present_layered(slot.hwnd, slot.dib.mem, rect, alpha);
                    slot.last_hash = hash;
                    slot.last_alpha = alpha;
                }
            }
        }
        if behind {
            if !slot.back.is_null() {
                unsafe { ShowWindow(slot.back, 0) };
            }
        } else if cfg.block_wallpaper && (slot.back.is_null() || place_changed) {
            unsafe { ensure_backdrop(slot, instance, overlay_class, rect) };
        }
        if reassert {
            unsafe { place_under_taskbar(slot.hwnd, slot.back, hwnd, snap.hold_band, raise) };
            slot.shown = true;
            slot.last_place = rect;
        }
    }
    let delay = pace::next_delay_ms(cfg.fps as u32, motion, false).unwrap_or(33);
    crate::host_logic::z_order_delay_ms(delay, snap.hold_band)
}

fn copy_scene(dst: *mut u8, src: &[u8], w: i32, h: i32) {
    if dst.is_null() || w <= 0 || h <= 0 {
        return;
    }
    let w = w as usize;
    let h = h as usize;
    if h > w && src.len() >= h * w * 4 {
        for y in 0..h {
            for x in 0..w {
                let si = (x * h + y) * 4;
                let di = (y * w + x) * 4;
                unsafe { std::ptr::copy_nonoverlapping(src[si..].as_ptr(), dst.add(di), 4) };
            }
        }
    } else if src.len() >= w * h * 4 {
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), dst, w * h * 4) };
    }
}

fn present_layered(hwnd: HWND, mem: windows_sys::Win32::Graphics::Gdi::HDC, rect: Rect, alpha: u8) {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dst = POINT { x: rect.x, y: rect.y };
        let size = windows_sys::Win32::Foundation::SIZE { cx: rect.w, cy: rect.h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA };
        UpdateLayeredWindow(hwnd, screen, &dst, &size, mem, &src, 0, &blend, ULW_ALPHA);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

unsafe fn ensure_backdrop(slot: &mut Overlay, instance: windows_sys::Win32::Foundation::HINSTANCE, class: *const u16, rect: Rect) {
    if slot.back.is_null() {
        slot.back = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            class,
            wide("HalcyonBackdrop").as_ptr(),
            WS_POPUP,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
    }
    if slot.back.is_null() {
        return;
    }
    let mut dib = Dib::empty();
    if dib.ensure(rect.w, rect.h) && !dib.bits.is_null() {
        let n = (rect.w as usize) * (rect.h as usize);
        for i in 0..n {
            let p = dib.bits.add(i * 4);
            *p = 18;
            *p.add(1) = 16;
            *p.add(2) = 12;
            *p.add(3) = 255;
        }
        present_layered(slot.back, dib.mem, rect, 255);
    }
    dib.destroy();
}

fn hwnd_topmost() -> HWND {
    -1isize as HWND
}

fn ensure_topmost_style(hwnd: HWND) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if ex & (WS_EX_TOPMOST as isize) == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_TOPMOST as isize));
        }
    }
}

/// Sit directly under `Shell_TrayWnd` inside the topmost band, unless that
/// window is cloaked. Task View hides the real taskbar and paints the blur
/// itself; a scene tucked under the cloaked hwnd is not in the picture.
/// `raise` puts the scene at the top of the topmost band, on the taskbar
/// rectangle, and does not move `Shell_TrayWnd`.
unsafe fn place_under_taskbar(overlay: HWND, back: HWND, taskbar: HWND, hold_band: bool, raise: bool) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW;
    let quiet = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    ensure_topmost_style(overlay);
    let _ = (hold_band, quiet);
    if raise {
        SetWindowPos(overlay, hwnd_topmost(), 0, 0, 0, 0, flags);
    } else if !taskbar.is_null() {
        SetWindowPos(overlay, taskbar, 0, 0, 0, 0, flags);
    }
    if !back.is_null() {
        ensure_topmost_style(back);
        SetWindowPos(back, overlay, 0, 0, 0, 0, flags);
    }
}

struct ForegroundSnap {
    hide: bool,
    hold_band: bool,
    alt_held: bool,
    frame_class: String,
    frame: Rect,
    monitor: Rect,
}

static SMOKE_PROBE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(hwnd: HWND, attribute: u32, value: *mut c_void, size: u32) -> i32;
}

fn window_cloaked(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let mut cloaked = 0u32;
    let hr = unsafe { DwmGetWindowAttribute(hwnd, 14, &mut cloaked as *mut u32 as *mut c_void, 4) };
    hr == 0 && cloaked != 0
}

fn probe_covers_screen(probe: HWND) -> bool {
    if probe.is_null() || unsafe { IsWindowVisible(probe) } == 0 {
        return false;
    }
    let rect = window_rect(probe);
    let cx = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
    let cy = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
    crate::host_logic::covers_monitor(rect.x, rect.y, rect.w, rect.h, 0, 0, cx, cy)
}

struct TaskViewSearch {
    mon_w: i32,
    mon_h: i32,
    found: bool,
    area: i32,
    class: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

unsafe extern "system" fn enum_task_view(hwnd: HWND, param: isize) -> i32 {
    let search = &mut *(param as *mut TaskViewSearch);
    if IsWindowVisible(hwnd) == 0 || window_cloaked(hwnd) {
        return 1;
    }
    let class = window_class(hwnd);
    let rect = window_rect(hwnd);
    if crate::host_logic::hold_taskbar_band(&class, rect.w, rect.h, search.mon_w, search.mon_h) {
        let area = rect.w.saturating_mul(rect.h);
        if !search.found || area > search.area {
            search.found = true;
            search.area = area;
            search.class = class;
            search.x = rect.x;
            search.y = rect.y;
            search.w = rect.w;
            search.h = rect.h;
        }
    }
    1
}

fn alt_held() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    unsafe { GetAsyncKeyState(0x12) < 0 }
}

fn with_task_view(mut snap: ForegroundSnap) -> ForegroundSnap {
    let hit = task_view_state(snap.monitor);
    if hit.found {
        snap.hold_band = true;
        snap.frame_class = hit.class;
        snap.frame = Rect::new(hit.x, hit.y, hit.w, hit.h);
    }
    snap.alt_held = alt_held();
    snap
}

fn task_view_state(mon: Rect) -> TaskViewSearch {
    let mut search = TaskViewSearch {
        mon_w: mon.w.max(1),
        mon_h: mon.h.max(1),
        found: false,
        area: 0,
        class: String::new(),
        x: 0,
        y: 0,
        w: 0,
        h: 0,
    };
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::EnumWindows(Some(enum_task_view), &mut search as *mut TaskViewSearch as isize);
    }
    search
}

unsafe fn foreground_snap(bars: &[HWND]) -> ForegroundSnap {
    let screen = Rect::new(0, 0, unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1), unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1));
    let none = ForegroundSnap {
        hide: false,
        hold_band: false,
        alt_held: false,
        frame_class: String::new(),
        frame: Rect::empty(),
        monitor: screen,
    };
    if crate::host_logic::hide_for_covering_probe(true, probe_covers_screen(SMOKE_PROBE.load(Ordering::SeqCst) as HWND)) {
        return ForegroundSnap { hide: true, ..none };
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> HWND;
        fn MonitorFromRect(rc: *const RECT, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }
    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        monitor: RECT,
        work: RECT,
        flags: u32,
    }
    let fg = GetForegroundWindow();
    if fg.is_null() {
        return with_task_view(none);
    }
    let fg_rect = window_rect(fg);
    let class = window_class(fg);
    let Some(bar) = bars.first().copied() else { return with_task_view(none) };
    let bar_rect = window_rect(bar);
    let rc = RECT { left: bar_rect.x, top: bar_rect.y, right: bar_rect.x + bar_rect.w, bottom: bar_rect.y + bar_rect.h };
    let monitor = MonitorFromRect(&rc, 2);
    let mut info = MonitorInfo { cb_size: std::mem::size_of::<MonitorInfo>() as u32, monitor: RECT { left: 0, top: 0, right: 0, bottom: 0 }, work: RECT { left: 0, top: 0, right: 0, bottom: 0 }, flags: 0 };
    if monitor == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
        return with_task_view(none);
    }
    let mon = info.monitor;
    let mon_w = mon.right - mon.left;
    let mon_h = mon.bottom - mon.top;
    let covers = crate::host_logic::covers_monitor(fg_rect.x, fg_rect.y, fg_rect.w, fg_rect.h, mon.left, mon.top, mon_w, mon_h);
    let mut fg_pid = 0u32;
    let mut bar_pid = 0u32;
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(fg, &mut fg_pid);
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(bar, &mut bar_pid);
    let self_pid = windows_sys::Win32::System::Threading::GetCurrentProcessId();
    // The smoke probe is our process, but it stands in for Edge F11.
    let probe = class == "HalcyonFullscreenProbe";
    let shell = crate::host_logic::is_shell_process(&process_exe(fg_pid)) || (!probe && (fg_pid == self_pid || (bar_pid != 0 && fg_pid == bar_pid)));
    let hit = task_view_state(Rect::new(mon.left, mon.top, mon_w, mon_h));
    let open = hit.found || crate::host_logic::hold_taskbar_band(&class, fg_rect.w, fg_rect.h, mon_w, mon_h);
    let (frame_class, frame) = if hit.found {
        (hit.class, Rect::new(hit.x, hit.y, hit.w, hit.h))
    } else if open {
        (class.clone(), fg_rect)
    } else {
        (String::new(), Rect::empty())
    };
    ForegroundSnap {
        hide: crate::host_logic::hide_for_fullscreen(covers, shell, &class),
        hold_band: open,
        alt_held: alt_held(),
        frame_class,
        frame,
        monitor: Rect::new(mon.left, mon.top, mon_w, mon_h),
    }
}

fn foreground_label() -> String {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> HWND;
    }
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() {
        "none".into()
    } else {
        let class = window_class(fg);
        if class.is_empty() { format!("{fg:?}") } else { class }
    }
}

fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

fn process_exe(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let handle = OpenProcess(0x1000, 0, pid);
        if handle.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 260];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(handle);
        if ok == 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..n as usize])
        }
    }
}

fn create_fullscreen_probe(instance: windows_sys::Win32::Foundation::HINSTANCE) -> HWND {
    unsafe {
        let class = wide("HalcyonFullscreenProbe");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(overlay_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        if RegisterClassExW(&wc) == 0 && GetLastError() != 1410 {
            return std::ptr::null_mut();
        }
        let cx = GetSystemMetrics(SM_CXSCREEN).max(1);
        let cy = GetSystemMetrics(SM_CYSCREEN).max(1);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("HalcyonFullscreenProbe").as_ptr(),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            cx,
            cy,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        ShowWindow(hwnd, 5);
        hwnd
    }
}

fn window_rect(hwnd: HWND) -> Rect {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe {
        if GetWindowRect(hwnd, &mut r) == 0 {
            return Rect::empty();
        }
    }
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn fnv_pixels(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x100000001b3);
        i += 16;
    }
    h ^ bytes.len() as u64
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn frame_clock_label() -> &'static str {
    match FRAME_CLOCK.load(Ordering::Relaxed) {
        CLOCK_HIRES => "waitable-hires",
        CLOCK_SETTIMER => "settimer",
        _ => "unset",
    }
}

fn paint_if_frame_due(ctx: &mut HostCtx<'_>) {
    let timer = FRAME_TIMER.load(Ordering::SeqCst);
    if timer.is_null() {
        return;
    }
    // Auto-reset timer: a zero wait consumes the signal, and on_timer arms the next one.
    if unsafe { WaitForSingleObject(timer, 0) } == WAIT_OBJECT_0 {
        unsafe { on_timer(ctx) };
    }
}

fn schedule_frame(period_ms: u32) {
    // The high-resolution timer only honors a relative (negative) due time.
    // The deadline stays on the performance counter. The armed delay is clamped
    // to two periods so a stale deadline cannot sleep for seconds.
    let now = qpc_100ns();
    let period = (period_ms.max(8) as i64) * 10_000;
    let previous = NEXT_FIRE.load(Ordering::SeqCst);
    let due = pace::next_deadline_100ns(previous, now, period);
    NEXT_FIRE.store(due, Ordering::SeqCst);
    let remain = pace::relative_wait_100ns(due, qpc_100ns(), period);
    LAST_WAIT_100NS.store(remain, Ordering::Relaxed);
    arm_relative(remain);
}

fn qpc_100ns() -> i64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryPerformanceCounter(count: *mut i64) -> i32;
        fn QueryPerformanceFrequency(freq: *mut i64) -> i32;
    }
    static FREQ: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    let mut freq = FREQ.load(Ordering::Relaxed);
    if freq <= 0 {
        let mut raw = 0i64;
        unsafe { QueryPerformanceFrequency(&mut raw) };
        freq = raw.max(1);
        FREQ.store(freq, Ordering::Relaxed);
    }
    let mut now = 0i64;
    unsafe { QueryPerformanceCounter(&mut now) };
    pace::qpc_to_100ns(now, freq)
}

fn arm_relative(hundred_ns: i64) {
    let timer = FRAME_TIMER.load(Ordering::SeqCst);
    if timer.is_null() {
        return;
    }
    // Zero signals immediately. A positive value would be an absolute FILETIME
    // and would sleep until the year 1601 plus that many 100 ns ticks.
    let due = if hundred_ns <= 0 { 0 } else { -hundred_ns };
    unsafe {
        SetWaitableTimer(timer, &due, 0, None, std::ptr::null(), 0);
    }
}

static LAST_WAIT_100NS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

static NEXT_FIRE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

struct FrameTimerGuard(windows_sys::Win32::Foundation::HANDLE);

impl Drop for FrameTimerGuard {
    fn drop(&mut self) {
        FRAME_TIMER.store(std::ptr::null_mut(), Ordering::SeqCst);
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn enable_per_monitor_v2() -> String {
    unsafe {
        let set = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let actual = GetThreadDpiAwarenessContext();
        let v2 = AreDpiAwarenessContextsEqual(actual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dpi = GetDpiForSystem();
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        let err = if set == 0 { GetLastError() } else { 0 };
        let mode = if v2 != 0 { "PerMonitorV2" } else { "not-PerMonitorV2" };
        format!("dpi: mode={mode} set={set} err={err} system_dpi={dpi} screen={w}x{h}")
    }
}

unsafe fn smoke_step(smoke: Option<u64>, started: f64, phase: &mut u8, probe: &mut HWND, host: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE, ctx: &HostCtx<'_>) -> Option<String> {
    if smoke.is_none() {
        return None;
    }
    let elapsed = unix_now() - started;
    if *phase == 0 && elapsed > 0.4 {
        PostMessageW(host, WM_HOTKEY, 1, 0);
        *phase = 1;
    } else if *phase == 1 && elapsed > 0.9 {
        PostMessageW(host, WM_HOTKEY, 1, 0);
        *phase = 2;
    } else if *phase == 2 && elapsed > 1.3 {
        *probe = create_fullscreen_probe(instance);
        SMOKE_PROBE.store(*probe as *mut c_void, Ordering::SeqCst);
        if !probe.is_null() {
            SetForegroundWindow(*probe);
        }
        PostMessageW(host, 0x0113, 1, 0);
        *phase = 3;
    } else if *phase == 3 && elapsed > 1.7 {
        let visible = ctx.overlays.iter().any(|o| !o.hwnd.is_null() && IsWindowVisible(o.hwnd) != 0);
        if visible {
            note_quit("smoke: fullscreen probe did not hide the overlay");
            crate::host_log::line("smoke: fullscreen probe did not hide the overlay");
            return Some("smoke: hideWhenFullscreen ignored a covering window".into());
        }
        crate::host_log::line("smoke: fullscreen probe hid the overlay");
        if !probe.is_null() {
            DestroyWindow(*probe);
            *probe = std::ptr::null_mut();
        }
        SMOKE_PROBE.store(std::ptr::null_mut(), Ordering::SeqCst);
        *phase = 4;
    } else if *phase == 4 && elapsed > 2.1 {
        let visible = ctx.overlays.iter().any(|o| !o.hwnd.is_null() && IsWindowVisible(o.hwnd) != 0);
        if !visible {
            note_quit("smoke: overlay stayed hidden after the fullscreen window closed");
            return Some("smoke: overlay stayed hidden after the fullscreen window closed".into());
        }
        note_quit("smoke: WM_CLOSE after probe");
        PostMessageW(host, WM_CLOSE, 0, 0);
        *phase = 5;
    }
    None
}

struct Pace {
    last: f64,
    origin: f64,
    gaps: Vec<f32>,
    render: Vec<f32>,
}

fn pace_slot() -> std::sync::MutexGuard<'static, Pace> {
    use std::sync::Mutex;
    static PACE: Mutex<Pace> = Mutex::new(Pace { last: 0.0, origin: 0.0, gaps: Vec::new(), render: Vec::new() });
    PACE.lock().unwrap_or_else(|p| p.into_inner())
}

fn probe_slot() -> std::sync::MutexGuard<'static, ProbeSlot> {
    use std::sync::Mutex;
    static SLOT: Mutex<ProbeSlot> = Mutex::new(ProbeSlot { inflight: Vec::new(), ready: Vec::new() });
    SLOT.lock().unwrap_or_else(|p| p.into_inner())
}

struct ProbeSlot {
    inflight: Vec<isize>,
    ready: Vec<(isize, crate::layout::LayoutSnapshot)>,
}

fn kick_probe(hwnd: windows_sys::Win32::Foundation::HWND, previous: Option<crate::layout::LayoutSnapshot>) {
    let key = hwnd as isize;
    {
        let mut slot = probe_slot();
        if slot.inflight.contains(&key) {
            return;
        }
        slot.inflight.push(key);
    }
    std::thread::spawn(move || {
        let snap = unsafe { crate::uia_win::probe(key as windows_sys::Win32::Foundation::HWND, previous.as_ref()) };
        let mut slot = probe_slot();
        slot.inflight.retain(|h| *h != key);
        slot.ready.push((key, snap));
    });
}

fn take_probe(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<crate::layout::LayoutSnapshot> {
    let key = hwnd as isize;
    let mut slot = probe_slot();
    let index = slot.ready.iter().position(|(h, _)| *h == key)?;
    Some(slot.ready.remove(index).1)
}

fn bounds_shifted(previous: crate::layout::Rect, next: crate::layout::Rect) -> bool {
    // A one-pixel probe jitter must not re-run UI Automation on every frame.
    // That walk is what keeps the first minutes of render time elevated.
    (previous.x - next.x).abs() > 2
        || (previous.y - next.y).abs() > 2
        || (previous.w - next.w).abs() > 2
        || (previous.h - next.h).abs() > 2
}

fn note_render_cost(ms: f32) {
    if ms > 0.0 && ms < 5_000.0 {
        pace_slot().render.push(ms);
    }
}

fn percentile(values: &mut [f32], pct: usize) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    values[(values.len().saturating_mul(pct) / 100).min(values.len() - 1)]
}

fn note_frame_pace(now: f64) {
    let mut pace = pace_slot();
    if pace.origin == 0.0 {
        pace.origin = now;
        pace.last = now;
        return;
    }
    let gap = ((now - pace.last) * 1000.0) as f32;
    pace.last = now;
    if gap > 0.0 && gap < 5_000.0 {
        pace.gaps.push(gap);
    }
    if now - pace.origin < 60.0 {
        return;
    }
    let n = pace.gaps.len();
    let wait_ms = LAST_WAIT_100NS.load(Ordering::Relaxed) as f32 / 10_000.0;
    if n == 0 {
        crate::host_log::line(&format!(
            "frame pace: avg_fps=0.0 p95_ms=0.0 n=0 render_avg_ms=0.00 render_p95_ms=0.00 wait_ms={wait_ms:.2} clock={} stalled=1",
            frame_clock_label()
        ));
        pace.render.clear();
        pace.origin = now;
        return;
    }
    let sum: f32 = pace.gaps.iter().sum();
    let mean = sum / n as f32;
    let p95 = percentile(&mut pace.gaps, 95);
    let fps = if mean > 0.0 { 1000.0 / mean } else { 0.0 };
    let render_n = pace.render.len().max(1) as f32;
    let render_avg = pace.render.iter().sum::<f32>() / render_n;
    let render_p95 = percentile(&mut pace.render, 95);
    let render_max = pace.render.iter().copied().fold(0.0_f32, f32::max);
    let slow = pace.render.iter().filter(|ms| **ms > 50.0).count();
    // render_* is wall-clock milliseconds inside on_timer (paint, present, and
    // the icon probe when that frame ran one). It is not the armed timer delay.
    crate::host_log::line(&format!(
        "frame pace: avg_fps={fps:.1} p95_ms={p95:.1} n={n} render_avg_ms={render_avg:.2} render_p95_ms={render_p95:.2} render_max_ms={render_max:.2} slow50={slow} wait_ms={wait_ms:.2} clock={}",
        frame_clock_label()
    ));
    pace.gaps.clear();
    pace.render.clear();
    pace.origin = now;
}

fn unix_now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}
