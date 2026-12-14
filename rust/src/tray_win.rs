//! Tray icon and a native popup built from the tested menu model.

use crate::i18n;
use crate::tray;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW};
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, LoadIconW, PostMessageW, SetForegroundWindow, TrackPopupMenu,
    IDI_APPLICATION, MF_SEPARATOR,
    MF_STRING, TPM_RIGHTALIGN, WM_LBUTTONDBLCLK, WM_RBUTTONUP,
};

pub static MENU_OPEN: AtomicBool = AtomicBool::new(false);

pub const CALLBACK: u32 = 0x8000 + 20;
pub const CMD_BASE: usize = 400;

pub struct TrayIcon {
    hwnd: HWND,
    added: bool,
    logged_fail: bool,
    tries: u32,
    tip: String,
}

impl TrayIcon {
    pub fn add(hwnd: HWND) -> Self {
        Self { hwnd, added: false, logged_fail: false, tries: 0, tip: format!("{} (F8)", i18n::APP_NAME) }
    }

    /// One line for the host log. The tray icon is drawn by Explorer, not as a
    /// window owned by this process, so Spy++ will not show a child of the host.
    pub fn status_line(&self) -> String {
        if self.added {
            "tray NIM_ADD succeeded (icon is owned by Explorer, not this process)".into()
        } else {
            "tray NIM_ADD failed".into()
        }
    }

    /// Retry NIM_ADD until it succeeds. Returns a log line only when the result changes.
    pub fn ensure(&mut self, cfg: &crate::config::AppConfig) -> Option<String> {
        if self.added {
            return None;
        }
        self.tip = tip_text(cfg);
        self.tries += 1;
        if self.tries > 1 && self.tries % 20 != 0 {
            return None;
        }
        let (ok, err) = unsafe { notify(self.hwnd, NIM_ADD, &self.tip) };
        if ok {
            self.added = true;
            return Some(format!("tray NIM_ADD ok=1 err=0 tries={}", self.tries));
        }
        if !self.logged_fail {
            self.logged_fail = true;
            return Some(format!("tray NIM_ADD ok=0 err={err}"));
        }
        None
    }

    /// Explorer restart destroys the icon. The next `ensure` adds it again.
    pub fn reset(&mut self) {
        if self.added {
            unsafe { notify(self.hwnd, NIM_DELETE, "") };
        }
        self.added = false;
        self.logged_fail = false;
        self.tries = 0;
    }

    pub fn on_callback(&self, lparam: LPARAM, cfg: &crate::config::AppConfig) -> Option<String> {
        let msg = lparam as u32;
        if msg == WM_LBUTTONDBLCLK {
            return Some(tray::OPEN.into());
        }
        if msg == WM_RBUTTONUP {
            return self.popup(cfg);
        }
        None
    }

    fn popup(&self, cfg: &crate::config::AppConfig) -> Option<String> {
        unsafe {
            let built = build_menu(cfg);
            let Some(built) = built else { return None };
            let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            MENU_OPEN.store(true, Ordering::SeqCst);
            let cmd = TrackPopupMenu(built.menu, TPM_RIGHTALIGN | 0x0100, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
            MENU_OPEN.store(false, Ordering::SeqCst);
            // The popup window stays until WM_NULL is dispatched. Destroying the
            // menu before that leaks a USER object on every open.
            PostMessageW(self.hwnd, 0, 0, 0);
            pump_until_null(self.hwnd);
            let action = if cmd == 0 { None } else { built.cmds.get((cmd as usize).wrapping_sub(CMD_BASE)).cloned() };
            drop(built);
            action
        }
    }
}

struct BuiltMenu {
    menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU,
    subs: Vec<windows_sys::Win32::UI::WindowsAndMessaging::HMENU>,
    cmds: Vec<String>,
}

impl Drop for BuiltMenu {
    fn drop(&mut self) {
        unsafe {
            // DestroyMenu walks submenus. Destroying a child while it is still
            // attached would free it twice.
            self.subs.clear();
            if !self.menu.is_null() {
                DestroyMenu(self.menu);
                self.menu = std::ptr::null_mut();
            }
        }
    }
}

const MF_POPUP: u32 = 0x0010;
const MF_CHECKED: u32 = 0x0008;
const MFT_RADIOCHECK: u32 = 0x0200;

unsafe fn pump_until_null(hwnd: HWND) {
    let mut msg = windows_sys::Win32::UI::WindowsAndMessaging::MSG {
        hwnd: std::ptr::null_mut(),
        message: 0,
        wParam: 0,
        lParam: 0,
        time: 0,
        pt: windows_sys::Win32::Foundation::POINT { x: 0, y: 0 },
    };
    for _ in 0..32 {
        if windows_sys::Win32::UI::WindowsAndMessaging::PeekMessageW(&mut msg, hwnd, 0, 0, 1) == 0 {
            break;
        }
        if msg.message == 0 {
            break;
        }
        windows_sys::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
        windows_sys::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
    }
}

pub unsafe fn build_and_destroy_menu(cfg: &crate::config::AppConfig) {
    drop(build_menu(cfg));
}

unsafe fn build_menu(cfg: &crate::config::AppConfig) -> Option<BuiltMenu> {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return None;
    }
    let mut built = BuiltMenu { menu, subs: Vec::new(), cmds: Vec::new() };
    fill_menu(menu, &tray::popup_menu(cfg, false), &mut built);
    Some(built)
}

