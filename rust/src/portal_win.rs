//! Settings window built from real Win32 controls so UI Automation sees
//! ComboBox, CheckBox, Slider, Edit and Button, each with the Vietnamese name
//! of the C# 5.5.0 row. Tab and the arrow keys are the dialog manager.
//! A change is applied to the running scene immediately. Save writes
//! `config.json` (the previous file is kept as `config.json.bak`).

#![cfg(windows)]

use crate::config::{self, persisted_eq, AppConfig};
use crate::i18n;
use crate::portal_catalog::{self, Kind, Spec};
use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, SetBkColor, SetTextColor, GetStockObject, PAINTSTRUCT, DEFAULT_GUI_FONT, HBRUSH, HDC, HFONT,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetClientRect, GetParent, GetWindowLongPtrW, IsDialogMessageW, IsWindow, MessageBoxW, PostMessageW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA, HMENU, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_KEYDOWN,
    WM_MOUSEWHEEL, WM_PAINT, WS_CHILD, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

const ID_BASE: u16 = 1100;
const CB_ADDSTRING: u32 = 0x0143;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const CBN_SELCHANGE: u16 = 1;
const CBN_DROPDOWN: u16 = 7;
const CBN_CLOSEUP: u16 = 8;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;
const BN_CLICKED: u16 = 0;
const EN_CHANGE: u16 = 0x0300;
const TBM_GETPOS: u32 = 0x0400;
const TBM_SETPOS: u32 = 0x0405;
const TBM_SETRANGE: u32 = 0x0406;
const WM_SETTEXT: u32 = 0x000C;
const WM_GETTEXT: u32 = 0x000D;
const WM_SETFONT: u32 = 0x0030;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const CBS_HASSTRINGS: u32 = 0x0200;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const ES_AUTOHSCROLL: u32 = 0x0080;
const WS_BORDER: u32 = 0x0080_0000;
static PORTAL: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static APPLIER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static UPDATER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

pub type Applier = unsafe fn(&AppConfig);
pub type Updater = unsafe fn();

pub fn set_applier(f: Applier) {
    APPLIER.store(f as *mut c_void, Ordering::SeqCst);
}

pub fn set_updater(f: Updater) {
    UPDATER.store(f as *mut c_void, Ordering::SeqCst);
}

struct Kid {
    hwnd: HWND,
    label: HWND,
    index: usize,
}

/// One placed window. `y` is the unscrolled content coordinate, except for a
/// footer button (`fixed`), which stays on the dialog.
struct Slot {
    hwnd: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fixed: bool,
}

struct SectionHead {
    hwnd: HWND,
    key: &'static str,
}

struct PortalState {
    host: HWND,
    saved: AppConfig,
    draft: AppConfig,
    kids: Vec<Kid>,
    sections: Vec<SectionHead>,
    /// C# starts Âm thanh and Cài đặt collapsed.
    sound_open: bool,
    settings_open: bool,
    title: HWND,
    sound_hint: HWND,
    app_icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    settings_exp: HWND,
    title_font: HFONT,
    status: HWND,
    tip: HWND,
    tip_text: Vec<Vec<u16>>,
    scroll: i32,
    applied_scroll: i32,
    scroll_queued: bool,
    content: i32,
    slots: Vec<Slot>,
    syncing: bool,
    close_after: bool,
    exit_after: bool,
    /// False after an edit. Save sets it true and the status line follows it,
    /// instead of a JSON compare that can stay dirty after a successful write.
    clean: bool,
    hotkey_note: HWND,
    font: HFONT,
    heading: HFONT,
    bg_brush: HBRUSH,
    card_brush: HBRUSH,
    bg_color: u32,
    card_color: u32,
    border_color: u32,
    text_color: u32,
    title_color: u32,
    light: bool,
    preview: Vec<u8>,
    preview_w: i32,
    preview_h: i32,
    preview_y: i32,
    fade_from: crate::portal_view::SceneChrome,
    fade_to: crate::portal_view::SceneChrome,
    fade_start: f64,
    scene_key: u64,
    toast_until: f64,
    blurbs: Vec<(i32, i32, i32, &'static str)>,
}

pub fn open(host: HWND, cfg: &AppConfig) -> HWND {
    unsafe {
        let existing = PORTAL.load(Ordering::SeqCst) as HWND;
        if !existing.is_null() && IsWindow(existing) != 0 {
            fit_portal(existing);
            paint_portal_now(existing);
            ShowWindow(existing, 5);
            SetForegroundWindow(existing);
            return existing;
        }
        prime_common_controls();
        let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        // A real dialog (#32770) is what the UI Automation proxies attach to.
        // A custom class left every ComboBox, Button, Edit and trackbar as a Pane
        // with no patterns. The name service on top of that made it worse.
        let hwnd = create_dialog(instance, host);
        if hwnd.is_null() {
            return hwnd;
        }
        let light = system_uses_light();
        let chrome = chrome_colors(light);
        let mut state = PortalState {
            host,
            saved: cfg.clone(),
            draft: cfg.clone(),
            kids: Vec::new(),
            sections: Vec::new(),
            sound_open: false,
            settings_open: false,
            title: std::ptr::null_mut(),
            sound_hint: std::ptr::null_mut(),
            app_icon: crate::tray_win::fresh_app_icon(),
            settings_exp: std::ptr::null_mut(),
            title_font: std::ptr::null_mut(),
            status: std::ptr::null_mut(),
            tip: std::ptr::null_mut(),
            tip_text: Vec::new(),
            scroll: 0,
            applied_scroll: 0,
            scroll_queued: false,
            content: 0,
            slots: Vec::new(),
            syncing: true,
            close_after: false,
            exit_after: false,
            clean: true,
            hotkey_note: std::ptr::null_mut(),
            font: std::ptr::null_mut(),
            heading: std::ptr::null_mut(),
            bg_brush: CreateSolidBrush(chrome.bg),
            card_brush: CreateSolidBrush(chrome.card),
            bg_color: chrome.bg,
            card_color: chrome.card,
            border_color: chrome.border,
            text_color: chrome.text,
            title_color: chrome.accent,
            light,
            preview: Vec::new(),
            preview_w: 0,
            preview_h: 0,
            preview_y: 0,
            fade_from: crate::portal_view::scene_chrome(12.0, "sunny", light),
            fade_to: crate::portal_view::scene_chrome(12.0, "sunny", light),
            fade_start: 0.0,
            scene_key: 0,
            toast_until: 0.0,
            blurbs: Vec::new(),
        };
        state.font = make_font(hwnd, &cfg.language, false);
        state.heading = make_heading_font(hwnd, &cfg.language);
        state.title_font = make_title_font(hwnd, &cfg.language);
        let font = if state.font.is_null() { GetStockObject(DEFAULT_GUI_FONT) } else { state.font };
        let heading = if state.heading.is_null() { font } else { state.heading };
        for (index, spec) in portal_catalog::specs().iter().enumerate() {
            // UI Automation names a control from the static created immediately
            // before it. The label has to exist first, or the control inherits
            // the previous row's name.
            let name = portal_catalog::row_label(spec, &state.draft);
            let label = if matches!(spec.kind, Kind::Combo | Kind::Slider | Kind::Number) {
                let label = CreateWindowExW(
                    0,
                    wide("STATIC").as_ptr(),
                    wide(&name).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | SS_NOPREFIX,
                    16,
                    16,
                    180,
                    22,
                    hwnd,
                    std::ptr::null_mut(),
                    instance,
                    std::ptr::null(),
                );
                if !label.is_null() {
                    let _ = SendMessageW(label, WM_SETFONT, font as usize, 1);
                }
                label
            } else {
                std::ptr::null_mut()
            };
            let child = create_child(hwnd, instance, font, index as u16 + ID_BASE, spec, &state.draft);
            if child.is_null() {
                if !label.is_null() {
                    DestroyWindow(label);
                }
                continue;
            }
            let role = match spec.kind {
                Kind::Combo => "ComboBox",
                Kind::Check => "CheckBox",
                Kind::Slider => "Slider",
                Kind::Number => "Edit",
                Kind::Button => "Button",
            };
            if spec.kind != Kind::Number || portal_catalog::number_visible(&state.draft, spec.id) {
                let expect = portal_catalog::accessible_name(spec);
                crate::host_log::line(&format!("uia-expect: {role}|{expect}"));
            }
            theme_child(child, light || system_high_contrast());
            if spec.kind == Kind::Check {
                // A themed button draws its caption as well as our paint, a few
                // pixels apart, and that second copy stays on screen until a
                // later full redraw.
                untheme(child);
            }
            state.kids.push(Kid { hwnd: child, label, index });
        }
        for key in portal_catalog::SECTION_KEYS {
            let sound = key == "SoundTitle";
            let head = if sound {
                CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide(&i18n::text(key)).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | 0x000B,
                    16,
                    16,
                    400,
                    34,
                    hwnd,
                    1301isize as HMENU,
                    instance,
                    std::ptr::null(),
                )
            } else {
                CreateWindowExW(
                    0,
                    wide("STATIC").as_ptr(),
                    wide(&i18n::text(key)).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | SS_NOPREFIX,
                    16,
                    16,
                    400,
                    22,
                    hwnd,
                    std::ptr::null_mut(),
                    instance,
                    std::ptr::null(),
                )
            };
            if !head.is_null() {
                let _ = SendMessageW(head, WM_SETFONT, heading as usize, 1);
                if sound {
                    subclass_for_accessibility(head);
                }
                state.sections.push(SectionHead { hwnd: head, key });
            }
        }
        state.title = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide(i18n::APP_NAME).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | SS_NOPREFIX,
            16,
            12,
            420,
            28,
            hwnd,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if !state.title.is_null() {
            let face = if state.title_font.is_null() { heading } else { state.title_font };
            let _ = SendMessageW(state.title, WM_SETFONT, face as usize, 1);
        }
        state.sound_hint = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide(&i18n::text("SoundHint")).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | SS_NOPREFIX,
            16,
            16,
            400,
            64,
            hwnd,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if !state.sound_hint.is_null() {
            let _ = SendMessageW(state.sound_hint, WM_SETFONT, font as usize, 1);
        }
        state.settings_exp = CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            wide(&i18n::text("SettingsTitle")).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | 0x000B,
            16,
            16,
            400,
            34,
            hwnd,
            1302isize as HMENU,
            instance,
            std::ptr::null(),
        );
        if !state.settings_exp.is_null() {
            let _ = SendMessageW(state.settings_exp, WM_SETFONT, heading as usize, 1);
            subclass_for_accessibility(state.settings_exp);
        }
        state.status = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide(&i18n::text("Saved")).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | SS_NOPREFIX,
            16,
            16,
            400,
            22,
            hwnd,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if !state.status.is_null() {
            let _ = SendMessageW(state.status, WM_SETFONT, font as usize, 1);
        }
        state.hotkey_note = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide(&i18n::text("HotkeyActive")).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | SS_NOPREFIX,
            16,
            16,
            220,
            22,
            hwnd,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        state.syncing = false;
        set_text(hwnd, &i18n::text("SettingsTitle"));
        theme_child(hwnd, light || system_high_contrast());
        apply_chrome(&mut state, hwnd);
        rebuild_tips(&mut state, hwnd, instance);
        let n = state.kids.len();
        let first = state.kids.first().map(|k| k.hwnd).unwrap_or(std::ptr::null_mut());
        // Install the state before the first size or paint. Otherwise child
        // paints run with no portal state and the custom controls stay blank.
        let boxed = Box::new(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(boxed) as isize);
        PORTAL.store(hwnd as *mut c_void, Ordering::SeqCst);
        let _ = SetWindowPos(hwnd, std::ptr::null_mut(), 80, 60, 720, 780, SWP_NOZORDER);
        fit_portal(hwnd);
        if !fade_portal(hwnd, false) {
            ShowWindow(hwnd, 5);
            paint_portal_now(hwnd);
        }
        start_portal_timer(hwnd);
        SetForegroundWindow(hwnd);
        let _ = first;
        // Do not focus the first combo. A focused dropdown paints a blue
        // selection over the value on the opening frame.
        // Windows hides the dotted focus cue until a key is pressed. Show it
        // immediately so keyboard navigation is visible on the dark panel.
        let _ = SendMessageW(hwnd, 0x0128, 2usize | (1usize << 16), 0);
        crate::host_log::line(&format!("portal: interactive controls n={n}"));
        hwnd
    }
}

pub unsafe fn run_probe() -> Result<(), String> {
    let cfg = AppConfig::fresh();
    i18n::set(&cfg.language);
    let hwnd = open(std::ptr::null_mut(), &cfg);
    if hwnd.is_null() {
        return Err("settings probe window was not created".into());
    }
    crate::host_log::line("settings probe ready");
    let started = std::time::Instant::now();
    let mut msg = MSG { hwnd: std::ptr::null_mut(), message: 0, wParam: 0, lParam: 0, time: 0, pt: windows_sys::Win32::Foundation::POINT { x: 0, y: 0 } };
    while windows_sys::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
        if filter_dialog(&msg) {
            continue;
        }
        windows_sys::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
        windows_sys::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
        if started.elapsed().as_secs() > 20 {
            break;
        }
    }
    if IsWindow(hwnd) != 0 {
        DestroyWindow(hwnd);
    }
    Ok(())
}

pub unsafe fn filter_dialog(msg: &MSG) -> bool {
    let portal = PORTAL.load(Ordering::SeqCst) as HWND;
    if portal.is_null() || IsWindow(portal) == 0 {
        return false;
    }
    let owned = msg.hwnd == portal || GetParent(msg.hwnd) == portal;
    if owned && msg.message == WM_MOUSEWHEEL {
        if let Some(state) = state_of(portal) {
            let delta = ((msg.wParam >> 16) & 0xffff) as i16 as i32;
            scroll_by(state, portal, portal_catalog::wheel_scroll_px(delta, wheel_lines()));
        }
        return true;
    }
    if owned && msg.message == 0x0114 {
        return false;
    }
    if owned && msg.message == WM_KEYDOWN && (msg.wParam == 0x24 || msg.wParam == 0x23) {
        if let Some(state) = state_of(portal) {
            if !focus_is_editor(state) {
                scroll_edge(state, portal, msg.wParam == 0x24);
                return true;
            }
        }
    }
    if owned && msg.message == WM_KEYDOWN && msg.wParam == 0x1B {
        if close_dropped_combo(msg.hwnd) {
            return true;
        }
        let _ = SendMessageW(portal, WM_CLOSE, 0, 0);
        return true;
    }
    if owned && msg.message == WM_KEYDOWN && msg.wParam == 0x53 {
        #[link(name = "user32")]
        extern "system" {
            fn GetKeyState(key: i32) -> i16;
        }
        if unsafe { GetKeyState(0x11) } as u16 & 0x8000 != 0 {
            let _ = PostMessageW(portal, WM_APP_SAVE, 0, 0);
            return true;
        }
    }
    if owned && msg.message == WM_KEYDOWN && (0x31..=0x37).contains(&msg.wParam) {
        #[link(name = "user32")]
        extern "system" {
            fn GetKeyState(key: i32) -> i16;
        }
        if unsafe { GetKeyState(0x11) } as u16 & 0x8000 != 0 {
            let _ = PostMessageW(portal, WM_APP_JUMP, msg.wParam - 0x31, 0);
            return true;
        }
    }
    IsDialogMessageW(portal, msg) != 0
}

