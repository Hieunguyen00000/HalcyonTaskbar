//! UI Automation probe of one taskbar. COM objects are released when the probe returns.
//! A failed or empty tree becomes the conservative fallback. The caller keeps the last
//! good snapshot while Start is open (`layout::should_retain`).

use crate::layout::{self, accept_uia_item, is_legacy_taskbar_class, LayoutSnapshot, Rect};
use crate::win_com::{self, ComPtr};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{SysFreeString, BOOL, HWND, RECT};
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetClassNameW, GetWindowRect, IsWindowVisible};

const COINIT_MULTITHREADED: u32 = 0;

pub fn probe(hwnd: HWND, previous: Option<&LayoutSnapshot>) -> LayoutSnapshot {
    let bounds = window_rect(hwnd);
    let mut snap = LayoutSnapshot {
        bounds,
        items: Vec::new(),
        task_area: Rect::empty(),
        tray_area: Rect::empty(),
        source: String::new(),
        uia_count: 0,
    };
    if bounds.w <= 4 || bounds.h <= 4 {
        if let Some(prev) = previous {
            if layout::is_reliable(prev) {
                return prev.clone();
            }
        }
        snap.source = "autohidden".into();
        return snap;
    }
    let uia = unsafe { collect_uia(hwnd, bounds) };
    let mut legacy = 0i32;
    unsafe { collect_legacy(hwnd, bounds, &mut snap, &mut legacy) };
    if let Some(items) = uia {
        snap.uia_count = items.len() as i32;
        snap.items.extend(items);
        snap.source = format!("uia({})+legacy({legacy})", snap.uia_count);
    } else {
        snap.items.push(layout::fallback_conservative_cutout(bounds));
        snap.source = format!("fallback-conservative(legacy={legacy})");
    }
    let vertical = layout::is_vertical(bounds);
    snap.items = layout::merge_nearby(snap.items.clone(), 1, vertical);
    if layout::should_retain(previous, Some(&snap)) {
        return previous.unwrap().clone();
    }
    snap
}

unsafe fn collect_uia(hwnd: HWND, bounds: Rect) -> Option<Vec<Rect>> {
    let hr = CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED);
    let _ = hr;
    let clsid = win_com::guid(0xff48dba4, 0x60ef, 0x4201, [0xAA, 0x87, 0x54, 0x10, 0x3E, 0xEF, 0x59, 0x4E]);
    let iid = win_com::guid(0x30cbe57d, 0xd9d0, 0x452a, [0xAB, 0x13, 0x7A, 0xC5, 0xAC, 0x48, 0x25, 0xEE]);
    let mut raw = std::ptr::null_mut();
    let created = CoCreateInstance(&clsid, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &iid, &mut raw);
    if created < 0 || raw.is_null() {
        CoUninitialize();
        return None;
    }
    let auto = ComPtr::from_raw(raw);
    type ElementFromHandle = unsafe extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> i32;
    let from_handle: ElementFromHandle = win_com::vtable_fn(auto.as_ptr(), 6);
    let mut root_raw = std::ptr::null_mut();
    if from_handle(auto.as_ptr(), hwnd, &mut root_raw) < 0 || root_raw.is_null() {
        drop(auto);
        CoUninitialize();
        return None;
    }
    let root = ComPtr::from_raw(root_raw);
    type CreateTrue = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    let create_true: CreateTrue = win_com::vtable_fn(auto.as_ptr(), 21);
    let mut cond_raw = std::ptr::null_mut();
    if create_true(auto.as_ptr(), &mut cond_raw) < 0 || cond_raw.is_null() {
        drop(root);
        drop(auto);
        CoUninitialize();
        return None;
    }
    let cond = ComPtr::from_raw(cond_raw);
    type FindAll = unsafe extern "system" fn(*mut c_void, i32, *mut c_void, *mut *mut c_void) -> i32;
    let find_all: FindAll = win_com::vtable_fn(root.as_ptr(), 6);
    let mut arr_raw = std::ptr::null_mut();
    // TreeScope_Descendants = 4
    if find_all(root.as_ptr(), 4, cond.as_ptr(), &mut arr_raw) < 0 || arr_raw.is_null() {
        drop(cond);
        drop(root);
        drop(auto);
        CoUninitialize();
        return None;
    }
    let arr = ComPtr::from_raw(arr_raw);
    type LenFn = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
    type GetEl = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
    let len_fn: LenFn = win_com::vtable_fn(arr.as_ptr(), 3);
    let get_el: GetEl = win_com::vtable_fn(arr.as_ptr(), 4);
    let mut n = 0i32;
    if len_fn(arr.as_ptr(), &mut n) < 0 {
        n = 0;
    }
    let mut items = Vec::new();
    let limit = n.min(400);
    for i in 0..limit {
        let mut el_raw = std::ptr::null_mut();
        if get_el(arr.as_ptr(), i, &mut el_raw) < 0 || el_raw.is_null() {
            continue;
        }
        let el = ComPtr::from_raw(el_raw);
        if let Some(r) = read_item(el.as_ptr(), bounds) {
            items.push(r);
        }
    }
    drop(arr);
    drop(cond);
    drop(root);
    drop(auto);
    CoUninitialize();
    Some(items)
}