unsafe fn fill_menu(menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, nodes: &[tray::MenuNode], built: &mut BuiltMenu) {
    for node in nodes {
        match node {
            tray::MenuNode::Sep => {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            }
            tray::MenuNode::Command { action, text } if action == "status" => {
                // Gray, so the line is a status and not a command.
                append_item(menu, built, text, action, 0x0001 | 0x0002);
            }
            tray::MenuNode::Command { action, text } => append_item(menu, built, text, action, 0),
            tray::MenuNode::Check { action, text, on } => append_item(menu, built, text, action, if *on { MF_CHECKED } else { 0 }),
            tray::MenuNode::Radio { action, text, on } => {
                let flags = if *on { MF_CHECKED | MFT_RADIOCHECK } else { MFT_RADIOCHECK };
                append_item(menu, built, text, action, flags);
            }
            tray::MenuNode::Sub { text, children, .. } => {
                let sub = CreatePopupMenu();
                if sub.is_null() {
                    continue;
                }
                fill_menu(sub, children, built);
                let label = wide(&menu_caption(text));
                AppendMenuW(menu, MF_POPUP | MF_STRING, sub as usize, label.as_ptr());
                built.subs.push(sub);
            }
        }
    }
}

unsafe fn append_item(menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, built: &mut BuiltMenu, label: &str, action: &str, extra: u32) {
    let text = wide(&menu_caption(label));
    AppendMenuW(menu, MF_STRING | extra, CMD_BASE + built.cmds.len(), text.as_ptr());
    built.cmds.push(action.into());
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            unsafe { notify(self.hwnd, NIM_DELETE, "") };
        }
    }
}

fn menu_caption(text: &str) -> String {
    text.replace('&', "&&")
}

fn named(group: &str, id: &str) -> String {
    let ids = crate::portal_catalog::combo_ids(group);
    let labels = crate::portal_catalog::combo_labels(group);
    ids.iter().position(|item| *item == id).and_then(|i| labels.get(i).cloned()).unwrap_or_else(|| id.to_string())
}

fn tip_text(cfg: &crate::config::AppConfig) -> String {
    let display = crate::hotkey::try_parse(&cfg.hotkey).map(|h| h.display).unwrap_or_else(|| cfg.hotkey.clone());
    let line = format!(
        "{} ({display}) · {} · {} · {}",
        i18n::APP_NAME,
        named("region", &cfg.region_mode),
        named("weather", &cfg.weather_preview),
        named("season", &cfg.season),
    );
    line.chars().take(120).collect()
}

impl TrayIcon {
    /// Hover text follows the hotkey plus the current region, weather, and season.
    pub fn set_tip(&mut self, cfg: &crate::config::AppConfig) {
        let next = tip_text(cfg);
        if next == self.tip {
            return;
        }
        self.tip = next;
        if self.added {
            unsafe { notify(self.hwnd, NIM_MODIFY, &self.tip) };
        }
    }

    pub fn balloon(&self, title: &str, text: &str) {
        if !self.added {
            return;
        }
        unsafe { balloon(self.hwnd, title, text) };
    }
}

