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
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::RegisterHotKey;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW, FindWindowW, GetMessageW, GetWindowRect, IsWindow, IsWindowVisible, PeekMessageW,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, ULW_ALPHA, WM_DESTROY,
    WM_DPICHANGED, WM_HOTKEY, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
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
}

const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const PBT_APMRESUMEAUTOMATIC: WPARAM = 0x12;
const PBT_APMRESUMESUSPEND: WPARAM = 0x7;
const WTS_SESSION_LOCK: WPARAM = 0x7;
const WTS_SESSION_UNLOCK: WPARAM = 0x8;

pub fn run(args: &[String]) -> Result<(), String> {
    install_panic_log();
    crate::host_log::line("startup");
    let smoke = smoke_seconds(args);
    if smoke.is_some() {
        crate::host_log::line("smoke: message loop without TAP");
    }
    let singleton = match acquire_singleton() {
        Some(h) => h,
        None => return Ok(()),
    };
    let (mut cfg, _) = config::load_path(&config::local_config_path());
    cfg.retire_audio_engine();
    i18n::set(&cfg.language);
    let mut session = ShellSession::new();
    let mut overlays: Vec<Overlay> = Vec::new();
    let mut cycler = SeasonCycler::new();
    let result = unsafe { message_loop(&mut cfg, &mut session, &mut overlays, &mut cycler, smoke) };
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

fn gui_objects(flag: u32) -> u32 {
    unsafe { GetGuiResources(windows_sys::Win32::System::Threading::GetCurrentProcess(), flag) }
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
    // The first real window loads theme brushes that stay for the process.
    // Count objects only after that warmup, then require the stress pass to stay flat.
    cycle_overlay_and_settings(host, instance, overlay_class, cfg, 4)?;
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
    let tray_line = tray.status_line();
    drop(tray);
    crate::host_log::line(&tray_line);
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

unsafe fn message_loop(cfg: &mut AppConfig, mut session: &mut ShellSession, mut overlays: &mut Vec<Overlay>, cycler: &mut SeasonCycler, smoke: Option<u64>) -> Result<(), String> {
    let class_host = wide("HalcyonRustHost");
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
    let host = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class_host.as_ptr(),
        wide(i18n::APP_NAME).as_ptr(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    );
    if host.is_null() {
        crate::host_log::line("host window failed");
        return Err("host window failed".into());
    }
    crate::host_log::line("host window created");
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
    if let Some(hk) = crate::hotkey::try_parse(&cfg.hotkey) {
        RegisterHotKey(host, 1, hk.modifiers, hk.vk);
    }
    SetTimer(host, 1, 33, None);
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
    crate::host_log::line(&tray.status_line());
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
    let mut smoke_phase = 0u8;
    let mut msg = MSG { hwnd: std::ptr::null_mut(), message: 0, wParam: 0, lParam: 0, time: 0, pt: POINT { x: 0, y: 0 } };
    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
        if smoke_deadline.is_some_and(|deadline| unix_now() >= deadline) {
            crate::host_log::line("smoke: deadline, quitting");
            PostQuitMessage(0);
        }
        if smoke.is_some() {
            let elapsed = unix_now() - started;
            if smoke_phase == 0 && elapsed > 0.4 {
                PostMessageW(host, WM_HOTKEY, 1, 0);
                smoke_phase = 1;
            } else if smoke_phase == 1 && elapsed > 0.9 {
                PostMessageW(host, WM_HOTKEY, 1, 0);
                smoke_phase = 2;
            }
        }
        if msg.message == WM_DISPLAYCHANGE || msg.message == WM_DPICHANGED {
            crate::host_log::line("display or dpi change");
            invalidate_overlays(overlays);
        }
        if msg.message == WM_WTSSESSION_CHANGE {
            if msg.wParam == WTS_SESSION_LOCK {
                session_locked = true;
                crate::host_log::line("session lock");
            } else if msg.wParam == WTS_SESSION_UNLOCK {
                session_locked = false;
                crate::host_log::line("session unlock");
                invalidate_overlays(overlays);
            }
        }
        if msg.message == WM_POWERBROADCAST && (msg.wParam == PBT_APMRESUMEAUTOMATIC || msg.wParam == PBT_APMRESUMESUSPEND) {
            crate::host_log::line("resume");
            session_locked = false;
            invalidate_overlays(overlays);
        }
        // Tray clicks and TaskbarCreated arrive by SendMessage straight into host_proc.
        if !(msg.message == WM_DPICHANGED && msg.lParam == 0) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    HOST.store(std::ptr::null_mut(), Ordering::SeqCst);
    if smoke_phase == 2 {
        let visible = overlays.iter().any(|o| !o.hwnd.is_null() && unsafe { IsWindowVisible(o.hwnd) } != 0);
        if !visible {
            return Err("smoke: overlay stayed hidden after the hotkey was turned back on".into());
        }
        crate::host_log::line("smoke: overlay visible after hotkey");
    }
    if !synthetic.is_null() {
        DestroyWindow(synthetic);
    }
    }
    let _ = WTSUnRegisterSessionNotification(host);
    crate::host_log::line("message loop ended");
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

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    let ctx = HOST.load(Ordering::SeqCst);
    if ctx.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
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
    match effect {
        HotkeyEffect::HiddenRestore => {
            ctx.tap.signal_restore();
            invalidate_overlays(ctx.overlays);
        }
        HotkeyEffect::Shown => {
            if applied {
                ctx.tap.signal_apply();
            }
            invalidate_overlays(ctx.overlays);
        }
        HotkeyEffect::Hidden => invalidate_overlays(ctx.overlays),
        HotkeyEffect::Debounced => {}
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
    let Some(id) = ctx.tray.on_callback(lparam) else { return };
    match id.as_str() {
        "open" => {
            let hwnd = crate::portal_win::open(ctx.host, &*ctx.cfg);
            if !hwnd.is_null() {
                windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
            }
        }
        "update" => try_self_update(&*ctx.cfg),
        "exit" => {
            ctx.session.exit();
            ctx.tap.signal_restore();
            PostQuitMessage(0);
        }
        "reload" => {
            let (fresh, err) = config::load_path(&config::local_config_path());
            if err.is_none() {
                *ctx.cfg = fresh;
                ctx.cfg.retire_audio_engine();
                i18n::set(&ctx.cfg.language);
                crate::host_log::line("config reloaded");
            } else {
                crate::host_log::line(&format!("config reload failed {err:?}"));
            }
        }
        _ => {}
    }
}

unsafe fn on_timer(ctx: &mut HostCtx<'_>) {
    ctx.tap.poll_signals();
    if !tray_win::MENU_OPEN.load(Ordering::SeqCst) {
        if let Some(line) = ctx.tray.ensure() {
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
    );
    SetTimer(ctx.host, 1, delay, None);
}

/// Overlay windows share no quit. Destroying one monitor must not re-enter the
/// host proc or post quit, and must not run Drop on the window itself.
unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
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

fn paint(cfg: &AppConfig, session: &ShellSession, overlays: &mut Vec<Overlay>, cycler: &mut SeasonCycler, instance: windows_sys::Win32::Foundation::HINSTANCE, overlay_class: *const u16, started: f64, layouts: &mut std::collections::HashMap<u64, crate::layout::LayoutSnapshot>, locked: bool, synthetic: HWND) -> u32 {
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
    let fullscreen = cfg.hide_when_fullscreen && unsafe { foreground_is_fullscreen(&bars) };
    let paused = PowerFlags { overlay_visible: session.gate.overlay_visible, locked, fullscreen }.paused();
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
                    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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
                });
            }
        }
        let Some(slot) = overlays.iter_mut().find(|o| o.id == id) else { continue };
        let now_ms = (unix_now() * 1000.0) as u64;
        let bounds_changed = layouts.get(&id).map(|p| p.bounds != rect).unwrap_or(true);
        // UIA FindAll walks Explorer. The C# probe does this about every 400 ms,
        // on a background thread, not on every paint.
        if pace::probe_due(now_ms, slot.last_probe_ms, bounds_changed) {
            let previous = layouts.get(&id);
            let snap = crate::uia_win::probe(hwnd, previous);
            layouts.insert(id, snap);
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
        slot.diorama.render(cfg, &mood, region.id, t, pw, ph, cuts, bar);
        slot.cutouts = cutouts;
        motion = motion.max(pace::motion_of(mood.rain_amt, mood.snow_amt, mood.is_storm, cfg.show_train, cfg.show_airplane, cfg.show_ambient_details, cfg.show_cyclist));
        let hash = fnv_pixels(slot.diorama.pixels());
        let place_changed = slot.last_place != rect;
        slot.z_tick = slot.z_tick.wrapping_add(1);
        let show = crate::host_logic::needs_show(slot.shown, place_changed);
        let reassert = crate::host_logic::needs_z_order(place_changed || show, slot.z_tick);
        if pace::present_due(hash != slot.last_hash, show) {
            unsafe {
                if slot.dib.ensure(rect.w, rect.h) {
                    copy_scene(slot.dib.bits, slot.diorama.pixels(), rect.w, rect.h);
                    present_layered(slot.hwnd, slot.dib.mem, rect);
                    slot.last_hash = hash;
                }
            }
        }
        if cfg.block_wallpaper && (slot.back.is_null() || place_changed) {
            unsafe { ensure_backdrop(slot, instance, overlay_class, rect) };
        }
        if reassert {
            unsafe {
                // Directly under the taskbar, not HWND_TOPMOST, so Win+Tab and icons stay above the scene.
                SetWindowPos(slot.hwnd, hwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                if !slot.back.is_null() {
                    SetWindowPos(slot.back, slot.hwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
            slot.shown = true;
            slot.last_place = rect;
        }
    }
    pace::next_delay_ms(cfg.fps as u32, motion, false).unwrap_or(33)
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

fn present_layered(hwnd: HWND, mem: windows_sys::Win32::Graphics::Gdi::HDC, rect: Rect) {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dst = POINT { x: rect.x, y: rect.y };
        let size = windows_sys::Win32::Foundation::SIZE { cx: rect.w, cy: rect.h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
        UpdateLayeredWindow(hwnd, screen, &dst, &size, mem, &src, 0, &blend, ULW_ALPHA);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

unsafe fn ensure_backdrop(slot: &mut Overlay, instance: windows_sys::Win32::Foundation::HINSTANCE, class: *const u16, rect: Rect) {
    if slot.back.is_null() {
        slot.back = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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
        present_layered(slot.back, dib.mem, rect);
    }
    dib.destroy();
}

unsafe fn foreground_is_fullscreen(bars: &[HWND]) -> bool {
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
        return false;
    }
    let fg_rect = window_rect(fg);
    let Some(bar) = bars.first().copied() else { return false };
    let bar_rect = window_rect(bar);
    let rc = RECT { left: bar_rect.x, top: bar_rect.y, right: bar_rect.x + bar_rect.w, bottom: bar_rect.y + bar_rect.h };
    let monitor = MonitorFromRect(&rc, 2);
    let mut info = MonitorInfo { cb_size: std::mem::size_of::<MonitorInfo>() as u32, monitor: RECT { left: 0, top: 0, right: 0, bottom: 0 }, work: RECT { left: 0, top: 0, right: 0, bottom: 0 }, flags: 0 };
    if monitor == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
        return false;
    }
    let mon = info.monitor;
    let covers = crate::host_logic::covers_monitor(fg_rect.x, fg_rect.y, fg_rect.w, fg_rect.h, mon.left, mon.top, mon.right - mon.left, mon.bottom - mon.top);
    let mut fg_pid = 0u32;
    let mut bar_pid = 0u32;
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(fg, &mut fg_pid);
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(bar, &mut bar_pid);
    let self_pid = windows_sys::Win32::System::Threading::GetCurrentProcessId();
    crate::host_logic::is_fullscreen_app(covers, fg_pid, self_pid, bar_pid)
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

fn unix_now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}
