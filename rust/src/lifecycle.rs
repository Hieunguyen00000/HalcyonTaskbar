//! Explorer restart and TaskbarCreated. F8 never detaches the TAP.
//! Turning the effect off asks the loaded TAP to restore the stock fill.
//! Apply and restore are serialized. A restore the TAP did not acknowledge stays owed.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::safety::{restore_on_effect_off, EffectCommand, EffectGate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyEffect {
    Debounced,
    Shown,
    Hidden,
    HiddenRestore,
}

#[derive(Clone, Debug)]
pub struct ShellSession {
    pub gate: EffectGate,
    pub explorer_pid: Option<u32>,
    pub safe_mode: bool,
    pub fused: bool,
    pub may_be_patched: bool,
    last_toggle_ms: u64,
}

impl ShellSession {
    pub fn new() -> Self {
        Self {
            gate: EffectGate { overlay_visible: true, tap_applied: false },
            explorer_pid: None,
            safe_mode: true,
            fused: false,
            may_be_patched: false,
            last_toggle_ms: 0,
        }
    }

    pub fn toggle_hotkey(&mut self) -> HotkeyEffect {
        self.toggle_at(self.last_toggle_ms.saturating_add(1000))
    }

    /// Ignore a second toggle within 350 ms (the C# host does this for synthesized key repeats).
    pub fn toggle_at(&mut self, now_ms: u64) -> HotkeyEffect {
        if now_ms.saturating_sub(self.last_toggle_ms) < 350 && self.last_toggle_ms != 0 {
            return HotkeyEffect::Debounced;
        }
        self.last_toggle_ms = now_ms;
        let was_on = self.gate.overlay_visible;
        let restore = was_on && restore_on_effect_off(self.gate.tap_applied, self.fused, self.may_be_patched);
        self.gate = self.gate.apply(EffectCommand::ToggleOverlay);
        if !was_on {
            HotkeyEffect::Shown
        } else if restore {
            self.fused = false;
            HotkeyEffect::HiddenRestore
        } else {
            HotkeyEffect::Hidden
        }
    }

    pub fn exit(&mut self) {
        self.gate = self.gate.apply(EffectCommand::Exit);
        self.fused = false;
        self.may_be_patched = false;
    }

    /// Explorer restart / TaskbarCreated: reattach while this session still owns
    /// the TAP. F8 hides the overlay and does not clear that ownership.
    pub fn on_taskbar_created(&self) -> bool {
        self.gate.tap_applied
    }

    pub fn note_attached(&mut self, pid: u32) {
        self.explorer_pid = Some(pid);
        self.gate.tap_applied = true;
        self.may_be_patched = true;
        self.safe_mode = false;
    }

    pub fn note_safe(&mut self) {
        self.safe_mode = true;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapRestoreOutcome {
    NotNeeded,
    Restored,
    NoAck,
    NoService,
}

/// The TAP worker the gate talks to. Tests supply a fake; the Windows host would signal named events.
pub trait TapChannel: Send + Sync {
    fn service_alive(&self) -> bool;
    fn signal_restore(&self) -> bool;
    fn signal_apply(&self);
}

/// Whether this process has asked the TAP to patch the bar since the last acknowledged restore.
/// Apply and restore hold the same lock for the whole signal, so a quick off → on cannot reorder.
pub struct TapRestoreGate {
    may_be_patched: Mutex<bool>,
}

impl TapRestoreGate {
    pub fn new() -> Self {
        Self { may_be_patched: Mutex::new(false) }
    }

    pub fn may_be_patched(&self) -> bool {
        *self.may_be_patched.lock().expect("tap restore gate")
    }

    pub fn note_apply_requested(&self) {
        *self.may_be_patched.lock().expect("tap restore gate") = true;
    }

    pub fn note_unknown_state(&self) {
        *self.may_be_patched.lock().expect("tap restore gate") = true;
    }

    pub fn apply(&self, channel: &dyn TapChannel) {
        let mut flag = self.may_be_patched.lock().expect("tap restore gate");
        *flag = true;
        channel.signal_apply();
    }

    pub fn restore(&self, channel: &dyn TapChannel) -> TapRestoreOutcome {
        let mut flag = self.may_be_patched.lock().expect("tap restore gate");
        if !*flag {
            return TapRestoreOutcome::NotNeeded;
        }
        if !channel.service_alive() {
            return TapRestoreOutcome::NoService;
        }
        let acked = channel.signal_restore();
        if acked {
            *flag = false;
        }
        if acked {
            TapRestoreOutcome::Restored
        } else {
            TapRestoreOutcome::NoAck
        }
    }
}

impl Default for TapRestoreGate {
    fn default() -> Self {
        Self::new()
    }
}

fn restore_log(outcome: TapRestoreOutcome) -> &'static str {
    match outcome {
        TapRestoreOutcome::Restored => "TAP: taskbar background restored (TAP stays loaded for the next run).",
        TapRestoreOutcome::NotNeeded => "TAP: restore not needed (no patch applied since the last restore).",
        TapRestoreOutcome::NoService => "TAP: restore skipped — no TAP service in the current Explorer (stock taskbar).",
        TapRestoreOutcome::NoAck => "TAP: restore signaled (no acknowledgement in time — will retry on exit).",
    }
}

/// Host-side apply / restore / shutdown over a shared gate. Attach handles are not required to restore.
pub struct TaskbarTapHost {
    channel: Arc<dyn TapChannel>,
    gate: Arc<TapRestoreGate>,
    attached: AtomicBool,
}

impl TaskbarTapHost {
    pub fn new(channel: Arc<dyn TapChannel>, gate: Arc<TapRestoreGate>) -> Self {
        Self { channel, gate, attached: AtomicBool::new(false) }
    }

