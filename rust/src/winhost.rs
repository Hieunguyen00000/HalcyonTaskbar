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
use crate::safety::{self, tap_events};
use crate::scene::{self, ComposeInput};
use crate::seasons::{self, SeasonCycler};
use crate::time::CivilTime;
use std::ffi::c_void;
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::RegisterHotKey;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, FindWindowW, GetMessageW, GetWindowRect, PostQuitMessage, RegisterClassExW,
    SetTimer, SetWindowPos, ShowWindow, TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, ULW_ALPHA, WM_DESTROY, WM_HOTKEY, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x00000800;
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

    unsafe fn destroy(&mut self) {
        if !self.mem.is_null() && !self.old.is_null() {
            SelectObject(self.mem, self.old);
        }
        if !self.bmp.is_null() {
            DeleteObject(self.bmp);
        }
        if !self.mem.is_null() {
            DeleteDC(self.mem);
        }
        *self = Self::empty();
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
}

pub fn run(args: &[String]) -> Result<(), String> {
    let _ = args;
    if !acquire_singleton() {
        return Ok(());
    }
    let (mut cfg, _) = config::load_path(&config::local_config_path());
    cfg.retire_audio_engine();
    i18n::set(&cfg.language);
    let mut session = ShellSession::new();
    let mut overlays: Vec<Overlay> = Vec::new();
    let mut cycler = SeasonCycler::new();
    unsafe { message_loop(&mut cfg, &mut session, &mut overlays, &mut cycler) }
}

fn acquire_singleton() -> bool {
    let name = wide(tap_events::SINGLETON);
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return false;
        }
        // Do not CloseHandle: the kernel object must live until this process exits.
        // A raw HANDLE is not closed by dropping the pointer value.
        let _held = handle;
        true
    }
}

unsafe fn message_loop(cfg: &mut AppConfig, session: &mut ShellSession, overlays: &mut Vec<Overlay>, cycler: &mut SeasonCycler) -> Result<(), String> {
    let class_host = wide("HalcyonRustHost");
    let class_overlay = wide("HalcyonRustOverlay");
    let instance = GetModuleHandleW(std::ptr::null());
    register(&class_host, instance, Some(host_proc))?;
    register(&class_overlay, instance, Some(host_proc))?;
    let host = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class_host.as_ptr(),
        wide(i18n::APP_NAME).as_ptr(),
        0,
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
        return Err("host window failed".into());
    }
    if let Some(hk) = crate::hotkey::try_parse(&cfg.hotkey) {
        RegisterHotKey(host, 1, hk.modifiers, hk.vk);
    }
    SetTimer(host, 1, 33, None);
    let lease = CreateMutexW(std::ptr::null(), 1, wide(tap_events::HOST_LEASE).as_ptr());
    let _ = try_attach_tap(session);
    let started = unix_now();
    let mut msg = MSG { hwnd: std::ptr::null_mut(), message: 0, wParam: 0, lParam: 0, time: 0, pt: POINT { x: 0, y: 0 } };
    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
        if msg.message == WM_HOTKEY {
            session.toggle_hotkey();
        }
        if msg.message == WM_TIMER {
            let delay = paint(cfg, session, overlays, cycler, instance, class_overlay.as_ptr(), started);
            SetTimer(host, 1, delay, None);
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    session.exit();
    // Restore is the DLL's job when the lease mutex is released.
    overlays.clear();
    if !lease.is_null() {
        CloseHandle(lease);
    }
    Ok(())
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

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn paint(cfg: &AppConfig, session: &ShellSession, overlays: &mut Vec<Overlay>, cycler: &mut SeasonCycler, instance: windows_sys::Win32::Foundation::HINSTANCE, overlay_class: *const u16, started: f64) -> u32 {
    let mut bars = Vec::new();
    unsafe {
        let mut prev: HWND = std::ptr::null_mut();
        let primary = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
        if !primary.is_null() {
            bars.push(primary);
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
    let ids: Vec<u64> = bars.iter().map(|h| *h as u64).collect();
    overlays.retain(|o| ids.contains(&o.id));
    let paused = PowerFlags { overlay_visible: session.gate.overlay_visible, locked: false, fullscreen: false }.paused();
    if paused {
        for o in overlays.iter_mut() {
            o.diorama.release_static();
            unsafe { ShowWindow(o.hwnd, 0) };
        }
        return 250;
    }
    let now = CivilTime::from_unix_seconds(unix_now());
    let season = cycler.current(now, &cfg.season, cfg.season_cycle_minutes, seasons::FALLBACK_LATITUDE);
    let preview = cfg.effective_weather(None).to_string();
    let mood = scene::compose(ComposeInput { cfg, local: now, hour_override: None, live: None, season, weather_preview: &preview });
    let region = regions::resolve(&cfg.region_mode, &cfg.weather_city, None, 0.0, 0.0, false);
    let t = unix_now() - started;
    let mut motion = 0.0f32;
    for hwnd in bars {
        let rect = window_rect(hwnd);
        if rect.w < 8 || rect.h < 8 {
            continue;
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
                overlays.push(Overlay { id, hwnd: created, dib: Dib::empty(), diorama: Diorama::new() });
            }
        }
        let Some(slot) = overlays.iter_mut().find(|o| o.id == id) else { continue };
        slot.diorama.render(cfg, &mood, region.id, t, rect.w as u32, rect.h as u32, &[], rect);
        motion = motion.max(pace::motion_of(mood.rain_amt, mood.snow_amt, mood.is_storm, cfg.show_train, cfg.show_airplane, cfg.show_ambient_details, cfg.show_cyclist));
        unsafe {
            if slot.dib.ensure(rect.w, rect.h) {
                std::ptr::copy_nonoverlapping(slot.diorama.pixels().as_ptr(), slot.dib.bits, slot.diorama.pixels().len());
                let screen = GetDC(std::ptr::null_mut());
                let dst = POINT { x: rect.x, y: rect.y };
                let size = windows_sys::Win32::Foundation::SIZE { cx: rect.w, cy: rect.h };
                let src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
                UpdateLayeredWindow(slot.hwnd, screen, &dst, &size, slot.dib.mem, &src, 0, &blend, ULW_ALPHA);
                ReleaseDC(std::ptr::null_mut(), screen);
                // Insert immediately after the taskbar so icons stay above the scene.
                SetWindowPos(slot.hwnd, hwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }
    pace::next_delay_ms(cfg.fps as u32, motion, false).unwrap_or(33)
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

fn try_attach_tap(session: &mut ShellSession) -> Result<(), String> {
    // Alive3 means a v3 TAP is already inside Explorer: reuse it, do not inject again.
    let decision = safety::tap_attach_decision(false, false, false);
    if decision == safety::TapAttachDecision::RefuseLegacy {
        session.note_safe();
        return Ok(());
    }
    unsafe {
        let dll = LoadLibraryExW(wide("Windows.UI.Xaml.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() {
            session.note_safe();
            return Ok(());
        }
        let name = std::ffi::CString::new("InitializeXamlDiagnosticsEx").map_err(|e| e.to_string())?;
        let proc = GetProcAddress(dll, name.as_ptr() as *const u8);
        if proc.is_none() {
            session.note_safe();
            return Ok(());
        }
        // Calling InitializeXamlDiagnosticsEx requires Explorer's pid and a deployed
        // TaskbarTap.dll. Until that file is beside the process we stay in icon-safe
        // mode rather than guessing a remote thread.
        session.note_safe();
        Ok(())
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn unix_now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}