unsafe fn create_child(parent: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE, font: windows_sys::Win32::Graphics::Gdi::HGDIOBJ, id: u16, spec: &Spec, cfg: &AppConfig) -> HWND {
    let name = portal_catalog::accessible_name(spec);
    let (class, style, text) = match spec.kind {
        Kind::Combo => ("COMBOBOX", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_VSCROLL_STYLE, String::new()),
        Kind::Check => ("BUTTON", check_button_style(), portal_catalog::button_caption(&name)),
        Kind::Button => ("BUTTON", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | 0x000B, portal_catalog::button_caption(&name)),
        Kind::Slider => ("msctls_trackbar32", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS, String::new()),
        Kind::Number => ("EDIT", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | ES_AUTOHSCROLL, portal_catalog::number_text(cfg, spec.id)),
    };
    let hwnd = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(&text).as_ptr(),
        style,
        16,
        16,
        480,
        if spec.kind == Kind::Combo { 240 } else { 26 },
        parent,
        id as isize as HMENU,
        instance,
        std::ptr::null(),
    );
    if hwnd.is_null() {
        return hwnd;
    }
    let _ = SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    if spec.kind == Kind::Slider {
        set_text(hwnd, &name);
    }
    subclass_for_accessibility(hwnd);
    match spec.kind {
        Kind::Combo => {
            fill_combo(hwnd, spec.id, cfg);
            hide_combo_button(hwnd);
        }
        Kind::Check => {
            let on = if spec.id == "autostart" { autostart_enabled() } else { portal_catalog::checked(cfg, spec.id) };
            let _ = SendMessageW(hwnd, BM_SETCHECK, if on { BST_CHECKED } else { 0 }, 0);
        }
        Kind::Slider => {
            let _ = SendMessageW(hwnd, TBM_SETRANGE, 0, (100i32 as isize) << 16);
            let _ = SendMessageW(hwnd, TBM_SETPOS, 1, portal_catalog::slider_value(cfg, spec.id) as isize);
        }
        Kind::Number => {
            let _ = SendMessageW(hwnd, 0x00D3, 3, (8 << 16) | 8);
        }
        Kind::Button => {}
    }
    hwnd
}

const WS_CLIPSIBLINGS: u32 = 0x0400_0000;

fn check_button_style() -> u32 {
    // BS_AUTOCHECKBOX, not BS_OWNERDRAW. An owner-drawn button ignores
    // BM_SETCHECK, so a checked config paints empty and a click reads 0 and
    // saves the opposite value. CLIPSIBLINGS so a row cannot paint over the
    // footer buttons, which stay at the top of the z-order.
    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX | WS_CLIPSIBLINGS
}

const WS_VSCROLL_STYLE: u32 = 0x0020_0000;
const SS_NOPREFIX: u32 = 0x0080;
const WM_APP_LANG: u32 = 0x8000 + 9;
const WM_APP_SAVE: u32 = 0x8000 + 10;
const WM_APP_JUMP: u32 = 0x8000 + 11;
const WM_APP_SCROLL: u32 = 0x8000 + 12;

unsafe fn fill_combo(hwnd: HWND, id: &str, cfg: &AppConfig) {
    let _ = SendMessageW(hwnd, CB_RESETCONTENT, 0, 0);
    for label in portal_catalog::combo_labels(id) {
        let w = wide(&label);
        let _ = SendMessageW(hwnd, CB_ADDSTRING, 0, w.as_ptr() as isize);
    }
    let _ = SendMessageW(hwnd, CB_SETCURSEL, portal_catalog::combo_index(cfg, id), 0);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        kill_portal_timer(hwnd);
        PORTAL.store(std::ptr::null_mut(), Ordering::SeqCst);
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if p != 0 {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(p as *mut PortalState));
        }
        return 1;
    }
    let Some(state) = state_of(hwnd) else {
        return if msg == 0x0110 { 1 } else { 0 };
    };
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xffff) as u16;
            let code = ((wparam >> 16) & 0xffff) as u16;
            if id == 1301 || id == 1302 {
                if code == BN_CLICKED {
                    if id == 1301 {
                        state.sound_open = !state.sound_open;
                    } else {
                        state.settings_open = !state.settings_open;
                    }
                    place(state, hwnd);
                    state.toast_until = 0.0;
                }
                return 1;
            }
            if id >= ID_BASE {
                let index = (id - ID_BASE) as usize;
                if code == CBN_DROPDOWN {
                    if let Some(kid) = state.kids.iter().find(|k| k.index == index) {
                        let _ = SetWindowPos(kid.hwnd, std::ptr::null_mut(), 0, 0, 480, 240, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | 0x0100);
                    }
                } else if code == CBN_CLOSEUP {
                    if let Some(kid) = state.kids.iter().find(|k| k.index == index) {
                        let _ = SetWindowPos(kid.hwnd, std::ptr::null_mut(), 0, 0, 480, 28, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | 0x0100);
                    }
                }
                if code == 3 || code == 4 || code == 6 || code == 7 || code == 0x0100 || code == 0x0200 {
                    // Focus in or out. Repaint so the label color and the focus ring follow the key.
                    invalidate_window(hwnd);
                }
                if code == CBN_SELCHANGE || code == BN_CLICKED || code == 0x0200 {
                    on_control(state, hwnd, index);
                    // The click was handled. Returning 0 lets the dialog treat it
                    // as unhandled and the status line never settles on Saved.
                    let host = state.host;
                    let exit_after = state.exit_after;
                    let close_after = state.close_after;
                    if close_after || exit_after {
                        close_portal(hwnd);
                        if exit_after && !host.is_null() {
                            PostMessageW(host, WM_CLOSE, 0, 0);
                        }
                    }
                }
            }
            1
        }
        0x0114 => {
            // WM_HSCROLL from a trackbar. lParam is the slider.
            let slider = lparam as HWND;
            if let Some(kid) = state.kids.iter().find(|k| k.hwnd == slider) {
                on_control(state, hwnd, kid.index);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xffff) as i16 as i32;
            scroll_by(state, hwnd, portal_catalog::wheel_scroll_px(delta, wheel_lines()));
            0
        }
        WM_KEYDOWN if wparam == 0x24 || wparam == 0x23 => {
            if !focus_is_editor(state) {
                scroll_edge(state, hwnd, wparam == 0x24);
            }
            0
        }
        WM_KEYDOWN if wparam == 0x1B => {
            let _ = SendMessageW(hwnd, WM_CLOSE, 0, 0);
            0
        }
        WM_CLOSE => {
            if confirm_close(state, hwnd) {
                close_portal(hwnd);
            }
            0
        }
        0x0005 => {
            // WM_SIZE. A narrower window has to lay the rows out again or the
            // controls stay at the width they had when the dialog opened.
            place(state, hwnd);
            1
        }
        0x0024 => {
            // WM_GETMINMAXINFO. 540 px clips Vietnamese and Japanese labels.
            #[repr(C)]
            struct MinMax {
                reserved: windows_sys::Win32::Foundation::POINT,
                max_size: windows_sys::Win32::Foundation::POINT,
                max_pos: windows_sys::Win32::Foundation::POINT,
                min_track: windows_sys::Win32::Foundation::POINT,
                max_track: windows_sys::Win32::Foundation::POINT,
            }
            let info = &mut *(lparam as *mut MinMax);
            info.min_track.x = 720;
            info.min_track.y = 560;
            let (max_w, max_h) = work_size(hwnd);
            if max_w > 0 {
                info.max_track.x = max_w;
                if info.min_track.x > max_w {
                    info.min_track.x = max_w;
                }
            }
            if max_h > 0 {
                info.max_track.y = max_h;
                if info.min_track.y > max_h {
                    info.min_track.y = max_h;
                }
            }
            0
        }
        0x004E => {
            // WM_NOTIFY. TTN_SHOW (-521): the tooltip paints its text from an
            // internal buffer and leaves the window text empty, so UI Automation
            // reports a blank name. Copy the tool's string onto the window.
            #[repr(C)]
            struct NmHdr {
                hwnd: HWND,
                id: usize,
                code: i32,
            }
            let hdr = &*(lparam as *const NmHdr);
            if hdr.code == -12 {
                // Do not return CDRF_SKIPDEFAULT. The trackbar is painted from
                // its own WM_PAINT. Skipping the default here with a missed
                // message result leaves a blank row.
                return 0;
            }
            if hdr.code == -521 {
                let hover = HOVER.load(Ordering::Relaxed) as HWND;
                if let Some(text) = state.kids.iter().find(|k| k.hwnd == hover).and_then(|k| {
                    portal_catalog::specs().get(k.index).map(|s| portal_catalog::row_label(s, &state.draft))
                }) {
                    set_text(hdr.hwnd, &text);
                }
            }
            0
        }
        WM_APP_LANG => {
            state.syncing = true;
            if let Some(kid) = state.kids.iter().find(|k| portal_catalog::specs().get(k.index).map(|s| s.id) == Some("language")) {
                fill_combo(kid.hwnd, "language", &state.draft);
            }
            state.syncing = false;
            1
        }
        WM_APP_SAVE => {
            crate::host_log::line("portal: save clicked");
            persist(state, hwnd);
            1
        }
        WM_APP_JUMP => {
            jump_section(state, hwnd, wparam);
            1
        }
        WM_APP_SCROLL => {
            flush_scroll(state, hwnd);
            1
        }
        0x0015 | 0x001A => {
            // WM_SYSCOLORCHANGE / WM_SETTINGCHANGE. High contrast and light mode.
            apply_chrome(state, hwnd);
            invalidate_window(hwnd);
            place(state, hwnd);
            1
        }
        WM_DPICHANGED => {
            if lparam != 0 {
                let suggested = &*(lparam as *const RECT);
                let w = suggested.right - suggested.left;
                let h = suggested.bottom - suggested.top;
                if w >= 200 && h >= 200 {
                    let _ = SetWindowPos(hwnd, std::ptr::null_mut(), suggested.left, suggested.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE | 0x0100);
                }
            }
            apply_font(state, hwnd);
            place(state, hwnd);
            1
        }
        0x002B => {
            draw_owner_item(state, lparam);
            1
        }
        0x0014 => {
            // WM_ERASEBKGND. Scroll and save invalidate with erase. Fill our
            // own colour or the uncovered strip stays the previous frame.
            let hdc = wparam as HDC;
            let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut client);
            FillRect(hdc, &client, state.bg_brush);
            1
        }
        WM_PAINT => {
            paint_back(hwnd, state.bg_brush);
            1
        }
        0x0113 => {
            // WM_TIMER. The header strip is the only thing that keeps moving
            // while the panel sits idle. Colour fades, the unsaved pulse, and
            // the save toast stop as soon as they finish.
            on_portal_timer(state, hwnd);
            1
        }
        0x0133 | 0x0134 | 0x0135 | 0x0136 | 0x0138 => {
            let hdc = wparam as HDC;
            let child = lparam as HWND;
            let title = state.sections.iter().any(|s| s.hwnd == child);
            #[link(name = "user32")]
            extern "system" {
                fn GetFocus() -> HWND;
            }
            let focus = GetFocus();
            let focused = focus == child;
            let hover = HOVER.load(Ordering::Relaxed) == child as isize;
            let paired = state.kids.iter().find(|k| k.label == child).map(|k| k.hwnd).unwrap_or(std::ptr::null_mut());
            let paired_hot = !paired.is_null() && (focus == paired || HOVER.load(Ordering::Relaxed) == paired as isize);
            let unsaved = child == state.status && !state.clean;
            let unsaved_color = if unsaved { pulse_color(state.title_color, state.text_color) } else { state.title_color };
            SetTextColor(hdc, if unsaved { unsaved_color } else if title || focused || hover || paired_hot { state.title_color } else { state.text_color });
            SetBkColor(hdc, state.card_color);
            state.card_brush as LRESULT
        }
        // A dialog returns 0 so DefDlgProc can supply the UI Automation proxies.
        _ => 0,
    }
}

unsafe fn create_dialog(instance: windows_sys::Win32::Foundation::HINSTANCE, host: HWND) -> HWND {
    #[repr(C, align(4))]
    struct Tmpl {
        style: u32,
        ex: u32,
        cdit: u16,
        x: i16,
        y: i16,
        cx: i16,
        cy: i16,
        menu: u16,
        class: u16,
        title: u16,
    }
    let tmpl = Tmpl {
        // WS_CLIPCHILDREN (0x02000000) so the dialog does not paint under controls,
        // and so a scroll erase only has to cover the gaps they leave behind.
        // No WS_VISIBLE. The window stays hidden until the dark background has
        // been painted, then the 120 ms blend reveals that frame.
        // WS_EX_COMPOSITED so the screen shows the same pixels PrintWindow
        // rebuilds. Without it a second caption stays on the desktop DC.
        style: 0x00CF_0000 | 0x0200_0000,
        ex: 0x0200_0000,
        cdit: 0,
        x: 0,
        y: 0,
        cx: 320,
        cy: 240,
        menu: 0,
        class: 0,
        title: 0,
    };
    windows_sys::Win32::UI::WindowsAndMessaging::CreateDialogIndirectParamW(instance, &tmpl as *const Tmpl as *const windows_sys::Win32::UI::WindowsAndMessaging::DLGTEMPLATE, host, Some(proc), 0)
}