    pub fn is_attached(&self) -> bool {
        self.attached.load(Ordering::SeqCst)
    }

    pub fn may_be_patched(&self) -> bool {
        self.gate.may_be_patched()
    }

    pub fn gate(&self) -> &Arc<TapRestoreGate> {
        &self.gate
    }

    pub fn request_restore(&self, log: &mut Vec<String>) -> TapRestoreOutcome {
        let outcome = self.gate.restore(self.channel.as_ref());
        log.push(restore_log(outcome).to_string());
        outcome
    }

    pub fn request_apply(&self, log: &mut Vec<String>) {
        self.gate.apply(self.channel.as_ref());
        log.push("TAP: reapply signaled.".into());
    }

    /// Final restore on exit. A second call is a no-op once the first one was acknowledged.
    pub fn shutdown(&self, log: &mut Vec<String>) -> TapRestoreOutcome {
        let outcome = self.request_restore(log);
        self.attached.store(false, Ordering::SeqCst);
        outcome
    }

    pub fn emergency_restore(channel: &dyn TapChannel, gate: &TapRestoreGate, log: &mut Vec<String>) -> TapRestoreOutcome {
        if gate.may_be_patched() {
            Self::restore_live_tap(channel, gate, log, false)
        } else {
            TapRestoreOutcome::NotNeeded
        }
    }

    pub fn restore_live_tap(channel: &dyn TapChannel, gate: &TapRestoreGate, log: &mut Vec<String>, unknown_state: bool) -> TapRestoreOutcome {
        if unknown_state {
            gate.note_unknown_state();
        }
        let outcome = gate.restore(channel);
        if outcome != TapRestoreOutcome::NotNeeded {
            log.push(format!("TAP: live restore → {outcome:?}."));
        }
        outcome
    }
}

/// Hide our windows, then the TAP fill, then composition. A failing step does not stop the later ones.
pub fn taskbar_handback(
    hide: impl FnOnce() -> Result<(), String>,
    restore_tap: impl FnOnce() -> Result<TapRestoreOutcome, String>,
    restore_composition: impl FnOnce() -> Result<(), String>,
    log: &mut Vec<String>,
) -> TapRestoreOutcome {
    if let Err(err) = hide() {
        log.push(format!("Handback: hiding windows failed: {err}"));
    }
    let outcome = match restore_tap() {
        Ok(outcome) => outcome,
        Err(err) => {
            log.push(format!("Handback: TAP restore failed: {err}"));
            TapRestoreOutcome::NoAck
        }
    };
    if let Err(err) = restore_composition() {
        log.push(format!("Handback: composition restore failed: {err}"));
    }
    outcome
}

/// Result of one shell-notify message. `QUERYENDSESSION` never blocks logoff and does not restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellNotifyEffect {
    pub result: Option<i32>,
    pub session_ending: bool,
}