unsafe fn notify(hwnd: HWND, msg: u32, tip: &str) -> (bool, u32) {
    let mut data: NOTIFYICONDATAW = std::mem::zeroed();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uCallbackMessage = CALLBACK;
    // NIM_DELETE only needs the window and the id. Building a fresh icon for
    // every delete or retry was a USER object each time.
    data.uFlags = NIF_MESSAGE;
    if msg == NIM_ADD || msg == NIM_MODIFY {
        data.uFlags |= NIF_TIP;
        if msg == NIM_ADD {
            data.uFlags |= NIF_ICON;
            data.hIcon = cached_icon();
        }
        let tip = wide(tip);
        for (i, u) in tip.iter().take(127).enumerate() {
            data.szTip[i] = *u;
        }
    }
    let ok = Shell_NotifyIconW(msg, &data) != 0;
    let err = if ok { 0 } else { GetLastError() };
    (ok, err)
}

unsafe fn balloon(hwnd: HWND, title: &str, text: &str) {
    let mut data: NOTIFYICONDATAW = std::mem::zeroed();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO;
    data.Anonymous.uTimeout = 4000;
    let title = wide(title);
    let text = wide(text);
    for (i, u) in title.iter().take(63).enumerate() {
        data.szInfoTitle[i] = *u;
    }
    for (i, u) in text.iter().take(255).enumerate() {
        data.szInfo[i] = *u;
    }
    let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
}

fn cached_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    static ICON: std::sync::atomic::AtomicPtr<std::ffi::c_void> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
    let existing = ICON.load(Ordering::SeqCst);
    if !existing.is_null() {
        return existing as windows_sys::Win32::UI::WindowsAndMessaging::HICON;
    }
    let (icon, owned) = app_icon();
    if icon.is_null() {
        return icon;
    }
    if !owned {
        return icon;
    }
    if ICON.compare_exchange(std::ptr::null_mut(), icon as *mut std::ffi::c_void, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        unsafe { DestroyIcon(icon) };
        return ICON.load(Ordering::SeqCst) as windows_sys::Win32::UI::WindowsAndMessaging::HICON;
    }
    icon
}

/// A new icon the caller owns. Destroy it with `DestroyIcon`.
pub unsafe fn fresh_app_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let (icon, owned) = app_icon();
    if owned {
        icon
    } else {
        std::ptr::null_mut()
    }
}

fn app_icon() -> (windows_sys::Win32::UI::WindowsAndMessaging::HICON, bool) {
    const ICO: &[u8] = include_bytes!("../../src/app.ico");
    unsafe {
        if let Some(icon) = icon_from_ico(ICO) {
            return (icon, true);
        }
        (LoadIconW(std::ptr::null_mut(), IDI_APPLICATION), false)
    }
}

/// Pick a BMP-style image inside an .ico (not a PNG) and hand it to GDI.
fn icon_from_ico(ico: &[u8]) -> Option<windows_sys::Win32::UI::WindowsAndMessaging::HICON> {
    if ico.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut best: Option<(usize, usize, usize)> = None;
    for i in 0..count {
        let e = 6 + i * 16;
        if e + 16 > ico.len() {
            break;
        }
        let bytes = u32::from_le_bytes(ico[e + 8..e + 12].try_into().ok()?) as usize;
        let off = u32::from_le_bytes(ico[e + 12..e + 16].try_into().ok()?) as usize;
        let w = if ico[e] == 0 { 256 } else { ico[e] as usize };
        if off + bytes > ico.len() || bytes < 8 || ico[off..off + 4] == [0x89, b'P', b'N', b'G'] {
            continue;
        }
        let score = if w == 32 { 0 } else { w };
        if best.map(|(_, _, s)| score < s).unwrap_or(true) {
            best = Some((off, bytes, score));
        }
    }
    let (off, bytes, _) = best?;
    let icon = unsafe { CreateIconFromResourceEx(ico[off..].as_ptr(), bytes as u32, 1, 0x0003_0000, 0, 0, 0) };
    if icon.is_null() {
        None
    } else {
        Some(icon)
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[allow(dead_code)]
fn _w(w: WPARAM) -> usize {
    w
}