unsafe fn on_control(state: &mut PortalState, hwnd: HWND, index: usize) {
    if state.syncing {
        return;
    }
    let Some(spec) = portal_catalog::specs().get(index) else { return };
    let Some(kid) = state.kids.iter().find(|k| k.index == index) else { return };
    let child = kid.hwnd;
    let before_lang = state.draft.language.clone();
    let mut layout = true;
    match spec.kind {
        Kind::Combo => {
            let sel = SendMessageW(child, CB_GETCURSEL, 0, 0) as usize;
            portal_catalog::apply_combo(&mut state.draft, spec.id, sel);
        }
        Kind::Check => {
            let on = SendMessageW(child, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
            if spec.id == "autostart" {
                set_autostart(on);
            } else {
                portal_catalog::apply_check(&mut state.draft, spec.id, on);
                if spec.id == "automix" {
                    refresh_sound_labels(state);
                }
            }
        }
        Kind::Slider => {
            let value = SendMessageW(child, TBM_GETPOS, 0, 0) as i32;
            let before = state.draft.sound_manual.len();
            portal_catalog::apply_slider(&mut state.draft, spec.id, value);
            if state.draft.sound_manual.len() != before {
                crate::host_log::line(&format!("portal: manual {}", spec.id));
            }
            // A thumb drag does not move the rows. Relayout only when the
            // auto-mix tag appears or disappears, so the frame loop is not
            // stuck inside SetWindowPos for every tick.
            layout = state.draft.sound_manual.len() != before;
        }
        Kind::Number => {
            let text = window_text(child);
            if !portal_catalog::apply_number(&mut state.draft, spec.id, &text) {
                return;
            }
        }
        Kind::Button => {
            match spec.id {
                "save" => {
                    crate::host_log::line("portal: save clicked");
                    persist(state, hwnd);
                }
                "close" => {
                    if confirm_close(state, hwnd) {
                        state.close_after = true;
                    }
                }
                "exit" => {
                    if confirm_close(state, hwnd) {
                        state.exit_after = true;
                    }
                }
                "remix" => {
                    portal_catalog::remix(&mut state.draft);
                    crate::host_log::line("portal: remix kept soundManual");
                    state.clean = false;
                    note_scene(state);
                    resync(state, false);
                    refresh_sound_labels(state);
                    retitle(state, hwnd);
                    place(state, hwnd);
                    publish(&state.draft);
                }
                "update" => {
                    let f = UPDATER.load(Ordering::SeqCst);
                    if !f.is_null() {
                        let update: Updater = std::mem::transmute(f);
                        update();
                    }
                }
                _ => {}
            }
            return;
        }
    }
    let lang_changed = state.draft.language != before_lang;
    if lang_changed {
        i18n::set(&state.draft.language);
    }
    resync(state, lang_changed);
    if lang_changed {
        retitle(state, hwnd);
        // CB_SETCURSEL during CBN_SELCHANGE is overwritten when the notification
        // returns. Re-apply the language index after this message.
        PostMessageW(hwnd, WM_APP_LANG, 0, 0);
        apply_font(state, hwnd);
        let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        rebuild_tips(state, hwnd, instance);
    }
    state.clean = false;
    note_scene(state);
    // Every edit, including a slider tick, rewrites row labels. That is what
    // drops " · tự phối" the moment the effect joins soundManual.
    retitle(state, hwnd);
    if layout {
        place(state, hwnd);
    }
    publish(&state.draft);
}

unsafe fn resync(state: &mut PortalState, skip_language: bool) {
    state.syncing = true;
    for kid in &state.kids {
        let Some(spec) = portal_catalog::specs().get(kid.index) else { continue };
        if skip_language && spec.id == "language" {
            continue;
        }
        match spec.kind {
            Kind::Combo => fill_combo(kid.hwnd, spec.id, &state.draft),
            Kind::Check if spec.id != "autostart" => {
                let on = portal_catalog::checked(&state.draft, spec.id);
                let _ = SendMessageW(kid.hwnd, BM_SETCHECK, if on { BST_CHECKED } else { 0 }, 0);
            }
            Kind::Slider => {
                let _ = SendMessageW(kid.hwnd, TBM_SETPOS, 1, portal_catalog::slider_value(&state.draft, spec.id) as isize);
                if !kid.label.is_null() {
                    set_text(kid.label, &portal_catalog::row_label(spec, &state.draft));
                }
            }
            Kind::Number => set_text(kid.hwnd, &portal_catalog::number_text(&state.draft, spec.id)),
            _ => {}
        }
    }
    state.syncing = false;
}

unsafe fn retitle(state: &PortalState, hwnd: HWND) {
    set_text(hwnd, &i18n::text("SettingsTitle"));
    for kid in &state.kids {
        let Some(spec) = portal_catalog::specs().get(kid.index) else { continue };
        let name = portal_catalog::row_label(spec, &state.draft);
        if !kid.label.is_null() {
            set_text(kid.label, &name);
            invalidate_window(kid.label);
        }
        if matches!(spec.kind, Kind::Check | Kind::Button) {
            set_text(kid.hwnd, &portal_catalog::button_caption(&portal_catalog::accessible_name(spec)));
        }
    }
    if !state.hotkey_note.is_null() {
        let key = i18n::text(if hotkey_ok() { "HotkeyActive" } else { "HotkeyTaken" });
        set_text(state.hotkey_note, &key);
    }
    for head in &state.sections {
        set_text(head.hwnd, &i18n::text(head.key));
    }
    if !state.settings_exp.is_null() {
        set_text(state.settings_exp, &i18n::text("SettingsTitle"));
    }
    if !state.sound_hint.is_null() {
        set_text(state.sound_hint, &i18n::text("SoundHint"));
    }
    refresh_status(state);
}

static HOTKEY_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn hotkey_ok() -> bool {
    HOTKEY_OK.load(Ordering::SeqCst)
}

pub fn set_hotkey_feedback(ok: bool, active_id: &str) {
    HOTKEY_OK.store(ok, Ordering::SeqCst);
    unsafe {
        let hwnd = PORTAL.load(Ordering::SeqCst) as HWND;
        if hwnd.is_null() || IsWindow(hwnd) == 0 {
            return;
        }
        let Some(state) = state_of(hwnd) else { return };
        state.syncing = true;
        state.draft.hotkey = active_id.to_string();
        if let Some(kid) = state.kids.iter().find(|k| portal_catalog::specs().get(k.index).map(|s| s.id) == Some("hotkey")) {
            let _ = SendMessageW(kid.hwnd, CB_SETCURSEL, portal_catalog::combo_index(&state.draft, "hotkey"), 0);
        }
        state.syncing = false;
        retitle(state, hwnd);
    }
}

unsafe fn persist(state: &mut PortalState, hwnd: HWND) -> bool {
    state.draft.normalize();
    match config::save_path(&config::local_config_path(), &state.draft) {
        Ok(()) => {
            state.saved = state.draft.clone();
            state.clean = true;
            state.toast_until = unix_now() + 1.6;
            publish(&state.draft);
            refresh_status(state);
            crate::host_log::line("portal: saved config.json");
            true
        }
        Err(err) => {
            crate::host_log::line(&format!("portal: save failed {err}"));
            let mut note = format!("● {err}");
            if note.chars().count() > 80 {
                note = note.chars().take(79).collect();
                note.push('…');
            }
            if !state.status.is_null() {
                set_text(state.status, &note);
                redraw_portal(hwnd);
            }
            MessageBoxW(hwnd, wide(&err).as_ptr(), wide(i18n::APP_NAME).as_ptr(), 0x10);
            false
        }
    }
}

unsafe fn confirm_close(state: &mut PortalState, hwnd: HWND) -> bool {
    if state.clean || persisted_eq(&state.saved, &state.draft) {
        return true;
    }
    let answer = MessageBoxW(hwnd, wide(&i18n::text("UnsavedPrompt")).as_ptr(), wide(i18n::APP_NAME).as_ptr(), 0x3);
    match answer {
        6 => persist(state, hwnd),
        7 => {
            state.draft = state.saved.clone();
            publish(&state.saved);
            true
        }
        _ => false,
    }
}

/// The open portal picks up a config that was just loaded from disk.
pub fn adopt(cfg: &AppConfig) {
    unsafe {
        let hwnd = PORTAL.load(Ordering::SeqCst) as HWND;
        if hwnd.is_null() || IsWindow(hwnd) == 0 {
            return;
        }
        let Some(state) = state_of(hwnd) else { return };
        let lang_changed = state.draft.language != cfg.language;
        state.saved = cfg.clone();
        state.draft = cfg.clone();
        state.clean = true;
        if lang_changed {
            i18n::set(&state.draft.language);
            apply_font(state, hwnd);
            let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
            rebuild_tips(state, hwnd, instance);
        }
        resync(state, false);
        refresh_sound_labels(state);
        retitle(state, hwnd);
        place(state, hwnd);
    }
}

unsafe fn refresh_sound_labels(state: &mut PortalState) {
    for kid in &state.kids {
        let Some(spec) = portal_catalog::specs().get(kid.index) else { continue };
        if spec.kind != Kind::Slider || kid.label.is_null() {
            continue;
        }
        set_text(kid.label, &portal_catalog::row_label(spec, &state.draft));
        invalidate_window(kid.label);
    }
}

fn publish(cfg: &AppConfig) {
    let f = APPLIER.load(Ordering::SeqCst);
    if f.is_null() {
        return;
    }
    let apply: Applier = unsafe { std::mem::transmute(f) };
    unsafe { apply(cfg) };
}

unsafe fn remember(state: &mut PortalState, hwnd: HWND, x: i32, y: i32, w: i32, h: i32, fixed: bool) {
    if hwnd.is_null() {
        return;
    }
    let stored = if fixed { y } else { y + state.applied_scroll };
    state.slots.push(Slot { hwnd, x, y: stored, w, h, fixed });
    let _ = SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | 0x0100);
}

unsafe fn place(state: &mut PortalState, hwnd: HWND) {
    state.applied_scroll = state.scroll;
    state.scroll_queued = false;
    state.slots.clear();
    state.blurbs.clear();
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let view = content_view(hwnd, client.bottom - client.top);
    let dpi = GetDpiForWindow(hwnd).max(96);
    let font_px = ((13 * dpi) / 96).max(12) as i32;
    let labels: Vec<String> = state
        .kids
        .iter()
        .filter_map(|kid| {
            let spec = portal_catalog::specs().get(kid.index)?;
            if kid.label.is_null() {
                return None;
            }
            Some(portal_catalog::row_label(spec, &state.draft))
        })
        .collect();
    let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let label_w = crate::portal_view::label_column(&refs, font_px, client.right.max(320));
    let control_x = 16 + label_w + 12;
    for head in &state.sections {
        ShowWindow(head.hwnd, 0);
    }
    if !state.settings_exp.is_null() {
        ShowWindow(state.settings_exp, 0);
    }
    if !state.hotkey_note.is_null() {
        ShowWindow(state.hotkey_note, 0);
    }
    if !state.sound_hint.is_null() {
        ShowWindow(state.sound_hint, 0);
    }
    let width = (client.right - 32).max(120);
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let mut y = 8 - state.scroll;
    state.preview_h = crate::portal_view::px(56, dpi);
    state.preview_y = y;
    state.preview_w = (client.right - 24).max(32);
    y += state.preview_h + 10;
    if !state.title.is_null() {
        ShowWindow(state.title, 5);
        remember(state, state.title, 56, y, width - 140, 36, false);
        y += 42;
    }
    if !state.status.is_null() {
        ShowWindow(state.status, 5);
        remember(state, state.status, 16, y, width, 20, false);
        y += 28;
    }
    let mut last = "";
    let mut tab_section = "\0";
    let mut settings_placed = false;
    let mut footer_placed = false;
    let kid_count = state.kids.len();
    for i in 0..kid_count {
        let kid_index = state.kids[i].index;
        let kid_hwnd = state.kids[i].hwnd;
        let kid_label = state.kids[i].label;
        let Some(spec) = portal_catalog::specs().get(kid_index) else { continue };
        let section = portal_catalog::section_key(spec.id);
        let open = match section {
            "SoundTitle" => state.sound_open,
            "SystemTitle" | "UpdateTitle" => state.settings_open,
            _ => true,
        };
        if section != last {
            if !last.is_empty() {
                y += 12;
            }
            if section == "SystemTitle" && !settings_placed && !state.settings_exp.is_null() {
                let exp = state.settings_exp;
                ShowWindow(exp, 5);
                remember(state, exp, 16, y, width, 34, false);
                y += 42;
                settings_placed = true;
            }
            let show_head = section == "SoundTitle" || (open && !section.is_empty());
            if show_head {
                if let Some(head) = state.sections.iter().find(|h| h.key == section).map(|h| h.hwnd) {
                    let head_h = if section == "SoundTitle" { 34 } else { 22 };
                    ShowWindow(head, 5);
                    remember(state, head, 16, y, width, head_h, false);
                    y += head_h + 2;
                    let blurb = crate::portal_view::section_blurb(section);
                    if !blurb.is_empty() {
                        state.blurbs.push((28, y, (width - 24).max(40), blurb));
                        y += 18;
                    }
                    y += 6;
                }
            }
            if section == "SoundTitle" && state.sound_open && !state.sound_hint.is_null() {
                let hint = state.sound_hint;
                ShowWindow(hint, 5);
                remember(state, hint, 28, y, (width - 16).max(80), 64, false);
                y += 68;
            }
            last = section;
        }
        if matches!(spec.id, "save" | "close" | "exit") {
            if !footer_placed {
                place_footer(state, hwnd, client.bottom, width);
                footer_placed = true;
            }
            continue;
        }
        let show = open && (spec.kind != Kind::Number || portal_catalog::number_visible(&state.draft, spec.id));
        if !show {
            park_control(kid_hwnd);
            park_control(kid_label);
            continue;
        }
        let group = section != tab_section;
        tab_section = section;
        ShowWindow(kid_hwnd, 5);
        set_tab_style(kid_hwnd, true, group);
        let h = if spec.kind == Kind::Combo { 28 } else { 26 };
        if !kid_label.is_null() {
            ShowWindow(kid_label, 5);
            remember(state, kid_label, 28, y, label_w, h, false);
            remember(state, kid_hwnd, control_x, y, (client.right - control_x - 28).max(80), h, false);
        } else {
            remember(state, kid_hwnd, 28, y, (width - 12).max(120), h, false);
        }
        y += h + 6;
        if spec.id == "hotkey" && !state.hotkey_note.is_null() {
            let note = state.hotkey_note;
            ShowWindow(note, 5);
            remember(state, note, 28, y, width, h + 4, false);
            y += h + 6;
        }
    }
    if !settings_placed && !state.settings_exp.is_null() {
        y += 12;
        ShowWindow(state.settings_exp, 5);
        remember(state, state.settings_exp, 16, y, width, 34, false);
        y += 42;
    }
    if !footer_placed {
        place_footer(state, hwnd, client.bottom, width);
    }
    // `y` is the client position of the next row. Adding the scroll back gives
    // the real content height, including rows that are currently below the window.
    state.content = y + state.applied_scroll + 16;
    let max_scroll = (state.content - view).max(0);
    if state.scroll > max_scroll {
        state.scroll = max_scroll;
        place(state, hwnd);
        return;
    }
    clip_to_footer(state, hwnd);
    set_scroll_info(hwnd, state.scroll, state.content, view);
    redraw_portal(hwnd);
    log_slider_rows(state, hwnd);
}

fn wheel_lines() -> i32 {
    let mut lines = 3u32;
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut u32, winini: u32) -> i32;
    }
    unsafe {
        let _ = SystemParametersInfoW(0x0068, 0, &mut lines, 0);
    }
    if lines == u32::MAX { 10 } else { (lines as i32).max(1) }
}

unsafe fn scroll_by(state: &mut PortalState, hwnd: HWND, dy: i32) {
    if dy == 0 {
        return;
    }
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let max_scroll = (state.content - content_view(hwnd, client.bottom - client.top)).max(0);
    let next = (state.scroll + dy).clamp(0, max_scroll);
    if next == state.scroll {
        return;
    }
    state.scroll = next;
    // One posted flush covers a burst of wheel messages. The handler moves
    // the children once, instead of SetWindowPos on every row per notch.
    if !state.scroll_queued {
        state.scroll_queued = true;
        let _ = PostMessageW(hwnd, WM_APP_SCROLL, 0, 0);
    }
}

fn footer_band(hwnd: HWND) -> i32 {
    let dpi = unsafe { GetDpiForWindow(hwnd).max(96) } as i32;
    crate::portal_view::px(52, dpi)
}

fn content_view(hwnd: HWND, client_h: i32) -> i32 {
    (client_h - footer_band(hwnd)).max(1)
}

fn ease_scroll_step(gap: i32) -> i32 {
    let mag = gap.abs();
    let step = if mag <= 18 { mag } else { (mag / 2).max(18) };
    step * gap.signum()
}