pub fn shell_notify_wnd_proc(msg: i32, wparam: isize) -> ShellNotifyEffect {
    if msg == crate::safety::WM_QUERYENDSESSION {
        ShellNotifyEffect { result: Some(1), session_ending: false }
    } else if crate::safety::is_session_ending(msg, wparam) {
        ShellNotifyEffect { result: Some(0), session_ending: true }
    } else {
        ShellNotifyEffect { result: None, session_ending: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccentPolicy {
    pub accent_state: i32,
    pub accent_flags: i32,
    pub gradient_color: u32,
    pub animation_id: i32,
}

pub const ACCENT_DISABLED: i32 = 0;
pub const ACCENT_ENABLE_TRANSPARENTGRADIENT: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OriginalComposition {
    pub accent: Option<AccentPolicy>,
    pub backdrop: Option<i32>,
}

pub trait CompositionApi {
    fn try_read_accent(&mut self, hwnd: i64) -> Result<Option<AccentPolicy>, CompError>;
    fn write_accent(&mut self, hwnd: i64, accent: &AccentPolicy) -> Result<bool, CompError>;
    fn try_read_backdrop(&mut self, hwnd: i64) -> Result<Option<i32>, CompError>;
    fn write_backdrop(&mut self, hwnd: i64, backdrop: i32) -> Result<(), CompError>;
    fn notify_composition_changed(&mut self, hwnd: i64) -> Result<(), CompError>;
}

/// Captures each bar's accent and backdrop once, before the first write, and puts that exact pair back.
pub struct TaskbarTransparency<A> {
    pub api: A,
    originals: HashMap<i64, OriginalComposition>,
    pub desired: bool,
    pub effective: bool,
    pub status: String,
}

impl<A: CompositionApi> TaskbarTransparency<A> {
    pub fn new(api: A) -> Self {
        Self {
            api,
            originals: HashMap::new(),
            desired: false,
            effective: false,
            status: "idle".into(),
        }
    }

    pub fn modified_len(&self) -> usize {
        self.originals.len()
    }

    pub fn apply(&mut self, hwnds: &[i64], desired: bool) {
        self.desired = desired;
        if !desired {
            self.restore();
            self.status = "disabled".into();
            self.effective = false;
            return;
        }
        let mut applied = 0i32;
        for &hwnd in hwnds {
            match self.apply_one(hwnd) {
                Ok(true) => applied += 1,
                Ok(false) | Err(CompError) => {}
            }
        }
        self.status = if applied > 0 {
            "accent-applied (may be ignored on XAML taskbar)".into()
        } else {
            "accent-failed".into()
        };
    }

    fn apply_one(&mut self, hwnd: i64) -> Result<bool, CompError> {
        if !self.originals.contains_key(&hwnd) {
            let accent = self.api.try_read_accent(hwnd)?;
            let backdrop = self.api.try_read_backdrop(hwnd)?;
            self.originals.insert(hwnd, OriginalComposition { accent, backdrop });
        }
        let policy = AccentPolicy {
            accent_state: ACCENT_ENABLE_TRANSPARENTGRADIENT,
            accent_flags: 2,
            gradient_color: 0,
            animation_id: 0,
        };
        let wrote = self.api.write_accent(hwnd, &policy)?;
        self.api.write_backdrop(hwnd, 1)?;
        Ok(wrote)
    }

    pub fn reapply(&mut self, hwnds: &[i64]) {
        if !self.desired {
            return;
        }
        self.apply(hwnds, true);
    }

    pub fn restore(&mut self) {
        let hwnds: Vec<i64> = self.originals.keys().copied().collect();
        for hwnd in hwnds {
            let Some(original) = self.originals.get(&hwnd).copied() else { continue };
            let accent = original.accent.unwrap_or(AccentPolicy {
                accent_state: ACCENT_DISABLED,
                ..AccentPolicy::default()
            });
            if self.api.write_accent(hwnd, &accent).is_err() {
                continue;
            }
            if self.api.notify_composition_changed(hwnd).is_err() {
                continue;
            }
            if self.api.write_backdrop(hwnd, original.backdrop.unwrap_or(0)).is_err() {
                continue;
            }
        }
        self.originals.clear();
        self.effective = false;
    }

    pub fn dispose(&mut self) {
        self.restore();
    }
}
