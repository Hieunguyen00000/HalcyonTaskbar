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
/// pixels change. While Task View is covering the screen, re-assert every tick:
/// the shell keeps inserting its frame between the taskbar and the scene.
pub fn needs_z_order(place_changed: bool, frame: u32, hold_band: bool) -> bool {
    hold_band || place_changed || frame % 2 == 0
}

/// Win+Tab (and the older multitasking frame). Quick Settings and the
/// notification center reuse the island class, but they are small corner
/// windows, not a covering frame.
pub fn is_task_view_class(class: &str) -> bool {
    matches!(class, "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow")
}

/// Hide only for a real full-screen app. Task View covers the monitor and must
/// leave the scene up, even when its process is not one of the named shells.
pub fn hide_for_fullscreen(covers: bool, shell_process: bool, class: &str) -> bool {
    covers && !shell_process && !is_task_view_class(class)
}

/// Keep the scene in the taskbar's topmost band. A covering Task View window
/// qualifies. A corner flyout that shares the island class (Win+A, Win+N) does
/// not: pulling the taskbar to the top of the band would put it over that flyout.
pub fn hold_taskbar_band(class: &str, fg_w: i32, fg_h: i32, mon_w: i32, mon_h: i32) -> bool {
    match class {
        "MultitaskingViewFrame" => true,
        "XamlExplorerHostIslandWindow" => mon_w > 0 && mon_h > 0 && fg_w >= mon_w.saturating_sub(64) && fg_h >= (mon_h.saturating_mul(3)) / 4,
        _ => false,
    }
}

/// A cloaked or hidden taskbar is not painted. Sitting under it leaves the
/// strip as Task View's blur. The scene then has to be its own topmost window
/// on that rectangle. Alt+Tab leaves the taskbar visible, so it stays tucked
/// underneath.
pub fn raise_scene_over_task_view(hold: bool, taskbar_visible: bool, taskbar_cloaked: bool, frame_covers: bool) -> bool {
    // A full-screen Task View frame paints its own strip. Alt+Tab's frame does
    // not cover the monitor, and the real taskbar stays visible, so the scene
    // stays tucked under it.
    hold && (frame_covers || taskbar_cloaked || !taskbar_visible)
}

/// The smoke probe is a window this process sized to the screen. It must hide
/// the overlay even when it never becomes the foreground, and even when a
/// shell flyout is also up.
pub fn hide_for_covering_probe(probe_visible: bool, covers: bool) -> bool {
    probe_visible && covers
}

/// Task View wants a short tick so a shell reorder cannot leave the scene under
/// the blur. Every other state keeps the calm-scene delay.
pub fn z_order_delay_ms(calm_delay: u32, hold_band: bool) -> u32 {
    if hold_band {
        calm_delay.min(32)
    } else {
        calm_delay
    }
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

/// Clear weather can reuse a frame. Rain, snow, and storms have to keep moving.
pub fn calm_weather(rain: f32, snow: f32, storm: bool) -> bool {
    rain < 0.05 && snow < 0.05 && !storm
}

/// Calm scenes are redrawn at 10 Hz. Weather scenes stay at 30 Hz.
pub fn frame_bucket(time_secs: f64, calm: bool) -> i64 {
    let hz = if calm { 10.0 } else { 30.0 };
    (time_secs * hz) as i64
}

/// Skip GDI when the cached frame is still the one this time bucket would draw.
pub fn reuse_cached_frame(calm: bool, bucket: i64, painted: i64, has_frame: bool, place_changed: bool, shown: bool) -> bool {
    calm && bucket == painted && has_frame && !place_changed && shown
}

/// The hidden message window other processes look up with `FindWindow`.
pub const HOST_CLASS: &str = "HalcyonRustHost";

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
        // Task View is Explorer covering the monitor. It must not hide the scene.
        assert!(!is_fullscreen_app(true, 50, 10, 50));
        // Edge F11 is a foreign window covering the monitor.
        assert!(is_fullscreen_app(true, 80, 10, 50));
        assert_eq!(HOST_CLASS, "HalcyonRustHost");
    }

    #[test]
    fn a_calm_scene_reuses_the_cached_frame_and_weather_does_not() {
        assert!(calm_weather(0.0, 0.0, false));
        assert!(!calm_weather(0.4, 0.0, false));
        assert!(!calm_weather(0.0, 0.2, false));
        assert!(!calm_weather(0.0, 0.0, true));
        let calm = calm_weather(0.0, 0.0, false);
        let bucket = frame_bucket(1.05, calm);
        assert_eq!(bucket, frame_bucket(1.09, true));
        assert_ne!(bucket, frame_bucket(1.05, false));
        assert!(reuse_cached_frame(true, bucket, bucket, true, false, true));
        assert!(!reuse_cached_frame(true, bucket, bucket - 1, true, false, true));
        assert!(!reuse_cached_frame(true, bucket, bucket, true, true, true));
        assert!(!reuse_cached_frame(false, bucket, bucket, true, false, true));
        assert!(needs_z_order(false, 2, false));
        assert!(!needs_z_order(false, 1, false));
        assert!(needs_z_order(false, 1, true));
    }

    #[test]
    fn task_view_stays_up_and_holds_the_taskbar_band() {
        assert!(is_task_view_class("MultitaskingViewFrame"));
        assert!(is_task_view_class("XamlExplorerHostIslandWindow"));
        assert!(!is_task_view_class("Chrome_WidgetWin_1"));
        assert!(!is_task_view_class("HalcyonFullscreenProbe"));
        // Edge F11 still hides. Task View does not, even if it is not Explorer.
        assert!(hide_for_fullscreen(true, false, "Chrome_WidgetWin_1"));
        assert!(!hide_for_fullscreen(true, true, "Chrome_WidgetWin_1"));
        assert!(!hide_for_fullscreen(true, false, "MultitaskingViewFrame"));
        assert!(!hide_for_fullscreen(true, false, "XamlExplorerHostIslandWindow"));
        assert!(!hide_for_fullscreen(false, false, "XamlExplorerHostIslandWindow"));
        // Win+Tab fills the screen. Win+A is the same class and a small panel.
        assert!(hold_taskbar_band("MultitaskingViewFrame", 400, 300, 1920, 1080));
        assert!(hold_taskbar_band("XamlExplorerHostIslandWindow", 1920, 1080, 1920, 1080));
        assert!(hold_taskbar_band("XamlExplorerHostIslandWindow", 1920, 1032, 1920, 1080));
        assert!(!hold_taskbar_band("XamlExplorerHostIslandWindow", 400, 640, 1920, 1080));
        assert!(!hold_taskbar_band("Windows.UI.Core.CoreWindow", 1920, 1080, 1920, 1080));
        assert_eq!(z_order_delay_ms(250, true), 32);
        assert_eq!(z_order_delay_ms(33, false), 33);
        assert!(raise_scene_over_task_view(true, false, false, false));
        assert!(raise_scene_over_task_view(true, true, true, false));
        assert!(raise_scene_over_task_view(true, true, false, true));
        assert!(!raise_scene_over_task_view(true, true, false, false));
        assert!(!raise_scene_over_task_view(false, false, true, true));
        assert!(hide_for_covering_probe(true, true));
        assert!(!hide_for_covering_probe(true, false));
        assert!(!hide_for_covering_probe(false, true));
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
