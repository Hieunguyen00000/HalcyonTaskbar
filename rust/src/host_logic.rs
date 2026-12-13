//! Decisions the Windows host makes without calling Win32. The live bugs
//! (F8 leaving the bar hidden, a 2 px auto-hide strip, a foreground window
//! covering the monitor) are pinned down here so they can be tested on Linux.

/// After the effect is paused the overlay must be marked hidden. Otherwise the
/// next paint thinks it is already shown and never calls `ShowWindow` again.
pub fn shown_after_pause() -> bool {
    false
}

/// `SWP_SHOWWINDOW` is required when the place moved or the overlay was hidden.
pub fn needs_show(shown: bool, place_changed: bool) -> bool {
    !shown || place_changed
}

/// Re-assert z-order on a place change and every other tick, not only when the
/// pixels change. The taskbar and Task View can climb above the overlay.
pub fn needs_z_order(place_changed: bool, frame: u32) -> bool {
    place_changed || frame % 2 == 0
}

/// A 0×0 hwnd is not a bar. A strip of 4 px or less is auto-hide (Win11 often
/// leaves a 2 px sliver) and the overlay must hide rather than sit on it.
pub fn bar_visibility(w: i32, h: i32) -> BarVisibility {
    if w <= 0 || h <= 0 {
        BarVisibility::Skip
    } else if w <= 4 || h <= 4 {
        BarVisibility::AutoHidden
    } else {
        BarVisibility::Shown
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarVisibility {
    Skip,
    AutoHidden,
    Shown,
}

/// Foreground window covers the monitor the way `TaskbarService.IsFullscreenOnBounds` does.
pub fn covers_monitor(fg_x: i32, fg_y: i32, fg_w: i32, fg_h: i32, mon_x: i32, mon_y: i32, mon_w: i32, mon_h: i32) -> bool {
    (fg_x - mon_x).abs() <= 8 && (fg_y - mon_y).abs() <= 8 && (fg_w - mon_w).abs() <= 16 && (fg_h - mon_h).abs() <= 16
}

/// Full-screen app: covers the monitor, and is not us and not Explorer.
pub fn is_fullscreen_app(covers: bool, fg_pid: u32, self_pid: u32, explorer_pid: u32) -> bool {
    covers && fg_pid != 0 && fg_pid != self_pid && (explorer_pid == 0 || fg_pid != explorer_pid)
}

/// Task View, Start, and Search are full-screen shell windows. They must not
/// count as "hide when fullscreen" — the scene stays up, as in the C# host.
pub fn is_shell_process(name: &str) -> bool {
    let file = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let stem = file.split('.').next().unwrap_or(file);
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "explorer" | "searchhost" | "shellexperiencehost" | "startmenuexperiencehost"
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostRoute {
    Tray,
    TaskbarCreated,
    Timer,
    Hotkey,
    Other,
}

/// Explorer delivers the tray click with `SendMessage`, which enters the window
/// procedure directly and never appears as a queued `GetMessage` result.
pub fn route_host_message(msg: u32, tray_callback: u32, taskbar_created: u32) -> HostRoute {
    if tray_callback != 0 && msg == tray_callback {
        HostRoute::Tray
    } else if taskbar_created != 0 && msg == taskbar_created {
        HostRoute::TaskbarCreated
    } else if msg == 0x0113 {
        HostRoute::Timer
    } else if msg == 0x0312 {
        HostRoute::Hotkey
    } else {
        HostRoute::Other
    }
}

/// Index of a settings combo from the value stored in config. Unknown values
/// stay on the first entry, which is the localized default.
pub fn combo_index(ids: &[&str], value: &str) -> usize {
    ids.iter().position(|id| *id == value).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f8_hide_then_show_marks_the_overlay_hidden_so_it_is_shown_again() {
        let mut shown = true;
        shown = shown_after_pause();
        assert!(!shown);
        assert!(needs_show(shown, false), "a hidden overlay must be shown even if the place did not move");
        shown = true;
        assert!(!needs_show(shown, false));
        assert!(needs_show(shown, true));
    }

    #[test]
    fn two_pixel_bar_is_auto_hide_and_empty_is_skipped() {
        assert_eq!(bar_visibility(0, 0), BarVisibility::Skip);
        assert_eq!(bar_visibility(1920, 2), BarVisibility::AutoHidden);
        assert_eq!(bar_visibility(2, 48), BarVisibility::AutoHidden);
        assert_eq!(bar_visibility(1920, 60), BarVisibility::Shown);
    }

    #[test]
    fn fullscreen_is_a_foreign_window_covering_the_monitor() {
        assert!(covers_monitor(0, 0, 1920, 1080, 0, 0, 1920, 1080));
        assert!(!covers_monitor(0, 0, 800, 600, 0, 0, 1920, 1080));
        assert!(is_fullscreen_app(true, 40, 10, 4));
        assert!(!is_fullscreen_app(true, 10, 10, 4));
        assert!(!is_fullscreen_app(true, 4, 10, 4));
        assert!(!is_fullscreen_app(false, 40, 10, 4));
        assert!(is_shell_process(r"C:\Windows\explorer.exe"));
        assert!(is_shell_process("ShellExperienceHost.exe"));
        assert!(is_shell_process("StartMenuExperienceHost"));
        assert!(!is_shell_process("msedge.exe"));
    }

    #[test]
    fn tray_callback_is_routed_to_the_window_procedure() {
        assert_eq!(route_host_message(0x8014, 0x8014, 0xC000), HostRoute::Tray);
        assert_eq!(route_host_message(0xC000, 0x8014, 0xC000), HostRoute::TaskbarCreated);
        assert_eq!(route_host_message(0x0113, 0x8014, 0xC000), HostRoute::Timer);
        assert_eq!(route_host_message(0x0312, 0x8014, 0xC000), HostRoute::Hotkey);
        assert_eq!(route_host_message(0x000F, 0x8014, 0xC000), HostRoute::Other);
    }

    #[test]
    fn settings_combo_reads_the_stored_config_value() {
        let regions = ["auto", "hcmc", "hanoi", "tokyo", "paris"];
        assert_eq!(combo_index(&regions, "hcmc"), 1);
        let weather = ["live", "random", "sunny"];
        assert_eq!(combo_index(&weather, "random"), 1);
        let season = ["real", "cycle", "spring"];
        assert_eq!(combo_index(&season, "cycle"), 1);
        assert_eq!(combo_index(&regions, "nope"), 0);
    }
}
