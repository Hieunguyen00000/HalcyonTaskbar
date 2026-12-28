//! TAP attach policy, Smart App Control, and the Explorer crash-loop breaker.
//! The Rust host never calls CreateRemoteThread and never requires Administrator.

use crate::time::CivilTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapAttachDecision {
    Reuse,
    Inject,
    RefuseLegacy,
}

pub fn tap_attach_decision(v3_alive: bool, v3_loaded: bool, explorer_has_tap: bool) -> TapAttachDecision {
    if v3_alive {
        TapAttachDecision::Reuse
    } else if explorer_has_tap && !v3_loaded {
        TapAttachDecision::RefuseLegacy
    } else {
        TapAttachDecision::Inject
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SacTapDecision {
    Proceed,
    SkipUnsigned,
    TrySigned,
}

pub const ERROR_INVALID_IMAGE_HASH: i32 = 577;
pub const ERROR_ACCESS_DENIED: i32 = 5;
pub const HRESULT_INVALID_IMAGE_HASH: i32 = 0x80070241u32 as i32;
pub const HRESULT_ACCESS_DENIED: i32 = 0x80070005u32 as i32;

pub fn sac_decision(sac_enabled: bool, has_authenticode: Option<bool>) -> SacTapDecision {
    if !sac_enabled {
        SacTapDecision::Proceed
    } else if has_authenticode == Some(false) {
        SacTapDecision::SkipUnsigned
    } else {
        SacTapDecision::TrySigned
    }
}

pub fn is_integrity_or_trust_failure(hr: i32) -> bool {
    if matches!(hr, HRESULT_INVALID_IMAGE_HASH | HRESULT_ACCESS_DENIED | ERROR_INVALID_IMAGE_HASH | ERROR_ACCESS_DENIED) {
        return true;
    }
    let u = hr as u32;
    if u & 0xFFFF0000 == 0x80070000 {
        let win32 = u & 0xFFFF;
        if win32 == ERROR_INVALID_IMAGE_HASH as u32 || win32 == ERROR_ACCESS_DENIED as u32 {
            return true;
        }
    }
    matches!(u, 0x800B0100 | 0x800B0109 | 0x800B010A | 0x800B0111 | 0x800B010B | 0x800B0104)
}

/// F8 hides the overlay. It does not detach the TAP. Only exit restores the taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectCommand {
    ToggleOverlay,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectGate {
    pub overlay_visible: bool,
    pub tap_applied: bool,
}

impl EffectGate {
    /// F8 hides or shows the overlay. The TAP DLL stays loaded either way.
    /// Turning the effect off still asks for a stock-fill restore when a patch may be present.
    pub fn apply(self, cmd: EffectCommand) -> Self {
        match cmd {
            EffectCommand::ToggleOverlay => Self { overlay_visible: !self.overlay_visible, tap_applied: self.tap_applied },
            EffectCommand::Exit => Self { overlay_visible: false, tap_applied: false },
        }
    }
}

/// Effect off restores the stock taskbar fill whenever a patch may still be on the bar.
/// The DLL stays loaded (F8 does not Detach). Exit is a separate path that also drops the host lease.
pub fn restore_on_effect_off(tap_attached: bool, fused: bool, tap_may_be_patched: bool) -> bool {
    tap_attached || fused || tap_may_be_patched
}

pub fn restore_after_attach(ok: bool, paused: bool, tap_may_be_patched: bool) -> bool {
    if ok { paused } else { tap_may_be_patched }
}

pub fn restore_at_startup(tap_service_alive: bool) -> bool {
    tap_service_alive
}

/// `WM_QUERYENDSESSION`. The shell window answers TRUE and does not restore yet.
pub const WM_QUERYENDSESSION: i32 = 0x0011;
/// `WM_ENDSESSION`. A nonzero wParam means the session is really ending.
pub const WM_ENDSESSION: i32 = 0x0016;

/// Only a real end-session (not a cancelled logoff, not the query) restores the bar.
pub fn is_session_ending(msg: i32, wparam: isize) -> bool {
    msg == WM_ENDSESSION && wparam != 0
}

pub fn needs_explorer_restart_for_exact_restore(tap_loaded: bool, exact_restore_loaded: bool) -> bool {
    tap_loaded && !exact_restore_loaded
}

/// Endpoint names the C# host tries, in order, with `InitializeXamlDiagnosticsEx`.
pub fn diag_endpoint(n: u32) -> String {
    format!("VisualDiagConnection{n}")
}

pub fn diag_endpoint_count() -> u32 {
    12
}

/// CLSID_TaskbarTap in Windows GUID memory order. Unchanged from the C++ DLL.
pub fn tap_clsid_fields() -> (u32, u16, u16, [u8; 8]) {
    (0xE8A3_1B2C, 0x7D4F, 0x4C19, [0xB6, 0xA1, 0x9F, 0x3E, 0x2C, 0x8D, 0x4A, 0x10])
}

#[derive(Clone, Debug)]
pub struct CrashLoopBreaker {
    attached_unix: Option<f64>,
    exits_in_window: i32,
    pub tripped: bool,
    pub reason: Option<String>,
}

impl CrashLoopBreaker {
    pub const WINDOW_SECS: f64 = 90.0;
    pub const EXITS_TO_TRIP: i32 = 2;

    pub fn new() -> Self {
        Self { attached_unix: None, exits_in_window: 0, tripped: false, reason: None }
    }

    pub fn record_attach(&mut self, now: CivilTime) {
        self.attached_unix = Some(now.unix_seconds());
    }

    pub fn on_explorer_exited(&mut self, now: CivilTime) -> bool {
        if self.tripped {
            return true;
        }
        let Some(attached) = self.attached_unix else { return false };
        let since = now.unix_seconds() - attached;
        if since >= 0.0 && since < Self::WINDOW_SECS {
            self.exits_in_window += 1;
            if self.exits_in_window >= Self::EXITS_TO_TRIP {
                self.tripped = true;
                self.reason = Some("explorer-exited-soon-after-attach".into());
                return true;
            }
        }
        false
    }

    pub fn allows_attach(&self) -> bool {
        !self.tripped
    }
}

/// Named events shared with the existing C++ TaskbarTap.dll (protocol v3 / v5.5).
pub mod tap_events {
    pub const READY: &str = r"Local\AudioTaskbar.Tap.Ready";
    pub const RESTORE: &str = r"Local\AudioTaskbar.Tap.Restore";
    pub const STOP: &str = r"Local\AudioTaskbar.Tap.Stop";
    pub const STOPPED: &str = r"Local\AudioTaskbar.Tap.Stopped";
    pub const APPLIED: &str = r"Local\AudioTaskbar.Tap.Applied";
    pub const APPLY: &str = r"Local\AudioTaskbar.Tap.Apply";
    pub const ALIVE3: &str = r"Local\AudioTaskbar.Tap.Alive3";
    pub const LOADED3: &str = r"Local\AudioTaskbar.Tap.Loaded3";
    pub const RESTORED: &str = r"Local\AudioTaskbar.Tap.Restored";
    pub const HOST_LEASE: &str = r"Local\AudioTaskbar.Tap.HostLease";
    pub const EXACT_RESTORE: &str = r"Local\AudioTaskbar.Tap.ExactRestore";
    pub const TRAY_DARK: &str = r"Local\AudioTaskbar.Tap.TrayDark";
    pub const TRAY_THEMED: &str = r"Local\AudioTaskbar.Tap.TrayThemed";
    pub const TRAY_WHITE2: &str = r"Local\AudioTaskbar.Tap.TrayWhite2";
    pub const SINGLETON: &str = r"Local\Hieunv1.AudioTaskbar.Singleton";
    pub const SHOW_PORTAL: &str = r"Local\AudioTaskbar.Cmd.ShowPortal";
    /// CLSID implemented by TaskbarTap.dll. Unchanged.
    pub const TAP_CLSID: &str = "E8A31B2C-7D4F-4C19-B6A1-9F3E2C8D4A10";
}