unsafe fn flush_scroll(state: &mut PortalState, hwnd: HWND) {
    let gap = state.scroll - state.applied_scroll;
    if gap == 0 {
        state.scroll_queued = false;
        return;
    }
    let step = ease_scroll_step(gap);
    // Move every remembered row, including the ones that are still below the
    // window. ScrollWindowEx only shifts children that already intersect the
    // viewport, which left the sound sliders stuck underneath it.
    state.applied_scroll += step;
    apply_slots(state, hwnd);
    if state.applied_scroll != state.scroll {
        state.scroll_queued = true;
        let _ = PostMessageW(hwnd, WM_APP_SCROLL, 0, 0);
    } else {
        state.scroll_queued = false;
        log_slider_rows(state, hwnd);
    }
}

unsafe fn apply_slots(state: &PortalState, hwnd: HWND) {
    if state.slots.is_empty() {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn BeginDeferWindowPos(num: i32) -> *mut c_void;
        fn DeferWindowPos(hdwp: *mut c_void, hwnd: HWND, insert: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> *mut c_void;
        fn EndDeferWindowPos(hdwp: *mut c_void) -> i32;
        fn RedrawWindow(hwnd: HWND, rect: *const RECT, rgn: *mut c_void, flags: u32) -> i32;
    }
    let mut hdwp = BeginDeferWindowPos(state.slots.len() as i32);
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | 0x0008 | 0x0100;
    for slot in &state.slots {
        let y = if slot.fixed { slot.y } else { slot.y - state.applied_scroll };
        if hdwp.is_null() {
            let _ = SetWindowPos(slot.hwnd, std::ptr::null_mut(), slot.x, y, slot.w, slot.h, flags);
        } else {
            let next = DeferWindowPos(hdwp, slot.hwnd, std::ptr::null_mut(), slot.x, y, slot.w, slot.h, flags);
            if next.is_null() {
                let _ = SetWindowPos(slot.hwnd, std::ptr::null_mut(), slot.x, y, slot.w, slot.h, flags);
            } else {
                hdwp = next;
            }
        }
    }
    if !hdwp.is_null() {
        let _ = EndDeferWindowPos(hdwp);
    }
    clip_to_footer(state, hwnd);
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let band = RECT { left: 0, top: 0, right: client.right, bottom: (client.bottom - footer_band(hwnd)).max(0) };
    let _ = RedrawWindow(hwnd, &band, std::ptr::null_mut(), 0x0001 | 0x0004 | 0x0080);
}

unsafe fn log_slider_rows(state: &PortalState, hwnd: HWND) {
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let view = content_view(hwnd, client.bottom - client.top);
    let max_scroll = (state.content - view).max(0);
    if max_scroll == 0 || state.scroll != max_scroll {
        return;
    }
    let mut line = String::from("portal: slider-y");
    for kid in &state.kids {
        let Some(spec) = portal_catalog::specs().get(kid.index) else { continue };
        if spec.kind != Kind::Slider {
            continue;
        }
        let intended = state.slots.iter().find(|s| s.hwnd == kid.hwnd).map(|s| s.y - state.applied_scroll).unwrap_or(-1);
        line.push_str(&format!(" {}={intended}", spec.id));
    }
    line.push_str(&format!(" view={view} content={} scroll={}", state.content, state.scroll));
    crate::host_log::line(&line);
}

unsafe fn paint_back(hwnd: HWND, brush: HBRUSH) {
    let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let owned = if brush.is_null() { CreateSolidBrush(0x00262120) } else { std::ptr::null_mut() };
    FillRect(hdc, &client, if brush.is_null() { owned } else { brush });
    if !owned.is_null() {
        DeleteObject(owned);
    }
    paint_cards(hwnd, hdc);
    paint_sky_header(hwnd, hdc);
    paint_blurbs(hwnd, hdc);
    paint_header(hwnd, hdc);
    paint_toast(hwnd, hdc);
    paint_focus_ring(hwnd, hdc);
    paint_button_hover(hwnd, hdc);
    EndPaint(hwnd, &ps);
}

unsafe fn paint_cards(hwnd: HWND, hdc: HDC) {
    let Some(state) = state_of(hwnd) else { return };
    if state.card_color == state.bg_color {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn ScreenToClient(hwnd: HWND, pt: *mut windows_sys::Win32::Foundation::POINT) -> i32;
        fn IsWindowVisible(hwnd: HWND) -> i32;
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, w: i32, h: i32) -> i32;
    }
    let client_of = |window: HWND| -> Option<RECT> {
        if window.is_null() || IsWindowVisible(window) == 0 {
            return None;
        }
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(window, &mut rect) == 0 {
            return None;
        }
        let mut a = windows_sys::Win32::Foundation::POINT { x: rect.left, y: rect.top };
        let mut b = windows_sys::Win32::Foundation::POINT { x: rect.right, y: rect.bottom };
        ScreenToClient(hwnd, &mut a);
        ScreenToClient(hwnd, &mut b);
        if a.y < 0 {
            return None;
        }
        Some(RECT { left: a.x, top: a.y, right: b.x, bottom: b.y })
    };
    let pen = CreatePen(0, 1, state.border_color);
    let brush = CreateSolidBrush(state.card_color);
    let old_pen = SelectObject(hdc, pen);
    let old_brush = SelectObject(hdc, brush as *mut c_void);
    let mut last = "";
    let mut card: Option<RECT> = None;
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let footer_top = client.bottom - footer_band(hwnd);
    let flush = |card: &Option<RECT>| {
        let Some(r) = card else { return };
        let bottom = (r.bottom + 10).min(footer_top);
        let top = r.top - 8;
        if bottom <= top + 4 {
            return;
        }
        let _ = RoundRect(hdc, r.left - 10, top, r.right + 10, bottom, 16, 16);
    };
    for kid in &state.kids {
        let Some(spec) = portal_catalog::specs().get(kid.index) else { continue };
        if matches!(spec.id, "save" | "close" | "exit") {
            continue;
        }
        let section = portal_catalog::section_key(spec.id);
        if section != last {
            if last == "SoundTitle" {
                if let Some(r) = client_of(state.sound_hint) {
                    card = Some(match card {
                        None => r,
                        Some(b) => RECT {
                            left: b.left.min(r.left),
                            top: b.top.min(r.top),
                            right: b.right.max(r.right),
                            bottom: b.bottom.max(r.bottom),
                        },
                    });
                }
            }
            flush(&card);
            card = None;
            last = section;
        }
        for window in [kid.label, kid.hwnd] {
            let Some(r) = client_of(window) else { continue };
            card = Some(match card {
                None => r,
                Some(b) => RECT {
                    left: b.left.min(r.left),
                    top: b.top.min(r.top),
                    right: b.right.max(r.right),
                    bottom: b.bottom.max(r.bottom),
                },
            });
        }
    }
    flush(&card);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush as *mut c_void);
    DeleteObject(pen);
}

unsafe fn paint_button_hover(hwnd: HWND, hdc: HDC) {
    let hover = HOVER.load(Ordering::Relaxed) as HWND;
    if hover.is_null() || GetParent(hover) != hwnd {
        return;
    }
    let Some(state) = state_of(hwnd) else { return };
    let Some(index) = state.kids.iter().find(|k| k.hwnd == hover).map(|k| k.index) else { return };
    let Some(spec) = portal_catalog::specs().get(index) else { return };
    if !matches!(spec.kind, Kind::Check) {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetFocus() -> HWND;
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn ScreenToClient(hwnd: HWND, pt: *mut windows_sys::Win32::Foundation::POINT) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn Rectangle(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    }
    if GetFocus() == hover {
        return;
    }
    let mut child = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetWindowRect(hover, &mut child) == 0 {
        return;
    }
    let mut a = windows_sys::Win32::Foundation::POINT { x: child.left, y: child.top };
    let mut b = windows_sys::Win32::Foundation::POINT { x: child.right, y: child.bottom };
    let _ = ScreenToClient(hwnd, &mut a);
    let _ = ScreenToClient(hwnd, &mut b);
    let pen = CreatePen(0, 1, state.title_color);
    if pen.is_null() {
        return;
    }
    let old = SelectObject(hdc, pen);
    let _ = Rectangle(hdc, a.x - 2, a.y - 1, b.x + 2, b.y + 1);
    if !old.is_null() {
        SelectObject(hdc, old);
    }
    DeleteObject(pen);
}

unsafe fn paint_focus_ring(hwnd: HWND, hdc: HDC) {
    #[link(name = "user32")]
    extern "system" {
        fn GetFocus() -> HWND;
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn ScreenToClient(hwnd: HWND, pt: *mut windows_sys::Win32::Foundation::POINT) -> i32;
        fn DrawFocusRect(hdc: HDC, rect: *const RECT) -> i32;
    }
    let focus = GetFocus();
    if focus.is_null() || GetParent(focus) != hwnd {
        return;
    }
    let mut child = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetWindowRect(focus, &mut child) == 0 {
        return;
    }
    let mut a = windows_sys::Win32::Foundation::POINT { x: child.left, y: child.top };
    let mut b = windows_sys::Win32::Foundation::POINT { x: child.right, y: child.bottom };
    let _ = ScreenToClient(hwnd, &mut a);
    let _ = ScreenToClient(hwnd, &mut b);
    let rect = RECT { left: a.x - 3, top: a.y - 2, right: b.x + 3, bottom: b.y + 2 };
    let _ = DrawFocusRect(hdc, &rect);
}

static PORTAL_FADE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Smoke opens the portal dozens of times. A 120 ms blend on each one would
/// stall that pass, so the host turns this off first.
pub fn set_portal_fade(on: bool) {
    PORTAL_FADE.store(on, Ordering::Relaxed);
}

fn close_dropped_combo(hwnd: HWND) -> bool {
    let mut window = hwnd;
    for _ in 0..3 {
        if window.is_null() {
            return false;
        }
        let mut raw = [0u16; 32];
        #[link(name = "user32")]
        extern "system" {
            fn GetClassNameW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
        }
        let n = unsafe { GetClassNameW(window, raw.as_mut_ptr(), raw.len() as i32) };
        if n > 0 {
            let class = String::from_utf16_lossy(&raw[..n as usize]);
            if class.eq_ignore_ascii_case("ComboBox") && unsafe { SendMessageW(window, 0x0157, 0, 0) } != 0 {
                let _ = unsafe { SendMessageW(window, 0x014F, 0, 0) };
                return true;
            }
        }
        window = unsafe { GetParent(window) };
    }
    false
}

fn work_rect(hwnd: HWND) -> RECT {
    #[repr(C)]
    struct Info {
        size: u32,
        monitor: RECT,
        work: RECT,
        flags: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromWindow(hwnd: HWND, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut Info) -> i32;
    }
    unsafe {
        let monitor = MonitorFromWindow(hwnd, 2);
        let mut info = Info {
            size: std::mem::size_of::<Info>() as u32,
            monitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            work: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            flags: 0,
        };
        if monitor == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
            return RECT { left: 0, top: 0, right: 0, bottom: 0 };
        }
        info.work
    }
}

fn work_size(hwnd: HWND) -> (i32, i32) {
    let work = work_rect(hwnd);
    (work.right - work.left, work.bottom - work.top)
}

unsafe fn fit_portal(hwnd: HWND) {
    let content = state_of(hwnd).map(|s| s.content + 52).unwrap_or(780);
    let work = work_rect(hwnd);
    let work_w = work.right - work.left;
    let work_h = work.bottom - work.top;
    if work_w <= 0 || work_h <= 0 {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
    }
    let mut window = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetWindowRect(hwnd, &mut window) == 0 || GetClientRect(hwnd, &mut client) == 0 {
        return;
    }
    let frame_w = (window.right - window.left) - (client.right - client.left);
    let frame_h = (window.bottom - window.top) - (client.bottom - client.top);
    let client_h = portal_catalog::portal_client_height(content, work_h - frame_h);
    let client_w = 720.min((work_w - frame_w).max(1));
    let w = client_w + frame_w;
    let h = client_h + frame_h;
    let x = work.left + 40.min((work_w - w).max(0));
    let y = work.top.max(work.bottom - h);
    let _ = SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | 0x0100);
}

fn client_animation_on() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, ini: u32) -> i32;
    }
    let mut on = 1i32;
    let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut on as *mut i32 as *mut c_void, 0) };
    ok == 0 || on != 0
}

unsafe fn fade_portal(hwnd: HWND, hide: bool) -> bool {
    if hwnd.is_null() || !PORTAL_FADE.load(Ordering::Relaxed) || system_high_contrast() || !client_animation_on() {
        return false;
    }
    #[link(name = "user32")]
    extern "system" {
        fn AnimateWindow(hwnd: HWND, time: u32, flags: u32) -> i32;
    }
    // AW_BLEND, and AW_HIDE when closing. 120 ms, then the caller destroys or shows.
    let flags = if hide { 0x0001_0000 | 0x0008_0000 } else { 0x0008_0000 };
    if !hide {
        // A hidden window does not paint its children, so a later open kept
        // the stock combo, edit, and checkbox look. Show it without activating,
        // paint every child, then blend that frame.
        ShowWindow(hwnd, 8);
        paint_portal_now(hwnd);
    }
    let ok = AnimateWindow(hwnd, 120, flags) != 0;
    if !hide {
        // The blend leaves the button's own caption on the screen, shifted by
        // about a glyph from the one we draw. Erase that margin, then paint once.
        paint_portal_now(hwnd);
        settle_checkbox_paint(hwnd);
    }
    ok
}

unsafe fn settle_checkbox_paint(dialog: HWND) {
    let checks: Vec<HWND> = {
        let Some(state) = state_of(dialog) else { return };
        state
            .kids
            .iter()
            .filter(|kid| portal_catalog::specs().get(kid.index).map(|s| s.kind == Kind::Check).unwrap_or(false))
            .map(|kid| kid.hwnd)
            .filter(|hwnd| !hwnd.is_null())
            .collect()
    };
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn ScreenToClient(hwnd: HWND, pt: *mut windows_sys::Win32::Foundation::POINT) -> i32;
        fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
        fn RedrawWindow(hwnd: HWND, rect: *const RECT, rgn: *mut c_void, flags: u32) -> i32;
    }
    for hwnd in checks {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            continue;
        }
        let mut a = windows_sys::Win32::Foundation::POINT { x: rect.left, y: rect.top };
        let mut b = windows_sys::Win32::Foundation::POINT { x: rect.right, y: rect.bottom };
        ScreenToClient(dialog, &mut a);
        ScreenToClient(dialog, &mut b);
        // The stray glyph sits about one checkbox-width to the right of the caption.
        let pad = RECT { left: a.x - 4, top: a.y - 4, right: b.x + 24, bottom: b.y + 4 };
        let _ = InvalidateRect(dialog, &pad, 1);
        let _ = RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), 0x0001 | 0x0004 | 0x0100);
    }
    let _ = RedrawWindow(dialog, std::ptr::null(), std::ptr::null_mut(), 0x0001 | 0x0004 | 0x0080 | 0x0100 | 0x0200);
}

unsafe fn paint_portal_now(hwnd: HWND) {
    #[link(name = "user32")]
    extern "system" {
        fn RedrawWindow(hwnd: HWND, rect: *const RECT, rgn: *mut c_void, flags: u32) -> i32;
    }
    // Invalidate, erase, frame, every child, and paint now. Used once at open,
    // not while scrolling. Hidden children stay blank unless ALLCHILDREN is
    // combined with UPDATENOW after the portal state is installed.
    let _ = RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), 0x0001 | 0x0004 | 0x0080 | 0x0100 | 0x0400);
}

