//! Tray icon and a native popup built from the tested menu model.

use crate::i18n;
use crate::tray;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW};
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
}

impl TrayIcon {
    pub fn add(hwnd: HWND) -> Self {
        Self { hwnd, added: false, logged_fail: false, tries: 0 }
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
    pub fn ensure(&mut self) -> Option<String> {
        if self.added {
            return None;
        }
        self.tries += 1;
        if self.tries > 1 && self.tries % 20 != 0 {
            return None;
        }
        let (ok, err) = unsafe { notify(self.hwnd, NIM_ADD) };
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
            unsafe { notify(self.hwnd, NIM_DELETE) };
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
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            let mut cmds = Vec::new();
            append_command(menu, &mut cmds, &i18n::text("TrayOpen"), "open", false);
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            append_submenu(menu, &mut cmds, &i18n::text("TrayScene"), &scene_items(cfg));
            append_submenu(menu, &mut cmds, &i18n::text("TrayTime"), &choice_items("time", &crate::portal_catalog::TIME_IDS, &cfg.time_mode));
            append_submenu(menu, &mut cmds, &i18n::text("TraySeason"), &choice_items("season", &crate::portal_catalog::SEASON_IDS, &cfg.season));
            append_submenu(menu, &mut cmds, &i18n::text("TrayRegion"), &region_items(cfg));
            append_submenu(menu, &mut cmds, &i18n::text("TrayPreview"), &choice_items("weather", &crate::portal_catalog::WEATHER_IDS, &cfg.weather_preview));
            append_command(menu, &mut cmds, &i18n::text("TrayRefresh"), "refresh", false);
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            append_command(menu, &mut cmds, &i18n::text("TrayReload"), "reload", false);
            append_command(menu, &mut cmds, &i18n::text("ButtonUpdate"), "update", false);
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            append_command(menu, &mut cmds, &i18n::text("ButtonExit"), "exit", false);
            let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            MENU_OPEN.store(true, Ordering::SeqCst);
            let cmd = TrackPopupMenu(menu, TPM_RIGHTALIGN | 0x0100, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
            MENU_OPEN.store(false, Ordering::SeqCst);
            PostMessageW(self.hwnd, 0, 0, 0);
            DestroyMenu(menu);
            if cmd == 0 {
                return None;
            }
            cmds.get((cmd as usize).wrapping_sub(CMD_BASE)).cloned()
        }
    }
}

const MF_POPUP: u32 = 0x0010;
const MF_CHECKED: u32 = 0x0008;

struct MenuChoice {
    label: String,
    action: String,
    checked: bool,
}

fn scene_items(cfg: &crate::config::AppConfig) -> Vec<MenuChoice> {
    let train = i18n::format_key("TrayTrain", &[&minutes_label(cfg.train_crossing_minutes)]);
    let plane = i18n::format_key("TrayPlane", &[&minutes_label(cfg.airplane_cycle_minutes)]);
    let mut items = vec![
        MenuChoice { label: train, action: "toggle:train".into(), checked: cfg.show_train },
        MenuChoice { label: plane, action: "toggle:plane".into(), checked: cfg.show_airplane },
        toggle("TrayTraffic", "toggle:traffic", cfg.show_cyclist),
        toggle("TrayAmbient", "toggle:ambient", cfg.show_ambient_details),
        toggle("TrayWeatherEffects", "toggle:effects", cfg.show_weather_effects),
        toggle("TrayIconPadding", "toggle:padding", cfg.show_icon_padding),
    ];
    for (id, label) in crate::tray::contrasts() {
        items.push(MenuChoice { label, action: format!("contrast:{id}"), checked: cfg.tray_contrast == id });
    }
    items
}

fn minutes_label(value: f32) -> String {
    if (value - value.round()).abs() < 0.05 {
        format!("{}", value.round() as i32)
    } else {
        format!("{value:.1}")
    }
}

fn toggle(key: &str, action: &str, checked: bool) -> MenuChoice {
    MenuChoice { label: i18n::text(key), action: action.into(), checked }
}

fn choice_items(prefix: &str, ids: &[&str], current: &str) -> Vec<MenuChoice> {
    ids.iter()
        .map(|id| MenuChoice {
            label: match prefix {
                "time" => i18n::text(&format!("Time.{id}")),
                "season" => i18n::text(&format!("Season.{id}")),
                "weather" => i18n::text(&format!("Weather.{id}")),
                "region" => i18n::text(&format!("Region.{id}")),
                _ => (*id).to_string(),
            },
            action: format!("{prefix}:{id}"),
            checked: *id == current,
        })
        .collect()
}

fn region_items(cfg: &crate::config::AppConfig) -> Vec<MenuChoice> {
    let mut items = choice_items("region", &crate::portal_catalog::REGION_IDS, &cfg.region_mode);
    items.push(MenuChoice { label: i18n::text("TrayWeatherFollowsRegion"), action: "toggle:follows".into(), checked: cfg.weather_follows_region });
    items
}

unsafe fn append_command(menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, cmds: &mut Vec<String>, label: &str, action: &str, checked: bool) {
    let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
    let text = wide(label);
    AppendMenuW(menu, flags, CMD_BASE + cmds.len(), text.as_ptr());
    cmds.push(action.into());
}

unsafe fn append_submenu(menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, cmds: &mut Vec<String>, title: &str, items: &[MenuChoice]) {
    let sub = CreatePopupMenu();
    if sub.is_null() {
        return;
    }
    for item in items {
        append_command(sub, cmds, &item.label, &item.action, item.checked);
    }
    let text = wide(title);
    AppendMenuW(menu, MF_POPUP | MF_STRING, sub as usize, text.as_ptr());
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            unsafe { notify(self.hwnd, NIM_DELETE) };
        }
    }
}

unsafe fn notify(hwnd: HWND, msg: u32) -> (bool, u32) {
    let mut data: NOTIFYICONDATAW = std::mem::zeroed();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = CALLBACK;
    let (icon, owned) = app_icon();
    data.hIcon = icon;
    let tip = wide(&format!("{} ({})", i18n::APP_NAME, "F8"));
    for (i, u) in tip.iter().take(127).enumerate() {
        data.szTip[i] = *u;
    }
    let ok = Shell_NotifyIconW(msg, &data) != 0;
    // The shell copies the icon. A created HICON left alive is a GDI/USER leak
    // (smoke counted it: gdi grew by 6 and user by 2 after one settings+tray pass).
    if owned && !icon.is_null() {
        DestroyIcon(icon);
    }
    let err = if ok { 0 } else { GetLastError() };
    (ok, err)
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
