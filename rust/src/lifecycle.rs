//! Explorer restart and TaskbarCreated. F8 never detaches the TAP.
//! Turning the effect off asks the loaded TAP to restore the stock fill.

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