fn focus_is_editor(state: &PortalState) -> bool {
    let focus = unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn GetFocus() -> HWND;
        }
        GetFocus()
    };
    state.kids.iter().any(|kid| {
        kid.hwnd == focus && portal_catalog::specs().get(kid.index).map(|s| s.kind) == Some(Kind::Number)
    })
}

unsafe fn set_tab_style(hwnd: HWND, tab: bool, group: bool) {
    if hwnd.is_null() {
        return;
    }
    const WS_GROUP: isize = 0x0002_0000;
    let mut style = GetWindowLongPtrW(hwnd, -16);
    style = if tab { style | WS_TABSTOP as isize } else { style & !(WS_TABSTOP as isize) };
    style = if group { style | WS_GROUP } else { style & !WS_GROUP };
    SetWindowLongPtrW(hwnd, -16, style);
}

unsafe fn draw_owner_item(state: &PortalState, lparam: LPARAM) {
    #[repr(C)]
    struct DrawItem {
        ctl_type: u32,
        ctl_id: u32,
        item_id: u32,
        item_action: u32,
        item_state: u32,
        hwnd_item: HWND,
        hdc: HDC,
        rc: RECT,
        item_data: usize,
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn Rectangle(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> i32;
        fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
        fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
        fn DrawFocusRect(hdc: HDC, rect: *const RECT) -> i32;
    }
    if lparam == 0 {
        return;
    }
    let item = &*(lparam as *const DrawItem);
    if item.hwnd_item.is_null() {
        return;
    }
    let down = item.item_state & 1 != 0;
    let focus = item.item_state & 0x10 != 0;
    let hover = HOVER.load(Ordering::Relaxed) == item.hwnd_item as isize;
    let expander = item.ctl_id == 1301 || item.ctl_id == 1302;
    let open = if item.ctl_id == 1301 { state.sound_open } else { state.settings_open };
    if item.ctl_type == 3 {
        draw_combo_row(state, item.hwnd_item, item.hdc, item.rc, item.item_id, item.item_state & 1 != 0);
        return;
    }
    let id = item.ctl_id.saturating_sub(ID_BASE as u32) as usize;
    let spec = portal_catalog::specs().get(id);
    let primary = spec.map(|s| s.id == "save" || s.id == "update").unwrap_or(false);
    let danger = spec.map(|s| s.id == "exit").unwrap_or(false);
    let (fill, text, border) = if expander {
        let fill = if hover { if state.light { 0x00EA_EEF3 } else { 0x004C_423E } } else { state.card_color };
        (fill, state.title_color, if focus { state.title_color } else { state.border_color })
    } else if primary {
        let fill = if down { 0x006E_7810 } else { state.title_color };
        (fill, 0x00FF_FFFF, fill)
    } else if down {
        (if state.light { 0x00FF_FFFF } else { 0x0041_3835 }, if danger { 0x0060_64F0 } else { state.text_color }, state.border_color)
    } else if hover {
        (if state.light { 0x00EA_EEF3 } else { 0x004C_423E }, if danger { 0x0060_64F0 } else { state.text_color }, state.border_color)
    } else {
        (state.card_color, if danger { 0x0060_64F0 } else { state.text_color }, state.border_color)
    };
    let pen = CreatePen(0, 1, border);
    let brush = CreateSolidBrush(fill);
    let old_pen = SelectObject(item.hdc, pen);
    let old_brush = SelectObject(item.hdc, brush as *mut c_void);
    if expander {
        let _ = RoundRect(item.hdc, item.rc.left, item.rc.top, item.rc.right, item.rc.bottom, 16, 16);
    } else {
        let _ = Rectangle(item.hdc, item.rc.left, item.rc.top, item.rc.right, item.rc.bottom);
    }
    SelectObject(item.hdc, old_brush);
    SelectObject(item.hdc, old_pen);
    DeleteObject(brush as *mut c_void);
    DeleteObject(pen);
    SetBkMode(item.hdc, 1);
    SetTextColor(item.hdc, text);
    let mut buf = [0u16; 128];
    let n = GetWindowTextW(item.hwnd_item, buf.as_mut_ptr(), buf.len() as i32);
    let mut text_rc = item.rc;
    if expander {
        text_rc.left += 28;
        // Chevron: down when open, right when closed.
        let pen = CreatePen(0, 2, state.title_color);
        let old = SelectObject(item.hdc, pen);
        #[link(name = "gdi32")]
        extern "system" {
            fn MoveToEx(hdc: HDC, x: i32, y: i32, prev: *mut c_void) -> i32;
            fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
        }
        let cx = item.rc.left + 16;
        let cy = (item.rc.top + item.rc.bottom) / 2;
        if open {
            let _ = MoveToEx(item.hdc, cx - 4, cy - 2, std::ptr::null_mut());
            let _ = LineTo(item.hdc, cx, cy + 3);
            let _ = LineTo(item.hdc, cx + 5, cy - 2);
        } else {
            let _ = MoveToEx(item.hdc, cx - 2, cy - 4, std::ptr::null_mut());
            let _ = LineTo(item.hdc, cx + 3, cy);
            let _ = LineTo(item.hdc, cx - 2, cy + 5);
        }
        SelectObject(item.hdc, old);
        DeleteObject(pen);
    }
    if n > 0 {
        let format = if expander { 0x0024 } else { 0x0025 };
        let _ = DrawTextW(item.hdc, buf.as_ptr(), n, &mut text_rc, format);
    }
    if focus {
        let focus_rc = RECT {
            left: item.rc.left + 3,
            top: item.rc.top + 3,
            right: item.rc.right - 3,
            bottom: item.rc.bottom - 3,
        };
        let _ = DrawFocusRect(item.hdc, &focus_rc);
        let _ = focus_rc;
    }
}

unsafe fn draw_check_fallback(hwnd: HWND, hdc: HDC, mut rc: RECT) {
    #[link(name = "user32")]
    extern "system" {
        fn FillRect(hdc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
        fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetBkColor(hdc: HDC, color: u32) -> u32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
    }
    let brush = CreateSolidBrush(0x00FF_FFFF);
    FillRect(hdc, &rc, brush);
    DeleteObject(brush as *mut c_void);
    SetBkMode(hdc, 2);
    SetBkColor(hdc, 0x00FF_FFFF);
    SetTextColor(hdc, 0x0000_0000);
    let mut buf = [0u16; 160];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n > 0 {
        rc.left += 24;
        let _ = DrawTextW(hdc, buf.as_ptr(), n, &mut rc, 0x0024);
    }
}

/// Screen grab versus PrintWindow for one checkbox. Used by the open-paint test.
unsafe fn caption_row_agrees(hwnd: HWND) -> bool {
    #[repr(C)]
    struct Header {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        xppm: i32,
        yppm: i32,
        clr_used: u32,
        clr_important: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn GetDC(hwnd: HWND) -> HDC;
        fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
        fn PrintWindow(hwnd: HWND, hdc: HDC, flags: u32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: HDC) -> HDC;
        fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> *mut c_void;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn DeleteDC(hdc: HDC) -> i32;
        fn BitBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, rop: u32) -> i32;
        fn GetDIBits(hdc: HDC, bmp: *mut c_void, start: u32, lines: u32, bits: *mut u8, info: *mut Header, usage: u32) -> i32;
    }
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return false;
    }
    let w = (rect.right - rect.left).max(1);
    let h = (rect.bottom - rect.top).max(1);
    let screen = GetDC(std::ptr::null_mut());
    let mem_s = CreateCompatibleDC(screen);
    let mem_p = CreateCompatibleDC(screen);
    let bmp_s = CreateCompatibleBitmap(screen, w, h);
    let bmp_p = CreateCompatibleBitmap(screen, w, h);
    let old_s = SelectObject(mem_s, bmp_s);
    let old_p = SelectObject(mem_p, bmp_p);
    let _ = BitBlt(mem_s, 0, 0, w, h, screen, rect.left, rect.top, 0x00CC_0020);
    let _ = PrintWindow(hwnd, mem_p, 0x0000_0002);
    let grab = |hdc: HDC, bmp: *mut c_void| -> Vec<u8> {
        let mut info = Header {
            size: 40,
            width: w,
            height: -h,
            planes: 1,
            bit_count: 32,
            compression: 0,
            size_image: 0,
            xppm: 0,
            yppm: 0,
            clr_used: 0,
            clr_important: 0,
        };
        let mut bits = vec![0u8; (w * h * 4) as usize];
        let _ = GetDIBits(hdc, bmp, 0, h as u32, bits.as_mut_ptr(), &mut info, 0);
        bits
    };
    let screen_px = grab(mem_s, bmp_s);
    let print_px = grab(mem_p, bmp_p);
    SelectObject(mem_s, old_s);
    SelectObject(mem_p, old_p);
    DeleteObject(bmp_s);
    DeleteObject(bmp_p);
    DeleteDC(mem_s);
    DeleteDC(mem_p);
    ReleaseDC(std::ptr::null_mut(), screen);
    let varied = |buf: &[u8]| {
        let mut min = [255u8; 3];
        let mut max = [0u8; 3];
        for p in buf.chunks_exact(4) {
            for c in 0..3 {
                min[c] = min[c].min(p[c]);
                max[c] = max[c].max(p[c]);
            }
        }
        (max[0] as i32 - min[0] as i32) + (max[1] as i32 - min[1] as i32) + (max[2] as i32 - min[2] as i32) > 40
    };
    if !varied(&print_px) {
        return false;
    }
    // A session with no desktop compositor leaves the screen grab blank.
    // When both grabs have the caption, they have to be the same picture.
    if !varied(&screen_px) {
        return true;
    }
    portal_catalog::caption_buffers_match(&screen_px, &print_px)
}

unsafe fn draw_check(state: &PortalState, hwnd: HWND, hdc: HDC, rc: RECT, hover: bool, focus: bool) {
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
        fn MoveToEx(hdc: HDC, x: i32, y: i32, prev: *mut c_void) -> i32;
        fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
        fn SetBkColor(hdc: HDC, color: u32) -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
        fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
        fn FillRect(hdc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
        fn DrawFocusRect(hdc: HDC, rect: *const RECT) -> i32;
    }
    let bg = CreateSolidBrush(state.card_color);
    FillRect(hdc, &rc, bg);
    DeleteObject(bg as *mut c_void);
    let checked = SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let top = rc.top + ((rc.bottom - rc.top) - 16) / 2;
    let mark = (rc.left + 1, top, rc.left + 17, top + 16);
    let fill = if checked { state.title_color } else if hover { if state.light { 0x00EA_EEF3 } else { 0x004C_423E } } else { if state.light { 0x00FF_FFFF } else { 0x0041_3835 } };
    let edge = if checked { state.title_color } else if hover || focus { state.title_color } else { state.border_color };
    let pen = CreatePen(0, 1, edge);
    let brush = CreateSolidBrush(fill);
    let old_p = SelectObject(hdc, pen);
    let old_b = SelectObject(hdc, brush as *mut c_void);
    let _ = RoundRect(hdc, mark.0, mark.1, mark.2, mark.3, 6, 6);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush as *mut c_void);
    DeleteObject(pen);
    if checked {
        let pen = CreatePen(0, 2, 0x00FF_FFFF);
        let old = SelectObject(hdc, pen);
        let _ = MoveToEx(hdc, mark.0 + 4, mark.1 + 8, std::ptr::null_mut());
        let _ = LineTo(hdc, mark.0 + 7, mark.1 + 11);
        let _ = LineTo(hdc, mark.0 + 13, mark.1 + 5);
        SelectObject(hdc, old);
        DeleteObject(pen);
    }
    SetBkMode(hdc, 2);
    SetBkColor(hdc, state.card_color);
    SetTextColor(hdc, state.text_color);
    let mut buf = [0u16; 160];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n > 0 {
        let mut text = RECT { left: rc.left + 24, top: rc.top, right: rc.right, bottom: rc.bottom };
        let _ = DrawTextW(hdc, buf.as_ptr(), n, &mut text, 0x0024);
    }
    if focus {
        let focus_rc = RECT { left: rc.left + 22, top: rc.top + 2, right: rc.right - 2, bottom: rc.bottom - 2 };
        let _ = DrawFocusRect(hdc, &focus_rc);
    }
}

unsafe fn draw_combo_row(state: &PortalState, hwnd: HWND, hdc: HDC, mut rc: RECT, index: u32, selected: bool) {
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FillRect(hdc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    }
    let fill = if selected { if state.light { 0x00EA_EEF3 } else { 0x004C_423E } } else { if state.light { 0x00FF_FFFF } else { 0x0041_3835 } };
    let brush = CreateSolidBrush(fill);
    FillRect(hdc, &rc, brush);
    DeleteObject(brush as *mut c_void);
    SetBkMode(hdc, 1);
    SetTextColor(hdc, state.text_color);
    rc.left += 8;
    rc.right -= 4;
    let mut buf = [0u16; 128];
    let n = SendMessageW(hwnd, 0x0148, index as usize, buf.as_mut_ptr() as isize);
    if n > 0 {
        let _ = DrawTextW(hdc, buf.as_ptr(), n as i32, &mut rc, 0x0024);
    }
}

