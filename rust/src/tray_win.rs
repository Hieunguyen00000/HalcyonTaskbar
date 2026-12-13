//! Tray icon and a native popup built from the tested menu model.

use crate::i18n;
use crate::tray;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, SetForegroundWindow, TrackPopupMenu, IDI_APPLICATION, MF_SEPARATOR, MF_STRING,
    TPM_RIGHTALIGN, WM_LBUTTONDBLCLK, WM_RBUTTONUP,
};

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
        let mut icon = Self { hwnd, added: false, logged_fail: false, tries: 0 };
        let _ = icon.ensure();
        icon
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

    pub fn on_callback(&self, lparam: LPARAM) -> Option<String> {
        let msg = lparam as u32;
        if msg == WM_LBUTTONDBLCLK {
            return Some(tray::OPEN.into());
        }
        if msg == WM_RBUTTONUP {
            return self.popup();
        }
        None
    }

    fn popup(&self) -> Option<String> {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            let entries = tray::top_level(false);
            for (i, e) in entries.iter().enumerate() {
                if e.id == tray::SEP {
                    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                } else {
                    let t = wide(&e.text);
                    AppendMenuW(menu, MF_STRING, CMD_BASE + i, t.as_ptr());
                }
            }
            let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(menu, TPM_RIGHTALIGN | 0x0100, pt.x, pt.y, 0, self.hwnd, std::ptr::null());
            DestroyMenu(menu);
            if cmd == 0 {
                return None;
            }
            let idx = (cmd as usize).wrapping_sub(CMD_BASE);
            entries.get(idx).map(|e| e.id.clone())
        }
    }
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
    data.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
    let tip = wide(&format!("{} ({})", i18n::APP_NAME, "F8"));
    for (i, u) in tip.iter().take(127).enumerate() {
        data.szTip[i] = *u;
    }
    let ok = Shell_NotifyIconW(msg, &data) != 0;
    let err = if ok { 0 } else { GetLastError() };
    (ok, err)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[allow(dead_code)]
fn _w(w: WPARAM) -> usize {
    w
}