unsafe fn read_item(el: *mut c_void, bounds: Rect) -> Option<Rect> {
    type GetI = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
    type GetB = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32;
    type GetBool = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
    type GetRect = unsafe extern "system" fn(*mut c_void, *mut RECT) -> i32;
    let ctype: GetI = win_com::vtable_fn(el, 21);
    let aid: GetB = win_com::vtable_fn(el, 29);
    let class_fn: GetB = win_com::vtable_fn(el, 30);
    let off_fn: GetBool = win_com::vtable_fn(el, 38);
    let rect_fn: GetRect = win_com::vtable_fn(el, 43);
    let mut ct = 0i32;
    let _ = ctype(el, &mut ct);
    let class = bstr(class_fn, el);
    let auto_id = bstr(aid, el);
    let mut off = 0i32;
    let _ = off_fn(el, &mut off);
    let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if rect_fn(el, &mut wr) < 0 {
        return None;
    }
    let item = Rect::new(wr.left, wr.top, wr.right - wr.left, wr.bottom - wr.top).intersect(bounds);
    if accept_uia_item(&class, &auto_id, ct, item, bounds, off != 0) {
        Some(item)
    } else {
        None
    }
}

unsafe fn bstr(f: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32, el: *mut c_void) -> String {
    let mut p = std::ptr::null_mut();
    if f(el, &mut p) < 0 || p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.add(len) != 0 && len < 512 {
        len += 1;
    }
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
    SysFreeString(p);
    s
}

unsafe fn collect_legacy(hwnd: HWND, bounds: Rect, snap: &mut LayoutSnapshot, legacy: &mut i32) {
    struct Pack {
        bounds: Rect,
        items: Vec<Rect>,
        count: i32,
    }
    let mut pack = Pack { bounds, items: Vec::new(), count: 0 };
    unsafe extern "system" fn each(child: HWND, lparam: isize) -> BOOL {
        let pack = &mut *(lparam as *mut Pack);
        if IsWindowVisible(child) == 0 {
            return 1;
        }
        let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(child, &mut wr) == 0 {
            return 1;
        }
        let mut name = [0u16; 128];
        let n = GetClassNameW(child, name.as_mut_ptr(), name.len() as i32);
        if n <= 0 {
            return 1;
        }
        let class = String::from_utf16_lossy(&name[..n as usize]);
        if !is_legacy_taskbar_class(&class) {
            return 1;
        }
        let r = Rect::new(wr.left, wr.top, wr.right - wr.left, wr.bottom - wr.top).intersect(pack.bounds);
        let along = if layout::is_vertical(pack.bounds) { r.h } else { r.w };
        let bar = layout::length(pack.bounds);
        if r.w >= 4 && r.h >= 4 && along < bar * 6 / 10 {
            pack.items.push(r);
            pack.count += 1;
        }
        1
    }
    EnumChildWindows(hwnd, Some(each), &mut pack as *mut Pack as isize);
    *legacy = pack.count;
    snap.items.extend(pack.items);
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