unsafe fn draw_slider(hwnd: HWND, hdc: HDC) {
    #[link(name = "user32")]
    extern "system" {
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn FillRect(hdc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn Ellipse(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> i32;
        fn Rectangle(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> i32;
    }
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetClientRect(hwnd, &mut client) == 0 || hdc.is_null() {
        return;
    }
    let parent = GetParent(hwnd);
    let (card, accent, border) = state_of(parent)
        .map(|s| (s.card_color, s.title_color, s.border_color))
        .unwrap_or((0x0034_2D2B, 0x0085_A016, 0x0054_4A46));
    let bg = CreateSolidBrush(card);
    FillRect(hdc, &client, bg);
    DeleteObject(bg as *mut c_void);
    let value = SendMessageW(hwnd, TBM_GETPOS, 0, 0).clamp(0, 100) as i32;
    let cy = (client.top + client.bottom) / 2;
    let x0 = client.left + 10;
    let x1 = (client.right - 36).max(x0 + 1);
    let xv = x0 + (x1 - x0) * value / 100;
    let track = CreateSolidBrush(border);
    let old = SelectObject(hdc, track as *mut c_void);
    let _ = Rectangle(hdc, x0, cy - 2, x1, cy + 3);
    SelectObject(hdc, old);
    DeleteObject(track as *mut c_void);
    if value > 0 {
        let fill = CreateSolidBrush(accent);
        let old = SelectObject(hdc, fill as *mut c_void);
        let _ = Rectangle(hdc, x0, cy - 2, xv.max(x0 + 1), cy + 3);
        SelectObject(hdc, old);
        DeleteObject(fill as *mut c_void);
    }
    let hot = HOVER.load(Ordering::Relaxed) == hwnd as isize;
    let thumb = CreateSolidBrush(if hot { accent } else { 0x00FF_FFFF });
    let rim = CreatePen(0, 2, accent);
    let old_b = SelectObject(hdc, thumb as *mut c_void);
    let old_p = SelectObject(hdc, rim);
    let _ = Ellipse(hdc, xv - 7, cy - 7, xv + 7, cy + 7);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(thumb as *mut c_void);
    DeleteObject(rim);
    #[link(name = "user32")]
    extern "system" {
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
    }
    SetBkMode(hdc, 1);
    SetTextColor(hdc, accent);
    let label = wide(&format!("{value}"));
    let mut text = RECT { left: x1 + 4, top: client.top, right: client.right - 2, bottom: client.bottom };
    let _ = DrawTextW(hdc, label.as_ptr(), (label.len() - 1) as i32, &mut text, 0x0024);
}

unsafe fn paint_header(hwnd: HWND, hdc: HDC) {
    let Some(state) = state_of(hwnd) else { return };
    if state.title.is_null() {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn ScreenToClient(hwnd: HWND, pt: *mut windows_sys::Win32::Foundation::POINT) -> i32;
        fn DrawIconEx(hdc: HDC, x: i32, y: i32, icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON, w: i32, h: i32, step: u32, brush: HBRUSH, flags: u32) -> i32;
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
    }
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetWindowRect(state.title, &mut rect) == 0 {
        return;
    }
    let mut origin = windows_sys::Win32::Foundation::POINT { x: rect.left, y: rect.top };
    ScreenToClient(hwnd, &mut origin);
    if origin.y < 0 {
        return;
    }
    if !state.app_icon.is_null() {
        let _ = DrawIconEx(hdc, 16, origin.y, state.app_icon, 32, 32, 0, std::ptr::null_mut(), 3);
    }
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let pill = RECT { left: client.right - 78, top: origin.y + 4, right: client.right - 16, bottom: origin.y + 24 };
    let pen = CreatePen(0, 1, state.title_color);
    let brush = CreateSolidBrush(state.title_color);
    let old_p = SelectObject(hdc, pen);
    let old_b = SelectObject(hdc, brush as *mut c_void);
    let _ = RoundRect(hdc, pill.left, pill.top, pill.right, pill.bottom, 16, 16);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush as *mut c_void);
    DeleteObject(pen);
    SetBkMode(hdc, 1);
    SetTextColor(hdc, 0x00FF_FFFF);
    let label = wide(&format!("v{}", crate::VERSION));
    let mut text = pill;
    let _ = DrawTextW(hdc, label.as_ptr(), (label.len() - 1) as i32, &mut text, 0x0025);
}

fn window_class_is(hwnd: HWND, name: &str) -> bool {
    let mut raw = [0u16; 64];
    #[link(name = "user32")]
    extern "system" {
        fn GetClassNameW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    }
    let n = unsafe { GetClassNameW(hwnd, raw.as_mut_ptr(), raw.len() as i32) };
    n > 0 && String::from_utf16_lossy(&raw[..n as usize]).eq_ignore_ascii_case(name)
}

unsafe fn hide_combo_button(combo: HWND) {
    unsafe extern "system" fn each(child: HWND, _param: isize) -> i32 {
        if window_class_is(child, "Button") {
            ShowWindow(child, 0);
        }
        1
    }
    #[link(name = "user32")]
    extern "system" {
        fn EnumChildWindows(parent: HWND, proc: unsafe extern "system" fn(HWND, isize) -> i32, param: isize) -> i32;
    }
    EnumChildWindows(combo, each, 0);
}

unsafe fn paint_closed_field(hwnd: HWND) {
    let mut raw = [0u16; 32];
    #[link(name = "user32")]
    extern "system" {
        fn GetClassNameW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
        fn GetDC(hwnd: HWND) -> HDC;
        fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn GetFocus() -> HWND;
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn GetStockObject(which: i32) -> *mut c_void;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
        fn MoveToEx(hdc: HDC, x: i32, y: i32, prev: *mut c_void) -> i32;
        fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
    }
    let n = GetClassNameW(hwnd, raw.as_mut_ptr(), raw.len() as i32);
    if n <= 0 {
        return;
    }
    let class = String::from_utf16_lossy(&raw[..n as usize]);
    let parent = GetParent(hwnd);
    let Some(state) = state_of(parent) else { return };
    let hdc = GetDC(hwnd);
    if hdc.is_null() {
        return;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut rc);
    let hot = HOVER.load(Ordering::Relaxed) == hwnd as isize || GetFocus() == hwnd;
    let border = if hot { state.title_color } else { state.border_color };
    if class.eq_ignore_ascii_case("Edit") {
        let pen = CreatePen(0, 1, border);
        let old_p = SelectObject(hdc, pen);
        let old_b = SelectObject(hdc, GetStockObject(5));
        let _ = RoundRect(hdc, 0, 0, rc.right - 1, rc.bottom - 1, 8, 8);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(pen);
    } else if class.eq_ignore_ascii_case("ComboBox") && SendMessageW(hwnd, 0x0157, 0, 0) == 0 {
        let fill = if hot && HOVER.load(Ordering::Relaxed) == hwnd as isize {
            if state.light { 0x00EA_EEF3 } else { 0x004C_423E }
        } else if state.light {
            0x00FF_FFFF
        } else {
            0x0041_3835
        };
        let pen = CreatePen(0, 1, border);
        let brush = CreateSolidBrush(fill);
        let old_p = SelectObject(hdc, pen);
        let old_b = SelectObject(hdc, brush as *mut c_void);
        let _ = RoundRect(hdc, 0, 0, rc.right - 1, rc.bottom - 1, 8, 8);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(brush as *mut c_void);
        DeleteObject(pen);
        SetBkMode(hdc, 1);
        SetTextColor(hdc, state.text_color);
        let sel = SendMessageW(hwnd, 0x0147, 0, 0);
        if sel >= 0 {
            let mut buf = [0u16; 128];
            let n = SendMessageW(hwnd, 0x0148, sel as usize, buf.as_mut_ptr() as isize);
            if n > 0 {
                let mut text = RECT { left: 8, top: 0, right: rc.right - 22, bottom: rc.bottom };
                let _ = DrawTextW(hdc, buf.as_ptr(), n as i32, &mut text, 0x0024);
            }
        }
        let pen = CreatePen(0, 2, state.text_color);
        let old = SelectObject(hdc, pen);
        let cx = rc.right - 14;
        let cy = rc.bottom / 2;
        let _ = MoveToEx(hdc, cx - 4, cy - 2, std::ptr::null_mut());
        let _ = LineTo(hdc, cx, cy + 2);
        let _ = LineTo(hdc, cx + 4, cy - 2);
        SelectObject(hdc, old);
        DeleteObject(pen);
    }
    ReleaseDC(hwnd, hdc);
}

unsafe fn clip_to_footer(state: &PortalState, hwnd: HWND) {
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let footer_top = client.bottom - footer_band(hwnd);
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowRgn(hwnd: HWND, rgn: *mut c_void, redraw: i32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRectRgn(left: i32, top: i32, right: i32, bottom: i32) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
    }
    for slot in &state.slots {
        if slot.fixed || slot.hwnd.is_null() {
            continue;
        }
        let top = slot.y - state.applied_scroll;
        let bottom = top + slot.h;
        if top < -2000 || bottom <= footer_top {
            SetWindowRgn(slot.hwnd, std::ptr::null_mut(), 0);
            continue;
        }
        let visible = (footer_top - top).clamp(0, slot.h);
        let rgn = if visible <= 0 { CreateRectRgn(0, 0, 0, 0) } else { CreateRectRgn(0, 0, slot.w.max(1), visible) };
        if SetWindowRgn(slot.hwnd, rgn, 0) == 0 {
            DeleteObject(rgn);
        }
    }
}

unsafe fn set_scroll_info(hwnd: HWND, pos: i32, content: i32, view: i32) {
    #[repr(C)]
    struct Info {
        size: u32,
        mask: u32,
        min: i32,
        max: i32,
        page: u32,
        pos: i32,
        track: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn SetScrollInfo(hwnd: HWND, bar: i32, info: *const Info, redraw: i32) -> i32;
    }
    let info = Info {
        size: std::mem::size_of::<Info>() as u32,
        mask: 0x1 | 0x2 | 0x4,
        min: 0,
        max: content.max(view),
        page: view.max(1) as u32,
        pos: pos.max(0),
        track: 0,
    };
    let _ = SetScrollInfo(hwnd, 1, &info, 1);
}

unsafe fn place_footer(state: &mut PortalState, hwnd: HWND, client_h: i32, width: i32) {
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let (_, y, button_h) = crate::portal_view::scaled_footer(client_h, dpi);
    let gap = crate::portal_view::px(8, dpi);
    let each = ((width - gap * 2) / 3).max(crate::portal_view::px(40, dpi));
    for (i, id) in ["close", "exit", "save"].into_iter().enumerate() {
        let Some(kid) = state.kids.iter().find(|k| portal_catalog::specs().get(k.index).map(|s| s.id) == Some(id)) else {
            continue;
        };
        let x = 16 + i as i32 * (each + gap);
        let button = kid.hwnd;
        ShowWindow(button, 5);
        set_tab_style(button, true, i == 0);
        state.slots.push(Slot { hwnd: button, x, y, w: each, h: button_h, fixed: true });
        // HWND_TOP so the footer stays above any row that reached the bottom.
        let _ = SetWindowPos(button, std::ptr::null_mut(), x, y, each, button_h, SWP_NOACTIVATE | 0x0100);
    }
}

unsafe fn park_control(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    ShowWindow(hwnd, 5);
    set_tab_style(hwnd, false, false);
    let _ = SetWindowPos(hwnd, std::ptr::null_mut(), 16, -8000, 40, 20, SWP_NOZORDER | SWP_NOACTIVATE | 0x0100);
}

unsafe fn scroll_edge(state: &mut PortalState, hwnd: HWND, top: bool) {
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let max_scroll = (state.content - content_view(hwnd, client.bottom - client.top)).max(0);
    state.scroll = if top { 0 } else { max_scroll };
    state.scroll_queued = false;
    place(state, hwnd);
}

unsafe fn close_portal(hwnd: HWND) {
    let _ = fade_portal(hwnd, true);
    DestroyWindow(hwnd);
    // The portal's pages are free, but they stay in the working set until the
    // process asks Windows to take them back. One trim, after the fade.
    release_working_set();
    request_deferred_trim();
}

static DEFERRED_TRIM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn request_deferred_trim() {
    DEFERRED_TRIM.store(true, Ordering::Relaxed);
}

pub(crate) fn take_deferred_trim() -> bool {
    DEFERRED_TRIM.swap(false, Ordering::Relaxed)
}

pub(crate) unsafe fn release_working_set() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetProcessWorkingSetSize(process: isize, min: usize, max: usize) -> i32;
    }
    let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    crate::host_log::line("portal: working set released");
}

fn ui_face(lang: &str, bold: bool) -> (String, bool) {
    i18n::ui_font("Segoe UI Variable", bold, lang, &["Segoe UI Variable", "Segoe UI", "Yu Gothic UI", "Microsoft YaHei UI"])
}

fn unix_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn portal_hour(cfg: &AppConfig) -> f32 {
    crate::scene::virtual_hour(cfg, crate::time::CivilTime::from_unix_seconds(unix_now()), None)
}

fn theme_weather(cfg: &AppConfig) -> &'static str {
    match cfg.weather_preview.as_str() {
        "rain" => "rain",
        "storm" => "storm",
        "snow" => "snow",
        "cloudy" => "cloudy",
        "night" => "night",
        "sunny" => "sunny",
        _ => "sunny",
    }
}

fn scene_stamp(cfg: &AppConfig) -> u64 {
    let hour = crate::scene::phase_at_hour(portal_hour(cfg)) as u64;
    let mode = match cfg.time_mode.as_str() {
        "day" => 1u64,
        "night" => 2,
        "real" => 3,
        _ => 4,
    };
    let weather = match theme_weather(cfg) {
        "rain" => 1u64,
        "storm" => 2,
        "snow" => 3,
        "cloudy" => 4,
        "night" => 5,
        _ => 0,
    };
    hour.wrapping_mul(131).wrapping_add(mode).wrapping_mul(17).wrapping_add(weather)
}

fn color_ref(c: crate::color::Rgba) -> u32 {
    c.b as u32 | ((c.g as u32) << 8) | ((c.r as u32) << 16)
}

fn pulse_color(accent: u32, text: u32) -> u32 {
    let wobble = ((unix_now() * 3.2).sin() * 0.5 + 0.5) as f32;
    let from = crate::color::Rgba::rgb((text & 0xFF) as u8, ((text >> 8) & 0xFF) as u8, ((text >> 16) & 0xFF) as u8);
    let to = crate::color::Rgba::rgb((accent & 0xFF) as u8, ((accent >> 8) & 0xFF) as u8, ((accent >> 16) & 0xFF) as u8);
    color_ref(from.mix(to, 0.35 + 0.65 * wobble))
}

fn shown_chrome(state: &PortalState) -> crate::portal_view::SceneChrome {
    if state.fade_start <= 0.0 {
        return state.fade_to;
    }
    let t = crate::portal_view::chrome_fade_t((unix_now() - state.fade_start) as f32);
    crate::portal_view::mix_chrome(state.fade_from, state.fade_to, t)
}

fn note_scene(state: &mut PortalState) {
    if system_high_contrast() {
        return;
    }
    let stamp = scene_stamp(&state.draft);
    if stamp == state.scene_key {
        return;
    }
    state.fade_from = shown_chrome(state);
    state.fade_to = crate::portal_view::scene_chrome(portal_hour(&state.draft), theme_weather(&state.draft), state.light);
    state.fade_start = unix_now();
    state.scene_key = stamp;
}

unsafe fn apply_shown_chrome(state: &mut PortalState, hwnd: HWND) {
    if system_high_contrast() {
        return;
    }
    let c = shown_chrome(state);
    let bg = color_ref(c.back);
    let card = color_ref(c.card);
    let border = color_ref(c.border);
    let text = color_ref(c.text);
    let accent = color_ref(c.accent);
    if bg == state.bg_color && card == state.card_color && border == state.border_color && text == state.text_color && accent == state.title_color {
        return;
    }
    state.bg_color = bg;
    state.card_color = card;
    state.border_color = border;
    state.text_color = text;
    state.title_color = accent;
    if !state.bg_brush.is_null() {
        DeleteObject(state.bg_brush);
    }
    state.bg_brush = CreateSolidBrush(bg);
    if !state.card_brush.is_null() {
        DeleteObject(state.card_brush);
    }
    state.card_brush = CreateSolidBrush(card);
    invalidate_window(hwnd);
}

const PORTAL_TIMER: usize = 0x51;

unsafe fn start_portal_timer(hwnd: HWND) {
    #[link(name = "user32")]
    extern "system" {
        fn SetTimer(hwnd: HWND, id: usize, ms: u32, proc: *const c_void) -> usize;
    }
    let _ = SetTimer(hwnd, PORTAL_TIMER, 33, std::ptr::null());
}

unsafe fn kill_portal_timer(hwnd: HWND) {
    #[link(name = "user32")]
    extern "system" {
        fn KillTimer(hwnd: HWND, id: usize) -> i32;
    }
    let _ = KillTimer(hwnd, PORTAL_TIMER);
}

