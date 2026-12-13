//! Owner-drawn settings window. DPI comes from `GetDpiForWindow`. The scrollbar
//! is painted in the dark palette. Wheel and collapse behaviour live in `PortalView`.

use crate::config::AppConfig;
use crate::i18n;
use crate::portal::Portal;
use crate::portal_view::{self, PortalView, RowKind, WheelTarget};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetStockObject, SelectObject, SetBkMode, SetTextColor, TextOutW, PAINTSTRUCT, DEFAULT_GUI_FONT,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW, MessageBoxW, RegisterClassExW, SetForegroundWindow, SetWindowLongPtrW,
    CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HMENU, MSG, SW_SHOW, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_PAINT, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
    WS_VISIBLE, ShowWindow,
};

pub fn open(host: HWND, cfg: &AppConfig) -> HWND {
    unsafe {
        let class = wide("HalcyonRustPortal");
        let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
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
        let _ = RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(&i18n::text("SettingsTitle")).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            80,
            80,
            520,
            640,
            host,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return hwnd;
        }
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let view = PortalView::open(Portal::open(cfg.clone()), 600, dpi);
        // One disabled-looking static per row so UI Automation can read the
        // same labels a WinForms card would expose. WS_EX_TRANSPARENT lets
        // clicks fall through to the owner-drawn parent.
        for row in view.rows() {
            let _child = CreateWindowExW(
                0x20,
                wide("STATIC").as_ptr(),
                wide(&row.text).as_ptr(),
                0x4000_0000 | 0x1000_0000,
                12,
                row.y,
                480,
                row.h.max(1),
                hwnd,
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
        }
        let boxed = Box::new(view);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(boxed) as isize);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        hwnd
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_DESTROY {
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if p != 0 {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(p as *mut PortalView));
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let view = view_of(hwnd);
    match msg {
        WM_MOUSEWHEEL => {
            if let Some(v) = view {
                let delta = ((wparam >> 16) & 0xffff) as i16 as i32;
                let y = (lparam >> 16) as i16 as i32;
                let target = combo_at(v, y);
                let selected_before: Vec<usize> = v.combos.iter().map(|c| c.selected).collect();
                v.wheel(target, delta);
                for (i, sel) in selected_before.iter().enumerate() {
                    if !v.combos[i].open {
                        v.combos[i].selected = *sel;
                    }
                }
                let _ = windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 1);
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(v) = view {
                let y = ((lparam >> 16) as i16 as i32) + v.scroll_y;
                for row in v.rows() {
                    if y >= row.y && y < row.y + row.h {
                        match row.kind {
                            RowKind::ExpanderSettings => v.set_settings_expanded(!v.settings_expanded),
                            RowKind::ExpanderSound => v.set_sound_expanded(!v.sound_expanded),
                            RowKind::Combo(i) => v.click_combo(i),
                            RowKind::Check(i) => {
                                if let Some(c) = v.checks.get_mut(i) {
                                    c.1 = !c.1;
                                }
                            }
                            RowKind::ButtonSave => v.portal.save(),
                            RowKind::ButtonClose | RowKind::ButtonExit => {
                                let _ = hwnd;
                            }
                            RowKind::Title => {}
                        }
                        break;
                    }
                }
                let _ = windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 1);
            }
            0
        }
        WM_CLOSE => {
            let dirty = view.map(|v| v.portal.dirty()).unwrap_or(false);
            if dirty {
                let answer = MessageBoxW(hwnd, wide(&i18n::text("UnsavedPrompt")).as_ptr(), wide(i18n::APP_NAME).as_ptr(), 0x3);
                let choice = match answer {
                    6 => Some(crate::portal::CloseChoice::Save),
                    7 => Some(crate::portal::CloseChoice::Discard),
                    _ => Some(crate::portal::CloseChoice::Cancel),
                };
                if let Some(v) = view_of(hwnd) {
                    if !v.request_close(choice) {
                        return 0;
                    }
                }
            }
            DestroyWindow(hwnd);
            0
        }
        WM_DPICHANGED => {
            if let Some(v) = view_of(hwnd) {
                let dpi = (wparam & 0xffff) as i32;
                v.set_dpi(dpi.max(96));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            paint(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn combo_at(v: &PortalView, y_client: i32) -> WheelTarget {
    let y = y_client + v.scroll_y;
    for row in v.rows() {
        if y >= row.y && y < row.y + row.h {
            if let RowKind::Combo(i) = row.kind {
                return WheelTarget::Combo(i);
            }
        }
    }
    WheelTarget::Panel
}

unsafe fn view_of<'a>(hwnd: HWND) -> Option<&'a mut PortalView> {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if p == 0 {
        None
    } else {
        Some(&mut *(p as *mut PortalView))
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
    let hdc = BeginPaint(hwnd, &mut ps);
    let Some(v) = view_of(hwnd) else {
        EndPaint(hwnd, &ps);
        return;
    };
    let pal = portal_view::dark_scrollbar();
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let brush = CreateSolidBrush((pal.track.b as u32) | ((pal.track.g as u32) << 8) | ((pal.track.r as u32) << 16));
    FillRect(hdc, &client, brush);
    DeleteObject(brush);
    SetBkMode(hdc, 1);
    SetTextColor(hdc, (236u32) | (238 << 8) | (242 << 16));
    let font = GetStockObject(DEFAULT_GUI_FONT);
    let old = SelectObject(hdc, font);
    for row in v.rows() {
        let y = row.y - v.scroll_y;
        if y + row.h < 0 || y > client.bottom {
            continue;
        }
        let t = wide(&row.text);
        TextOutW(hdc, 12, y + 4, t.as_ptr(), (t.len() - 1) as i32);
    }
    if v.scrolling() {
        let bar_w = portal_view::scrollbar_width(v.dpi);
        let track = RECT { left: client.right - bar_w, top: 0, right: client.right, bottom: client.bottom };
        let tb = CreateSolidBrush((pal.track.b as u32) | ((pal.track.g as u32) << 8) | ((pal.track.r as u32) << 16));
        FillRect(hdc, &track, tb);
        DeleteObject(tb);
        let span = (client.bottom - 8).max(8);
        let thumb_h = (span * v.viewport_h / v.content_h.max(1)).clamp(8, span);
        let travel = (span - thumb_h).max(1);
        let top = 4 + travel * v.scroll_y / v.scroll_max().max(1);
        let thumb = RECT { left: track.left + 2, top, right: track.right - 2, bottom: top + thumb_h };
        let hb = CreateSolidBrush((pal.idle.b as u32) | ((pal.idle.g as u32) << 8) | ((pal.idle.r as u32) << 16));
        FillRect(hdc, &thumb, hb);
        DeleteObject(hb);
    }
    SelectObject(hdc, old);
    EndPaint(hwnd, &ps);
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[allow(dead_code)]
fn _unused(m: MSG, p: POINT, h: HMENU, w: *mut c_void) -> bool {
    m.hwnd.is_null() && p.x == 0 && h.is_null() && w.is_null()
}
