//! Explorer restart and TaskbarCreated. F8 never detaches the TAP.

use crate::safety::{EffectCommand, EffectGate};

#[derive(Clone, Debug)]
pub struct ShellSession {
    pub gate: EffectGate,
    pub explorer_pid: Option<u32>,
    pub safe_mode: bool,
}

impl ShellSession {
    pub fn new() -> Self {
        Self {
            gate: EffectGate { overlay_visible: true, tap_applied: false },
            explorer_pid: None,
            safe_mode: true,
        }
    }

    pub fn toggle_hotkey(&mut self) {
        self.gate = self.gate.apply(EffectCommand::ToggleOverlay);
    }

    pub fn exit(&mut self) {
        self.gate = self.gate.apply(EffectCommand::Exit);
    }

    /// Explorer restart / TaskbarCreated: reattach while this session still owns
    /// the TAP. F8 hides the overlay and does not clear that ownership.
    pub fn on_taskbar_created(&self) -> bool {
        self.gate.tap_applied
    }

    pub fn note_attached(&mut self, pid: u32) {
        self.explorer_pid = Some(pid);
        self.gate.tap_applied = true;
        self.safe_mode = false;
    }

    pub fn note_safe(&mut self) {
        self.safe_mode = true;
    }
}