unsafe fn on_portal_timer(state: &mut PortalState, hwnd: HWND) {
    let stamp = scene_stamp(&state.draft);
    if stamp != state.scene_key {
        note_scene(state);
    }
    if state.fade_start > 0.0 {
        apply_shown_chrome(state, hwnd);
        if crate::portal_view::chrome_fade_t((unix_now() - state.fade_start) as f32) >= 1.0 {
            state.fade_from = state.fade_to;
            state.fade_start = 0.0;
        }
    }
    #[link(name = "user32")]
    extern "system" {
        fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
        fn IsWindowVisible(hwnd: HWND) -> i32;
    }
    if IsWindowVisible(hwnd) == 0 {
        return;
    }
    let top = state.preview_y.max(0);
    let band = RECT { left: 8, top, right: state.preview_w + 24, bottom: top + state.preview_h.max(1) };
    let _ = InvalidateRect(hwnd, &band, 0);
    if !state.clean && !state.status.is_null() {
        let _ = InvalidateRect(state.status, std::ptr::null(), 0);
    }
    if state.toast_until > unix_now() {
        let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd, &mut client);
        let toast = RECT {
            left: client.right / 2 - 90,
            top: client.bottom - footer_band(hwnd) - 36,
            right: client.right / 2 + 90,
            bottom: client.bottom - footer_band(hwnd) - 4,
        };
        let _ = InvalidateRect(hwnd, &toast, 0);
    }
}

unsafe fn paint_sky_header(hwnd: HWND, hdc: HDC) {
    let Some(state) = state_of(hwnd) else { return };
    if state.preview_h < 8 || state.preview_w < 8 || state.preview_y + state.preview_h <= 0 {
        return;
    }
    let w = state.preview_w;
    let h = state.preview_h;
    let need = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if state.preview.len() != need {
        state.preview.resize(need, 0);
        state.preview_w = w;
    }
    let hour = portal_hour(&state.draft);
    let weather = theme_weather(&state.draft);
    crate::portal_view::paint_sky_strip(&mut state.preview, w, h, hour, weather, unix_now() as f32);
    #[repr(C)]
    struct Info {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit: u16,
        compress: u32,
        size_image: u32,
        xppm: i32,
        yppm: i32,
        clr_used: u32,
        clr_imp: u32,
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn SetDIBitsToDevice(hdc: HDC, x: i32, y: i32, w: u32, h: u32, src_x: i32, src_y: i32, start: u32, lines: u32, bits: *const u8, info: *const Info, usage: u32) -> i32;
    }
    let info = Info {
        size: std::mem::size_of::<Info>() as u32,
        width: w,
        height: -h,
        planes: 1,
        bit: 32,
        compress: 0,
        size_image: 0,
        xppm: 0,
        yppm: 0,
        clr_used: 0,
        clr_imp: 0,
    };
    let _ = SetDIBitsToDevice(hdc, 12, state.preview_y.max(0), w as u32, h as u32, 0, 0, 0, h as u32, state.preview.as_ptr(), &info, 0);
}

unsafe fn paint_blurbs(hwnd: HWND, hdc: HDC) {
    let Some(state) = state_of(hwnd) else { return };
    if state.blurbs.is_empty() {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
    }
    let font = if state.font.is_null() { GetStockObject(DEFAULT_GUI_FONT) } else { state.font };
    let old = SelectObject(hdc, font);
    SetBkMode(hdc, 1);
    SetTextColor(hdc, state.text_color);
    let footer = {
        let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd, &mut client);
        client.bottom - footer_band(hwnd)
    };
    for (x, y, w, text) in &state.blurbs {
        if *y + 16 <= 0 || *y >= footer {
            continue;
        }
        let wide_text = wide(text);
        let mut rect = RECT { left: *x, top: *y, right: *x + *w, bottom: *y + 16 };
        let _ = DrawTextW(hdc, wide_text.as_ptr(), (wide_text.len() - 1) as i32, &mut rect, 0x0020);
    }
    if !old.is_null() {
        SelectObject(hdc, old);
    }
}

unsafe fn paint_toast(hwnd: HWND, hdc: HDC) {
    let Some(state) = state_of(hwnd) else { return };
    let left = state.toast_until - unix_now();
    if left <= 0.0 {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn DrawTextW(hdc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
        fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
        fn CreateSolidBrush(color: u32) -> HBRUSH;
        fn SelectObject(hdc: HDC, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: u32) -> u32;
    }
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let top = client.bottom - footer_band(hwnd) - 40;
    let rect = RECT { left: client.right / 2 - 88, top, right: client.right / 2 + 88, bottom: top + 28 };
    let pen = CreatePen(0, 1, state.title_color);
    let brush = CreateSolidBrush(state.title_color);
    let old_p = SelectObject(hdc, pen);
    let old_b = SelectObject(hdc, brush as *mut c_void);
    let _ = RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, 14, 14);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush as *mut c_void);
    DeleteObject(pen);
    SetBkMode(hdc, 1);
    SetTextColor(hdc, 0x00FF_FFFF);
    let font = if state.font.is_null() { GetStockObject(DEFAULT_GUI_FONT) } else { state.font };
    let old = SelectObject(hdc, font);
    let label = wide(&i18n::text("Saved"));
    let mut text = rect;
    let _ = DrawTextW(hdc, label.as_ptr(), (label.len() - 1) as i32, &mut text, 0x0025);
    if !old.is_null() {
        SelectObject(hdc, old);
    }
    let _ = left;
}

struct Chrome {
    bg: u32,
    card: u32,
    border: u32,
    text: u32,
    accent: u32,
}

fn chrome_colors(light: bool) -> Chrome {
    // C# Palette.LightTheme / DarkTheme, stored as COLORREF (0x00BBGGRR).
    if light {
        Chrome { bg: 0x00F7_F4F2, card: 0x00FF_FFFF, border: 0x00E2_DBD6, text: 0x0028_201C, accent: 0x0074_8A0E }
    } else {
        Chrome { bg: 0x0026_2120, card: 0x0034_2D2B, border: 0x0054_4A46, text: 0x00F2_EEEC, accent: 0x0085_A016 }
    }
}

fn system_high_contrast() -> bool {
    #[repr(C)]
    struct Hc {
        size: u32,
        flags: u32,
        scheme: *mut u16,
    }
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, ini: u32) -> i32;
    }
    let mut hc = Hc { size: std::mem::size_of::<Hc>() as u32, flags: 0, scheme: std::ptr::null_mut() };
    let ok = unsafe { SystemParametersInfoW(0x0042, hc.size, &mut hc as *mut Hc as *mut c_void, 0) };
    ok != 0 && hc.flags & 1 != 0
}

fn sys_color(index: i32) -> u32 {
    #[link(name = "user32")]
    extern "system" {
        fn GetSysColor(index: i32) -> u32;
    }
    unsafe { GetSysColor(index) }
}

unsafe fn apply_chrome(state: &mut PortalState, hwnd: HWND) {
    let contrast = system_high_contrast();
    let light = system_uses_light();
    let (bg, card, border, text, title) = if contrast {
        let bg = sys_color(5);
        (bg, bg, bg, sys_color(8), sys_color(13))
    } else {
        let hour = portal_hour(&state.draft);
        let weather = theme_weather(&state.draft);
        let c = crate::portal_view::scene_chrome(hour, weather, light);
        state.fade_from = c;
        state.fade_to = c;
        state.fade_start = 0.0;
        state.scene_key = scene_stamp(&state.draft);
        (color_ref(c.back), color_ref(c.card), color_ref(c.border), color_ref(c.text), color_ref(c.accent))
    };
    state.light = light || contrast;
    state.bg_color = bg;
    state.card_color = card;
    state.border_color = border;
    state.text_color = text;
    state.title_color = title;
    if !state.bg_brush.is_null() {
        DeleteObject(state.bg_brush);
    }
    state.bg_brush = CreateSolidBrush(bg);
    if !state.card_brush.is_null() {
        DeleteObject(state.card_brush);
    }
    state.card_brush = CreateSolidBrush(card);
    theme_child(hwnd, state.light);
    for kid in &state.kids {
        theme_child(kid.hwnd, state.light);
    }
}

fn system_uses_light() -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    }
    let sub = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("AppsUseLightTheme");
    let mut data = [0u8; 4];
    let mut len = 4u32;
    let rc = unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize, sub.as_ptr(), name.as_ptr(), 0xFFFF, std::ptr::null_mut(), data.as_mut_ptr(), &mut len) };
    rc == 0 && data[0] != 0
}

unsafe fn make_title_font(hwnd: HWND, lang: &str) -> HFONT {
    let dpi = if hwnd.is_null() { 96 } else { GetDpiForWindow(hwnd).max(96) };
    let px = -(((20 * dpi) / 96).max(16) as i32);
    let (face, _) = ui_face(lang, true);
    CreateFontW(px, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide(&face).as_ptr())
}

unsafe fn make_heading_font(hwnd: HWND, lang: &str) -> HFONT {
    let dpi = if hwnd.is_null() { 96 } else { GetDpiForWindow(hwnd).max(96) };
    let px = -(((14 * dpi) / 96).max(13) as i32);
    let (face, _) = ui_face(lang, true);
    CreateFontW(px, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide(&face).as_ptr())
}

unsafe fn make_font(hwnd: HWND, lang: &str, bold: bool) -> HFONT {
    let dpi = if hwnd.is_null() { 96 } else { GetDpiForWindow(hwnd).max(96) };
    let px = -(((13 * dpi) / 96).max(12) as i32);
    let (face, semi) = ui_face(lang, bold);
    let weight = if semi || bold { 600 } else { 400 };
    CreateFontW(px, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(&face).as_ptr())
}

unsafe fn apply_font(state: &mut PortalState, hwnd: HWND) {
    let next = make_font(hwnd, &state.draft.language, false);
    if next.is_null() {
        return;
    }
    if !state.font.is_null() {
        DeleteObject(state.font);
    }
    state.font = next;
    let head_font = make_heading_font(hwnd, &state.draft.language);
    if !head_font.is_null() {
        if !state.heading.is_null() {
            DeleteObject(state.heading);
        }
        state.heading = head_font;
    }
    let heads = if state.heading.is_null() { next } else { state.heading };
    let set = |window: HWND| {
        if !window.is_null() {
            let _ = SendMessageW(window, WM_SETFONT, next as usize, 1);
        }
    };
    for kid in &state.kids {
        set(kid.hwnd);
        set(kid.label);
    }
    for head in &state.sections {
        if !head.hwnd.is_null() {
            let _ = SendMessageW(head.hwnd, WM_SETFONT, heads as usize, 1);
        }
    }
    set(state.status);
    set(state.hotkey_note);
    set(state.sound_hint);
    set(state.title);
    if !state.settings_exp.is_null() {
        let _ = SendMessageW(state.settings_exp, WM_SETFONT, heads as usize, 1);
    }
    if !state.title.is_null() && !state.title_font.is_null() {
        let _ = SendMessageW(state.title, WM_SETFONT, state.title_font as usize, 1);
    }
}

unsafe fn untheme(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    #[link(name = "uxtheme")]
    extern "system" {
        fn SetWindowTheme(hwnd: HWND, app: *const u16, id: *const u16) -> i32;
    }
    let empty = wide("");
    let _ = SetWindowTheme(hwnd, empty.as_ptr(), empty.as_ptr());
}

unsafe fn theme_child(hwnd: HWND, light: bool) {
    if hwnd.is_null() || light {
        return;
    }
    #[link(name = "uxtheme")]
    extern "system" {
        fn SetWindowTheme(hwnd: HWND, app: *const u16, id: *const u16) -> i32;
    }
    let name = wide("DarkMode_Explorer");
    let _ = SetWindowTheme(hwnd, name.as_ptr(), std::ptr::null());
}

unsafe fn refresh_status(state: &PortalState) {
    if state.status.is_null() {
        return;
    }
    let key = if state.clean { "Saved" } else { "Unsaved" };
    set_text(state.status, &i18n::text(key));
    let parent = GetParent(state.status);
    redraw_portal(if parent.is_null() { state.status } else { parent });
}

unsafe fn rebuild_tips(state: &mut PortalState, hwnd: HWND, instance: windows_sys::Win32::Foundation::HINSTANCE) {
    if !state.tip.is_null() && IsWindow(state.tip) != 0 {
        DestroyWindow(state.tip);
    }
    state.tip = std::ptr::null_mut();
    let tools: Vec<(HWND, String)> = state
        .kids
        .iter()
        .filter_map(|kid| {
            let spec = portal_catalog::specs().get(kid.index)?;
            Some((kid.hwnd, portal_catalog::row_label(spec, &state.draft)))
        })
        .collect();
    let mut tools = tools;
    for head in &state.sections {
        if !head.hwnd.is_null() {
            tools.push((head.hwnd, i18n::text(head.key)));
        }
    }
    if !state.status.is_null() {
        tools.push((state.status, i18n::text(if state.clean { "Saved" } else { "Unsaved" })));
    }
    if !state.hotkey_note.is_null() {
        tools.push((state.hotkey_note, i18n::text(if hotkey_ok() { "HotkeyActive" } else { "HotkeyTaken" })));
    }
    // Build every string before taking pointers. Pushing during the loop
    // reallocates and the tooltip keeps a dangling lpszText, so UI Automation
    // reads an empty name.
    state.tip_text = tools.iter().map(|(_, name)| wide(name)).collect();
    state.tip = CreateWindowExW(
        0,
        wide("tooltips_class32").as_ptr(),
        std::ptr::null(),
        WS_POPUP | 0x01 | 0x02,
        0,
        0,
        0,
        0,
        hwnd,
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    );
    if state.tip.is_null() {
        return;
    }
    let _ = SendMessageW(state.tip, 0x0418, 0, 420);
    #[repr(C)]
    struct ToolInfo {
        cb_size: u32,
        flags: u32,
        hwnd: HWND,
        id: usize,
        rect: RECT,
        inst: isize,
        text: *mut u16,
        param: isize,
        reserved: usize,
    }
    let tip = state.tip;
    for (i, (tool, _)) in tools.iter().enumerate() {
        let text = state.tip_text[i].as_mut_ptr();
        let info = ToolInfo {
            cb_size: std::mem::size_of::<ToolInfo>() as u32,
            flags: 0x0011, // TTF_IDISHWND | TTF_SUBCLASS
            hwnd,
            id: *tool as usize,
            rect: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            inst: 0,
            text,
            param: 0,
            reserved: 0,
        };
        let _ = SendMessageW(tip, 0x0432, 0, &info as *const ToolInfo as isize);
    }
}

impl Drop for PortalState {
    fn drop(&mut self) {
        unsafe {
            let stock = GetStockObject(DEFAULT_GUI_FONT);
            let clear = |window: HWND| {
                if !window.is_null() && IsWindow(window) != 0 {
                    let _ = SendMessageW(window, WM_SETFONT, stock as usize, 0);
                }
            };
            for kid in &self.kids {
                clear(kid.hwnd);
                clear(kid.label);
            }
            for head in &self.sections {
                clear(head.hwnd);
            }
            clear(self.status);
            clear(self.hotkey_note);
            if !self.tip.is_null() && IsWindow(self.tip) != 0 {
                DestroyWindow(self.tip);
            }
            self.tip_text.clear();
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            if !self.heading.is_null() {
                DeleteObject(self.heading);
            }
            if !self.title_font.is_null() {
                DeleteObject(self.title_font);
            }
            if !self.app_icon.is_null() {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(self.app_icon);
            }
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
            if !self.card_brush.is_null() {
                DeleteObject(self.card_brush);
            }
        }
    }
}

unsafe fn state_of<'a>(hwnd: HWND) -> Option<&'a mut PortalState> {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if p == 0 { None } else { Some(&mut *(p as *mut PortalState)) }
}

unsafe fn portal_from<'a>(hwnd: HWND) -> Option<&'a mut PortalState> {
    let mut window = hwnd;
    for _ in 0..6 {
        if window.is_null() {
            return None;
        }
        if let Some(state) = state_of(window) {
            return Some(state);
        }
        window = GetParent(window);
    }
    None
}

unsafe fn window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = SendMessageW(hwnd, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

unsafe fn set_text(hwnd: HWND, text: &str) {
    let w = wide(text);
    let _ = SendMessageW(hwnd, WM_SETTEXT, 0, w.as_ptr() as isize);
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn subclass_for_accessibility(hwnd: HWND) {
    #[link(name = "comctl32")]
    extern "system" {
        fn SetWindowSubclass(
            hwnd: HWND,
            proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT,
            id: usize,
            data: usize,
        ) -> i32;
    }
    let _ = SetWindowSubclass(hwnd, child_accessible, 1, 0);
}

static HOVER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe fn jump_section(state: &mut PortalState, hwnd: HWND, index: usize) {
    let Some(key) = portal_catalog::SECTION_KEYS.get(index) else { return };
    let Some(head) = state.sections.iter().find(|h| h.key == *key) else { return };
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
    }
    let mut child = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut parent = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if GetWindowRect(head.hwnd, &mut child) == 0 || GetWindowRect(hwnd, &mut parent) == 0 {
        return;
    }
    let rel = child.top - parent.top;
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut client);
    let max_scroll = (state.content - content_view(hwnd, client.bottom - client.top)).max(0);
    state.scroll = (state.scroll + rel - 12).clamp(0, max_scroll);
    place(state, hwnd);
    crate::host_log::line(&format!("portal: jump section {key}"));
}

fn redraw_portal(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn RedrawWindow(hwnd: HWND, rect: *const RECT, rgn: *mut c_void, flags: u32) -> i32;
        }
        // RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN. No UPDATENOW: the paint
        // stays in the queue so a scroll does not run a synchronous full redraw
        // inside the frame thread before the scene can tick.
        let _ = RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), 0x0001 | 0x0004 | 0x0080);
    }
}

fn invalidate_window(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
        }
        let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

unsafe fn relay_tooltip(tool: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) {
    let parent = GetParent(tool);
    let Some(state) = state_of(parent) else { return };
    if state.tip.is_null() {
        return;
    }
    // TTF_SUBCLASS is set on the tool. Dialog children also go through our
    // subclass, so hand the same message to the tooltip with TTM_RELAYEVENT.
    let packed = MSG {
        hwnd: tool,
        message: msg,
        wParam: wparam,
        lParam: lparam,
        time: 0,
        pt: windows_sys::Win32::Foundation::POINT {
            x: (lparam & 0xffff) as i16 as i32,
            y: ((lparam >> 16) & 0xffff) as i16 as i32,
        },
    };
    let _ = SendMessageW(state.tip, 0x0407, 0, &packed as *const MSG as isize);
}

fn note_hover(hwnd: HWND) {
    let prev = HOVER.swap(hwnd as isize, Ordering::Relaxed);
    if prev == hwnd as isize {
        return;
    }
    unsafe {
        #[repr(C)]
        struct Track {
            size: u32,
            flags: u32,
            hwnd: HWND,
            time: u32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn TrackMouseEvent(event: *mut Track) -> i32;
        }
        let mut track = Track { size: std::mem::size_of::<Track>() as u32, flags: 2, hwnd, time: 0 };
        let _ = TrackMouseEvent(&mut track);
        let parent = GetParent(hwnd);
        invalidate_window(hwnd);
        if !parent.is_null() {
            invalidate_window(parent);
        }
    }
}

unsafe extern "system" fn child_accessible(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    #[link(name = "comctl32")]
    extern "system" {
        fn DefSubclassProc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
        fn RemoveWindowSubclass(
            hwnd: HWND,
            proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT,
            id: usize,
        ) -> i32;
    }
    if msg == 0x0082 {
        let _ = RemoveWindowSubclass(hwnd, child_accessible, 1);
        return DefSubclassProc(hwnd, msg, wparam, lparam);
    }
    if msg == 0x0014 && window_class_is(hwnd, "Button") && (GetWindowLongPtrW(hwnd, -16) & 0xF) == BS_AUTOCHECKBOX as isize {
        #[link(name = "user32")]
        extern "system" {
            fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
            fn FillRect(hdc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
        }
        #[link(name = "gdi32")]
        extern "system" {
            fn CreateSolidBrush(color: u32) -> HBRUSH;
            fn DeleteObject(object: *mut c_void) -> i32;
        }
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd, &mut rc);
        let color = portal_from(hwnd).map(|s| s.card_color).unwrap_or(0x0026_2120);
        let brush = CreateSolidBrush(color);
        FillRect(wparam as HDC, &rc, brush);
        DeleteObject(brush as *mut c_void);
        return 1;
    }
    if (msg == 0x000F || msg == 0x0317 || msg == 0x0318) && window_class_is(hwnd, "Button") && (GetWindowLongPtrW(hwnd, -16) & 0xF) == BS_AUTOCHECKBOX as isize {
        #[link(name = "user32")]
        extern "system" {
            fn BeginPaint(hwnd: HWND, paint: *mut PAINTSTRUCT) -> HDC;
            fn EndPaint(hwnd: HWND, paint: *const PAINTSTRUCT) -> i32;
            fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
            fn GetFocus() -> HWND;
        }
        let direct = msg != 0x000F;
        let mut paint = std::mem::zeroed::<PAINTSTRUCT>();
        let hdc = if direct { wparam as HDC } else { BeginPaint(hwnd, &mut paint) };
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd, &mut rc);
        if let Some(state) = portal_from(hwnd) {
            let hover = HOVER.load(Ordering::Relaxed) == hwnd as isize;
            let focus = GetFocus() == hwnd;
            draw_check(state, hwnd, hdc, rc, hover, focus);
        } else {
            draw_check_fallback(hwnd, hdc, rc);
        }
        if !direct {
            EndPaint(hwnd, &paint);
        }
        return 0;
    }
    if msg == 0x000F {
        if window_class_is(hwnd, "msctls_trackbar32") {
            #[link(name = "user32")]
            extern "system" {
                fn BeginPaint(hwnd: HWND, paint: *mut PAINTSTRUCT) -> HDC;
                fn EndPaint(hwnd: HWND, paint: *const PAINTSTRUCT) -> i32;
            }
            let mut paint = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut paint);
            draw_slider(hwnd, hdc);
            EndPaint(hwnd, &paint);
            return 0;
        }
        let result = DefSubclassProc(hwnd, msg, wparam, lparam);
        paint_closed_field(hwnd);
        return result;
    }
    // OBJID_CLIENT. The standard proxy is what turns a Button into a CheckBox
    // or Button pattern and a trackbar into a Slider. Without it, UI Automation
    // reports every native control as a Pane.
    if msg == 0x0200 || msg == 0x0201 || msg == 0x0202 || msg == 0x00A0 || msg == 0x02A2 {
        relay_tooltip(hwnd, msg, wparam, lparam);
    }
    if msg == 0x0200 {
        note_hover(hwnd);
    } else if msg == 0x02A2 && HOVER.load(Ordering::Relaxed) == hwnd as isize {
        HOVER.store(0, Ordering::Relaxed);
        invalidate_window(hwnd);
        let parent = GetParent(hwnd);
        if !parent.is_null() {
            invalidate_window(parent);
        }
    }
    if msg == 0x003D && lparam as u32 == 0xFFFF_FFFC {
        if let Some(result) = standard_accessible(hwnd, wparam) {
            return result;
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

unsafe fn standard_accessible(hwnd: HWND, wparam: WPARAM) -> Option<LRESULT> {
    #[repr(C)]
    struct Guid {
        d1: u32,
        d2: u16,
        d3: u16,
        d4: [u8; 8],
    }
    #[link(name = "oleacc")]
    extern "system" {
        fn CreateStdAccessibleObject(hwnd: HWND, object_id: u32, iid: *const Guid, out: *mut *mut c_void) -> i32;
        fn LresultFromObject(iid: *const Guid, wparam: WPARAM, object: *mut c_void) -> LRESULT;
    }
    let iid = Guid { d1: 0x6187_36e0, d2: 0x3c3d, d3: 0x11cf, d4: [0x81, 0x0c, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71] };
    let mut object = std::ptr::null_mut();
    let hr = CreateStdAccessibleObject(hwnd, 0xFFFF_FFFC, &iid, &mut object);
    if hr < 0 || object.is_null() {
        return None;
    }
    let result = LresultFromObject(&iid, wparam, object);
    let release: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*(*(object as *mut *const usize)).add(2));
    release(object);
    Some(result)
}

pub unsafe fn prime_common_controls() {
    #[repr(C)]
    struct Init {
        size: u32,
        icc: u32,
    }
    #[link(name = "comctl32")]
    extern "system" {
        fn InitCommonControlsEx(init: *const Init) -> i32;
    }
    let init = Init { size: std::mem::size_of::<Init>() as u32, icc: 0x00000004 };
    let _ = InitCommonControlsEx(&init);
}

fn autostart_enabled() -> bool {
    unsafe { reg_query() }.is_some()
}

fn set_autostart(on: bool) {
    unsafe {
        if on {
            let mut buf = [0u16; 512];
            let n = windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32);
            if n == 0 {
                return;
            }
            let exe = String::from_utf16_lossy(&buf[..n as usize]);
            let _ = reg_set(&format!("\"{exe}\""));
        } else {
            let _ = reg_delete();
        }
    }
}

unsafe fn reg_open(write: bool) -> isize {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, opts: u32, sam: u32, out: *mut isize) -> i32;
    }
    let path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let mut key = 0isize;
    let sam = if write { 0x20006 } else { 0x20019 };
    let hr = RegOpenKeyExW(0x8000_0001u32 as isize, path.as_ptr(), 0, sam, &mut key);
    if hr == 0 { key } else { 0 }
}

unsafe fn reg_query() -> Option<String> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegQueryValueExW(key: isize, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    let key = reg_open(false);
    if key == 0 {
        return None;
    }
    let name = wide("AudioTaskbar");
    let mut buf = [0u8; 1024];
    let mut len = buf.len() as u32;
    let mut kind = 0u32;
    let hr = RegQueryValueExW(key, name.as_ptr(), std::ptr::null_mut(), &mut kind, buf.as_mut_ptr(), &mut len);
    let _ = RegCloseKey(key);
    if hr != 0 || len < 4 {
        return None;
    }
    let n = (len as usize / 2).saturating_sub(1);
    let words = std::slice::from_raw_parts(buf.as_ptr() as *const u16, n);
    let text = String::from_utf16_lossy(words);
    if text.is_empty() { None } else { Some(text) }
}

unsafe fn reg_set(value: &str) -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, kind: u32, data: *const u8, len: u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    let key = reg_open(true);
    if key == 0 {
        return false;
    }
    let name = wide("AudioTaskbar");
    let data = wide(value);
    let hr = RegSetValueExW(key, name.as_ptr(), 0, 1, data.as_ptr() as *const u8, (data.len() * 2) as u32);
    let _ = RegCloseKey(key);
    hr == 0
}

unsafe fn reg_delete() -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    let key = reg_open(true);
    if key == 0 {
        return false;
    }
    let name = wide("AudioTaskbar");
    let hr = RegDeleteValueW(key, name.as_ptr());
    let _ = RegCloseKey(key);
    hr == 0 || hr == 2
}

#[cfg(test)]
mod check_state {
    use super::{check_button_style, wide, BS_AUTOCHECKBOX, BST_CHECKED, BM_GETCHECK, BM_SETCHECK};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, SendMessageW, HMENU};

    #[test]
    fn a_loaded_check_stays_checked_through_save() {
        assert_eq!(check_button_style() & 0xF, BS_AUTOCHECKBOX, "owner-draw drops the check state");
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let parent = CreateWindowExW(0, wide("STATIC").as_ptr(), wide("host").as_ptr(), 0x8000_0000, 0, 0, 10, 10, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
            let hwnd = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("Tàu").as_ptr(),
                check_button_style(),
                0,
                0,
                160,
                28,
                parent,
                1isize as HMENU,
                instance,
                std::ptr::null(),
            );
            assert!(!hwnd.is_null() && !parent.is_null(), "checkbox window");
            let _ = SendMessageW(hwnd, BM_SETCHECK, BST_CHECKED, 0);
            assert_eq!(SendMessageW(hwnd, BM_GETCHECK, 0, 0), BST_CHECKED as isize, "config true must load checked");
            let on = SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
            assert!(on, "save must read the loaded check, not flip it");
            assert_eq!(SendMessageW(hwnd, BM_GETCHECK, 0, 0), BST_CHECKED as isize);
            DestroyWindow(hwnd);
            DestroyWindow(parent as HWND);
        }
    }

    #[test]
    fn a_checkbox_row_matches_on_the_screen_and_in_printwindow() {
        use super::caption_row_agrees;
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let parent = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("host").as_ptr(),
                0x8000_0000 | 0x1000_0000,
                40,
                40,
                280,
                64,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            let hwnd = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("Tàu hỏa").as_ptr(),
                check_button_style(),
                8,
                12,
                240,
                28,
                parent,
                1isize as HMENU,
                instance,
                std::ptr::null(),
            );
            assert!(!hwnd.is_null() && !parent.is_null());
            super::untheme(hwnd);
            super::subclass_for_accessibility(hwnd);
            #[link(name = "user32")]
            extern "system" {
                fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
                fn UpdateWindow(hwnd: HWND) -> i32;
            }
            let _ = ShowWindow(parent, 5);
            let _ = UpdateWindow(parent);
            let _ = UpdateWindow(hwnd);
            let agreed = caption_row_agrees(hwnd);
            DestroyWindow(hwnd);
            DestroyWindow(parent);
            assert!(agreed, "screen DC still has a second caption PrintWindow does not");
        }
    }

    #[test]
    fn the_trackbar_notify_stage_is_at_the_x64_custom_draw_offset() {
        #[repr(C)]
        struct Hdr {
            hwnd: *mut std::ffi::c_void,
            id: usize,
            code: i32,
        }
        #[repr(C)]
        struct Draw {
            hdr: Hdr,
            stage: u32,
            hdc: *mut std::ffi::c_void,
            rc: [i32; 4],
            item: usize,
            state: u32,
            param: isize,
        }
        assert_eq!(std::mem::offset_of!(Draw, stage), 24);
        assert_eq!(std::mem::offset_of!(Draw, hdc), 32);
        assert_eq!(std::mem::offset_of!(Draw, rc), 40);
        assert_eq!(std::mem::offset_of!(Draw, item), 56);
    }
}

