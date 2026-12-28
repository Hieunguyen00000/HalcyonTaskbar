//! Row-level ports of LayoutTests, SecondaryStartLayoutTests, TaskbarRestoreTests,
//! PortalLayoutTests, PortalScrollBarTests, and PortalFormV54Tests.
//!
//! A case is N/A only when the C# assertion measures a live WinForms control
//! (Bounds, DrawToBitmap, TextRenderer) or greps C# source. Sequencing policy
//! is asserted here with the same fakes the C# suite uses.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use halcyon::color::Rgba;
use halcyon::config::{self, AppConfig};
use halcyon::i18n;
use halcyon::layout::{self, LayoutSnapshot, OverlayRetention, Rect, RegionsHold, TaskbarInfo};
use halcyon::lifecycle::{
    self, AccentPolicy, CompositionApi, ShellNotifyEffect, TapChannel, TapRestoreGate, TapRestoreOutcome, TaskbarTapHost,
    TaskbarTransparency, ACCENT_DISABLED, ACCENT_ENABLE_TRANSPARENTGRADIENT,
};
use halcyon::portal::{CloseChoice, Portal};
use halcyon::portal_view::{self, ComboArrow, PanelPalette, PortalView, ScrollPalette, WheelTarget};
use halcyon::regions;
use halcyon::safety;
use halcyon::weather::WeatherSnapshot;

const PRIMARY: i64 = 0x100;
const SECONDARY: i64 = 0x200;
const OTHER_SECONDARY: i64 = 0x300;
const PRIMARY_BOUNDS: Rect = Rect { x: 0, y: 1032, w: 1920, h: 48 };
const SECONDARY_BOUNDS: Rect = Rect { x: -1920, y: 1032, w: 1920, h: 48 };
const BAR: i64 = 0x1234;
const SECOND: i64 = 0x5678;
const THIRD: i64 = 0x9abc;

fn csharp_round(v: f64) -> i32 {
    let floor = v.floor();
    let frac = v - floor;
    if (frac - 0.5).abs() < 1e-9 {
        let down = floor as i32;
        if down % 2 == 0 { down } else { down + 1 }
    } else {
        v.round() as i32
    }
}

fn bar(x: i32, w: i32, h: i32, icons: &[(i32, i32)]) -> (Rect, Vec<Rect>) {
    let bounds = Rect::new(x, 1080 - h, w, h);
    let cutouts = icons.iter().map(|(l, r)| Rect::new(x + *l, 1080 - h, r - l, h)).collect();
    (bounds, cutouts)
}

fn assert_no_overlap(spans: &[(i32, i32)], bounds: Rect, cutouts: &[Rect], guard: i32) {
    for s in spans {
        assert!(s.0 < s.1);
        assert!((0..=bounds.w).contains(&s.0));
        assert!((0..=bounds.w).contains(&s.1));
        for c in cutouts {
            let l = c.x - bounds.x - guard;
            let r = c.right() - bounds.x + guard;
            assert!(s.1 <= l || s.0 >= r, "span {}-{} overlaps icon {l}-{r}", s.0, s.1);
        }
    }
}

fn intersects(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

fn near(a: Rgba, b: Rgba, slop: i32) -> bool {
    (a.r as i32 - b.r as i32).abs() <= slop && (a.g as i32 - b.g as i32).abs() <= slop && (a.b as i32 - b.b as i32).abs() <= slop
}

fn snap(bounds: Rect, source: &str, uia: i32, tray: Rect, task: Rect, items: Vec<Rect>) -> LayoutSnapshot {
    LayoutSnapshot { bounds, items, task_area: task, tray_area: tray, source: source.into(), uia_count: uia }
}

fn view_at(scale: f32, viewport: i32) -> PortalView {
    let dpi = (96.0 * scale).round() as i32;
    let mut view = PortalView::open(Portal::open(AppConfig::fresh()), viewport, dpi);
    view.set_settings_expanded(true);
    view.set_sound_expanded(true);
    view
}

fn view_lang(lang: &str, viewport: i32) -> PortalView {
    let mut cfg = AppConfig::fresh();
    cfg.language = lang.into();
    let mut view = PortalView::open(Portal::open(cfg), viewport, 120);
    view.set_settings_expanded(true);
    view.set_sound_expanded(true);
    view
}

fn combo_index(view: &PortalView, id: &str) -> usize {
    view.combos.iter().position(|c| c.id == id).unwrap_or_else(|| panic!("missing combo {id}"))
}

// --- LayoutTests (16 cases) ---

#[test]
fn no_icons_gives_one_full_span() {
    let (bounds, cutouts) = bar(0, 1920, 48, &[]);
    assert_eq!(layout::free_spans(&cutouts, bounds, 1920, 10, 8), vec![(0, 1920)]);
}

#[test]
fn spans_avoid_every_icon_with_guard() {
    let (bounds, cutouts) = bar(0, 1920, 48, &[(8, 198), (516, 1403), (1653, 1920)]);
    let spans = layout::free_spans(&cutouts, bounds, 1920, 12, 8);
    assert_no_overlap(&spans, bounds, &cutouts, 12);
    assert_eq!(spans.len(), 2);
}

#[test]
fn overlapping_and_duplicate_cutouts() {
    let icons = [(500, 900), (800, 1000), (800, 1000), (950, 1100), (1090, 1095)];
    let (bounds, cutouts) = bar(0, 1920, 48, &icons);
    let spans = layout::free_spans(&cutouts, bounds, 1920, 6, 8);
    assert_no_overlap(&spans, bounds, &cutouts, 6);
    assert_eq!(spans, vec![(0, 494), (1106, 1920)]);
}

#[test]
fn out_of_bounds_cutouts_are_safe() {
    let icons = [(-300, 40), (1880, 2600), (5000, 6000), (-900, -800)];
    let (bounds, cutouts) = bar(0, 1920, 48, &icons);
    let spans = layout::free_spans(&cutouts, bounds, 1920, 4, 8);
    assert_no_overlap(&spans, bounds, &cutouts, 4);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0], (44, 1876));
}

#[test]
fn icons_covering_the_whole_bar_leave_no_span() {
    let (bounds, cutouts) = bar(0, 1920, 48, &[(-10, 2000)]);
    assert!(layout::free_spans(&cutouts, bounds, 1920, 4, 8).is_empty());
}

#[test]
fn secondary_monitor_offsets_are_relative_to_bar() {
    let (bounds, cutouts) = bar(1920, 1920, 48, &[(100, 300)]);
    assert_eq!(layout::free_spans(&cutouts, bounds, 1920, 0, 8), vec![(0, 100), (300, 1920)]);
}

#[test]
fn dpi_scaled_layouts_keep_icons_clear() {
    for scale in [1.0_f64, 1.25, 1.5, 2.0] {
        let s = |v: f64| csharp_round(v * scale);
        let w = s(1920.0);
        let h = s(48.0);
        let icons = [(s(8.0), s(198.0)), (s(516.0), s(1403.0)), (s(1653.0), w)];
        let (bounds, cutouts) = bar(0, w, h, &icons);
        let guard = s(28.0) + s(10.0);
        let spans = layout::free_spans(&cutouts, bounds, w, guard, 6);
        assert_no_overlap(&spans, bounds, &cutouts, guard);

        let pad = s(28.0);
        let feather = s(10.0);
        let vis = layout::column_visibility(&cutouts, bounds, w, pad, feather);
        assert_eq!(vis.len(), w as usize);
        for c in &cutouts {
            let from = (c.x - pad).max(0);
            let to = (c.right() + pad).min(w);
            for x in from..to {
                assert_eq!(vis[x as usize], 0.0, "scale {scale} x {x}");
            }
        }
        assert!(vis.iter().all(|v| (0.0..=1.0).contains(v)));
        let mid = (s(198.0) + s(516.0)) / 2;
        assert_eq!(vis[mid as usize], 1.0, "scale {scale}");

        for right in [false, true] {
            let badge = layout::place_badge(&spans, s(110.0) as f32, s(30.0) as f32, 4.0, h, right);
            let badge = badge.expect("badge fits");
            assert!(badge.1 >= 0.0 && badge.1 + badge.3 <= h as f32);
            for c in &cutouts {
                let icon = ((c.x - bounds.x) as f32, 0.0, c.w as f32, h as f32);
                assert!(!intersects(badge, icon), "HUD {badge:?} covers icon {icon:?} at {scale}");
            }
        }
    }
}

#[test]
fn hud_is_hidden_when_it_cannot_fit() {
    let spans = [(0, 50), (100, 160)];
    assert!(layout::place_badge(&spans, 120.0, 30.0, 4.0, 48, false).is_none());
    assert!(layout::place_badge(&[], 10.0, 10.0, 4.0, 48, true).is_none());
    assert!(layout::place_badge(&spans, 0.0, 30.0, 4.0, 48, true).is_none());
    assert!(layout::place_badge(&spans, -5.0, 30.0, 4.0, 48, true).is_none());
}

#[test]
fn hud_left_and_right_choose_outer_spans() {
    let spans = [(0, 200), (500, 700), (1500, 1900)];
    let left = layout::place_badge(&spans, 100.0, 30.0, 4.0, 48, false).unwrap();
    let right = layout::place_badge(&spans, 100.0, 30.0, 4.0, 48, true).unwrap();
    assert_eq!(left.0, 4.0);
    assert_eq!(right.0, 1900.0 - 4.0 - 100.0);
    assert_eq!(left.1, 9.0);
}

#[test]
fn column_visibility_with_zero_or_negative_width() {
    for width in [0, -10] {
        let vis = layout::column_visibility(&[Rect::new(0, 0, 50, 48)], Rect::new(0, 0, 0, 48), width, 10, 5);
        assert!(vis.is_empty(), "width {width}");
    }
}

#[test]
fn column_visibility_with_offscreen_cutouts() {
    let cutouts = [Rect::new(-500, 0, 100, 48), Rect::new(9000, 0, 100, 48)];
    let vis = layout::column_visibility(&cutouts, Rect::new(0, 0, 1920, 48), 1920, 10, 5);
    assert!(vis.iter().all(|v| *v == 1.0));
}

#[test]
fn column_visibility_feather_is_monotonic() {
    let vis = layout::column_visibility(&[Rect::new(1000, 0, 100, 48)], Rect::new(0, 0, 1920, 48), 1920, 10, 20);
    for x in 1110..1140 {
        assert!(vis[x + 1] >= vis[x], "right feather at {x}");
    }
    for x in 960..990 {
        assert!(vis[x + 1] <= vis[x], "left feather at {x}");
    }
}

// --- SecondaryStartLayoutTests (10) ---

fn primary_bar() -> TaskbarInfo {
    TaskbarInfo { hwnd: PRIMARY, bounds: PRIMARY_BOUNDS, is_primary: true }
}

fn secondary_bar() -> TaskbarInfo {
    TaskbarInfo { hwnd: SECONDARY, bounds: SECONDARY_BOUNDS, is_primary: false }
}

fn try_read_known(h: i64) -> Option<TaskbarInfo> {
    if h == SECONDARY {
        Some(secondary_bar())
    } else if h == OTHER_SECONDARY {
        Some(TaskbarInfo { hwnd: OTHER_SECONDARY, bounds: Rect::new(1920, 1032, 1920, 48), is_primary: false })
    } else {
        None
    }
}

#[test]
fn secondary_start_recovers_bar_missed_by_enum_windows() {
    let merged = layout::merge_secondary_taskbars(&[primary_bar()], &[SECONDARY], PRIMARY, try_read_known);
    assert_eq!(merged.len(), 2);
    assert!(merged.iter().any(|b| b.is_primary && b.hwnd == PRIMARY && b.bounds == PRIMARY_BOUNDS));
    assert!(merged.iter().any(|b| !b.is_primary && b.hwnd == SECONDARY && b.bounds == SECONDARY_BOUNDS));
}

#[test]
fn primary_start_keeps_both_bars_when_both_are_enumerated() {
    let merged = layout::merge_secondary_taskbars(&[primary_bar(), secondary_bar()], &[SECONDARY], PRIMARY, try_read_known);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged.iter().filter(|b| b.hwnd == SECONDARY).count(), 1);
    assert_eq!(merged.iter().filter(|b| b.hwnd == PRIMARY).count(), 1);
}

#[test]
fn start_close_keeps_the_same_secondary_hwnd() {
    let while_open = layout::merge_secondary_taskbars(&[primary_bar()], &[SECONDARY], PRIMARY, try_read_known);
    let after_close = layout::merge_secondary_taskbars(&[primary_bar(), secondary_bar()], &[SECONDARY], PRIMARY, try_read_known);
    let open_sec = while_open.iter().filter(|b| !b.is_primary).collect::<Vec<_>>();
    let close_sec = after_close.iter().filter(|b| !b.is_primary).collect::<Vec<_>>();
    assert_eq!(open_sec.len(), 1);
    assert_eq!(close_sec.len(), 1);
    assert_eq!(open_sec[0].hwnd, SECONDARY);
    assert_eq!(close_sec[0].hwnd, SECONDARY);
    assert_eq!(after_close.len(), 2);
}

#[test]
fn merge_does_not_duplicate_an_already_enumerated_secondary() {
    let merged = layout::merge_secondary_taskbars(&[primary_bar(), secondary_bar()], &[SECONDARY, SECONDARY], PRIMARY, try_read_known);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged.iter().filter(|b| b.hwnd == SECONDARY).count(), 1);
}

#[test]
fn merge_drops_a_dead_or_unusable_cached_secondary() {
    let merged = layout::merge_secondary_taskbars(&[primary_bar()], &[SECONDARY], PRIMARY, |_| None);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].hwnd, PRIMARY);
    assert!(merged[0].is_primary);
}

#[test]
fn merge_does_not_readd_the_primary_hwnd_as_a_secondary() {
    let merged = layout::merge_secondary_taskbars(&[primary_bar()], &[PRIMARY], PRIMARY, |h| {
        Some(TaskbarInfo { hwnd: h, bounds: PRIMARY_BOUNDS, is_primary: false })
    });
    assert_eq!(merged.len(), 1);
    assert!(merged[0].is_primary);
    assert_eq!(merged[0].hwnd, PRIMARY);
}

#[test]
fn merge_recovers_two_secondaries_when_one_is_missed() {
    let merged = layout::merge_secondary_taskbars(
        &[primary_bar(), secondary_bar()],
        &[SECONDARY, OTHER_SECONDARY],
        PRIMARY,
        try_read_known,
    );
    assert_eq!(merged.len(), 3);
    assert!(merged.iter().any(|b| b.hwnd == OTHER_SECONDARY));
}

#[test]
fn overlay_is_parked_not_disposed_when_secondary_is_transiently_missing() {
    assert_eq!(layout::decide_overlay_retention(true, true), OverlayRetention::Keep);
    assert_eq!(layout::decide_overlay_retention(true, false), OverlayRetention::Keep);
    assert_eq!(layout::decide_overlay_retention(false, true), OverlayRetention::Park);
    assert_eq!(layout::decide_overlay_retention(false, false), OverlayRetention::Dispose);
}

#[test]
fn secondary_fallback_is_held_even_when_that_bar_has_no_tray_cluster() {
    let secondary_good = snap(
        SECONDARY_BOUNDS,
        "uia(12)+legacy(1)",
        12,
        Rect::empty(),
        Rect::new(-1468, 1032, 1017, 48),
        vec![Rect::new(-1920, 1032, 48, 48), Rect::new(-1468, 1032, 1017, 48)],
    );
    let secondary_fallback = snap(
        SECONDARY_BOUNDS,
        "fallback-conservative(legacy=1)",
        0,
        Rect::empty(),
        Rect::new(-1423, 1032, 532, 48),
        vec![Rect::new(-1920, 1032, 48, 48)],
    );
    assert!(layout::should_retain(Some(&secondary_good), Some(&secondary_fallback)));

    let primary_good = snap(
        PRIMARY_BOUNDS,
        "uia(27)+legacy(2)",
        27,
        Rect::new(1706, 1032, 214, 48),
        Rect::new(452, 1032, 1017, 48),
        vec![],
    );
    assert!(!layout::should_retain(Some(&primary_good), Some(&primary_good)));
    assert!(layout::should_retain(Some(&secondary_good), Some(&secondary_fallback)));
    assert!(!layout::should_retain(Some(&primary_good), Some(&secondary_fallback)));
}

#[test]
fn regions_hold_is_independent_on_primary_and_secondary_bars() {
    let hold = |bounds: Rect, source: &str| RegionsHold { bounds, layout_source: source.into(), auto_hidden: false };
    let primary_good = hold(PRIMARY_BOUNDS, "uia(28)+legacy(2)");
    let primary_fallback = hold(PRIMARY_BOUNDS, "fallback-conservative(legacy=1)");
    let secondary_good = hold(SECONDARY_BOUNDS, "uia(12)+legacy(1)");
    let secondary_fallback = hold(SECONDARY_BOUNDS, "fallback-conservative(legacy=1)");
    assert!(layout::should_retain_regions(Some(&primary_good), Some(&primary_fallback)));
    assert!(layout::should_retain_regions(Some(&secondary_good), Some(&secondary_fallback)));
    assert!(!layout::should_retain_regions(Some(&primary_good), Some(&secondary_fallback)));
    assert!(!layout::should_retain_regions(Some(&secondary_good), Some(&primary_fallback)));
    assert!(layout::should_keep_existing_overlay_layout(&secondary_fallback.layout_source, true));
    assert!(layout::should_keep_existing_overlay_layout(&primary_fallback.layout_source, true));
    assert!(!layout::should_keep_existing_overlay_layout("uia(12)+legacy(1)", true));
}

// --- TaskbarRestoreTests ---

struct FakeTap {
    calls: Mutex<Vec<String>>,
    alive: AtomicBool,
    ack: AtomicBool,
    restore_delay_ms: AtomicU64,
    inside: AtomicI32,
    max_concurrent: AtomicI32,
    restore_entered: Mutex<bool>,
    restore_cv: Condvar,
}

impl FakeTap {
    fn new() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            alive: AtomicBool::new(true),
            ack: AtomicBool::new(true),
            restore_delay_ms: AtomicU64::new(0),
            inside: AtomicI32::new(0),
            max_concurrent: AtomicI32::new(0),
            restore_entered: Mutex::new(false),
            restore_cv: Condvar::new(),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn enter(&self) {
        let n = self.inside.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_concurrent.fetch_max(n, Ordering::SeqCst);
    }

    fn leave(&self) {
        self.inside.fetch_sub(1, Ordering::SeqCst);
    }

    fn wait_restore_entered(&self) -> bool {
        let mut guard = self.restore_entered.lock().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !*guard {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (g, timeout) = self.restore_cv.wait_timeout(guard, deadline - now).unwrap();
            guard = g;
            if timeout.timed_out() && !*guard {
                return false;
            }
        }
        true
    }
}

impl TapChannel for FakeTap {
    fn service_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    fn signal_restore(&self) -> bool {
        self.enter();
        {
            let mut entered = self.restore_entered.lock().unwrap();
            *entered = true;
            self.restore_cv.notify_all();
        }
        let delay = self.restore_delay_ms.load(Ordering::SeqCst);
        if delay > 0 {
            std::thread::sleep(Duration::from_millis(delay));
        }
        self.calls.lock().unwrap().push("restore".into());
        let ack = self.ack.load(Ordering::SeqCst);
        self.leave();
        ack
    }

    fn signal_apply(&self) {
        self.enter();
        self.calls.lock().unwrap().push("apply".into());
        self.leave();
    }
}

fn gate_and_tap() -> (Arc<TapRestoreGate>, Arc<FakeTap>) {
    (Arc::new(TapRestoreGate::new()), Arc::new(FakeTap::new()))
}

fn host(ch: &Arc<FakeTap>, gate: &Arc<TapRestoreGate>) -> TaskbarTapHost {
    TaskbarTapHost::new(ch.clone(), gate.clone())
}

#[test]
fn nothing_applied_means_nothing_is_sent_to_explorer() {
    let (gate, ch) = gate_and_tap();
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::NotNeeded);
    assert!(ch.calls().is_empty());
}

#[test]
fn restore_after_apply_reaches_the_tap_once_and_repeating_it_is_a_no_op() {
    let (gate, ch) = gate_and_tap();
    gate.apply(ch.as_ref());
    assert!(gate.may_be_patched());
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::Restored);
    assert!(!gate.may_be_patched());
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::NotNeeded);
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::NotNeeded);
    assert_eq!(ch.calls(), ["apply", "restore"]);
}

#[test]
fn an_unacknowledged_restore_is_retried_by_the_next_path() {
    let (gate, ch) = gate_and_tap();
    ch.ack.store(false, Ordering::SeqCst);
    gate.note_apply_requested();
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::NoAck);
    assert!(gate.may_be_patched());
    ch.ack.store(true, Ordering::SeqCst);
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::Restored);
    assert_eq!(ch.calls(), ["restore", "restore"]);
}

#[test]
fn without_a_tap_in_explorer_nothing_is_signalled_but_the_debt_is_kept() {
    let (gate, ch) = gate_and_tap();
    ch.alive.store(false, Ordering::SeqCst);
    gate.note_apply_requested();
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::NoService);
    assert!(ch.calls().is_empty());
    assert!(gate.may_be_patched());
    ch.alive.store(true, Ordering::SeqCst);
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::Restored);
}

#[test]
fn a_patch_left_by_an_earlier_crashed_run_is_cleared_at_startup() {
    let (gate, ch) = gate_and_tap();
    assert!(safety::restore_at_startup(true));
    gate.note_unknown_state();
    assert_eq!(gate.restore(ch.as_ref()), TapRestoreOutcome::Restored);
    assert_eq!(ch.calls(), ["restore"]);
    assert!(!safety::restore_at_startup(false));
}

#[test]
fn apply_and_restore_never_overlap_so_a_quick_off_on_keeps_its_order() {
    let (gate, ch) = gate_and_tap();
    ch.restore_delay_ms.store(150, Ordering::SeqCst);
    gate.apply(ch.as_ref());
    let gate_r = Arc::clone(&gate);
    let ch_r = Arc::clone(&ch);
    let off = std::thread::spawn(move || gate_r.restore(ch_r.as_ref()));
    assert!(ch.wait_restore_entered());
    let gate_a = Arc::clone(&gate);
    let ch_a = Arc::clone(&ch);
    let on = std::thread::spawn(move || gate_a.apply(ch_a.as_ref()));
    assert_eq!(off.join().unwrap(), TapRestoreOutcome::Restored);
    on.join().unwrap();
    assert_eq!(ch.max_concurrent.load(Ordering::SeqCst), 1);
    assert_eq!(ch.calls(), ["apply", "restore", "apply"]);
    assert!(gate.may_be_patched());
}

#[test]
fn host_restore_reaches_the_tap_even_without_handles_from_an_attach() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    gate.note_apply_requested();
    assert!(!host.is_attached());
    assert_eq!(host.request_restore(&mut Vec::new()), TapRestoreOutcome::Restored);
    assert_eq!(ch.calls(), ["restore"]);
}

#[test]
fn host_shutdown_restores_after_effect_on_and_is_idempotent() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    let mut log = Vec::new();
    host.request_apply(&mut log);
    assert!(host.may_be_patched());
    assert_eq!(host.shutdown(&mut log), TapRestoreOutcome::Restored);
    assert_eq!(host.shutdown(&mut log), TapRestoreOutcome::NotNeeded);
    assert_eq!(ch.calls(), ["apply", "restore"]);
    assert!(log.iter().any(|l| l.contains("restored")));
}

#[test]
fn host_shutdown_with_nothing_applied_leaves_explorer_alone() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    assert_eq!(host.shutdown(&mut Vec::new()), TapRestoreOutcome::NotNeeded);
    assert!(ch.calls().is_empty());
}

#[test]
fn effect_off_restores_whenever_a_patch_may_be_on_the_bar() {
    let rows = [
        (false, false, false, false),
        (true, false, false, true),
        (false, true, false, true),
        (false, false, true, true),
        (true, true, true, true),
    ];
    for (attached, fused, patched, expected) in rows {
        assert_eq!(safety::restore_on_effect_off(attached, fused, patched), expected);
    }
}

#[test]
fn a_background_attach_never_leaves_the_bar_patched_behind_a_hidden_visualizer() {
    let rows = [
        (true, false, true, false),
        (true, true, true, true),
        (false, false, true, true),
        (false, false, false, false),
        (false, true, false, false),
    ];
    for (ok, paused, patched, expected) in rows {
        assert_eq!(safety::restore_after_attach(ok, paused, patched), expected);
    }
}

#[test]
fn only_a_real_end_session_triggers_the_session_restore() {
    assert!(safety::is_session_ending(safety::WM_ENDSESSION, 1));
    assert!(!safety::is_session_ending(safety::WM_ENDSESSION, 0));
    assert!(!safety::is_session_ending(safety::WM_QUERYENDSESSION, 1));
}

#[test]
fn shell_window_restores_on_logoff_and_never_blocks_it() {
    let mut ending = 0;
    let query = lifecycle::shell_notify_wnd_proc(safety::WM_QUERYENDSESSION, 0);
    assert_eq!(query, ShellNotifyEffect { result: Some(1), session_ending: false });
    assert_eq!(ending, 0);
    let cancelled = lifecycle::shell_notify_wnd_proc(safety::WM_ENDSESSION, 0);
    assert!(!cancelled.session_ending);
    assert_eq!(ending, 0);
    let ending_msg = lifecycle::shell_notify_wnd_proc(safety::WM_ENDSESSION, 1);
    if ending_msg.session_ending {
        ending += 1;
    }
    assert_eq!(ending_msg.result, Some(0));
    assert_eq!(ending, 1);
}

#[test]
fn toggling_the_effect_many_times_always_ends_with_the_stock_bar_and_strict_alternation() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    for _ in 0..25 {
        host.request_apply(&mut Vec::new());
        assert!(safety::restore_on_effect_off(false, false, host.may_be_patched()));
        assert_eq!(host.request_restore(&mut Vec::new()), TapRestoreOutcome::Restored);
        assert!(!host.may_be_patched());
        assert_eq!(host.request_restore(&mut Vec::new()), TapRestoreOutcome::NotNeeded);
    }
    let calls = ch.calls();
    assert_eq!(calls.len(), 50);
    for (i, call) in calls.iter().enumerate() {
        assert_eq!(call, if i % 2 == 0 { "apply" } else { "restore" });
    }
    assert_eq!(host.shutdown(&mut Vec::new()), TapRestoreOutcome::NotNeeded);
}

#[test]
fn concurrent_toggles_from_tray_hotkey_and_panel_never_overlap() {
    let (gate, ch) = gate_and_tap();
    ch.restore_delay_ms.store(5, Ordering::SeqCst);
    std::thread::scope(|scope| {
        for i in 0..40 {
            let gate = Arc::clone(&gate);
            let ch = Arc::clone(&ch);
            scope.spawn(move || {
                if i % 2 == 0 {
                    gate.apply(ch.as_ref());
                } else {
                    let _ = gate.restore(ch.as_ref());
                }
            });
        }
    });
    assert_eq!(ch.max_concurrent.load(Ordering::SeqCst), 1);
    let _ = gate.restore(ch.as_ref());
    assert!(!gate.may_be_patched());
    assert_eq!(ch.calls().last().map(String::as_str), Some("restore"));
}

#[test]
fn quit_while_the_effect_is_on_restores_once() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    host.request_apply(&mut Vec::new());
    assert_eq!(host.shutdown(&mut Vec::new()), TapRestoreOutcome::Restored);
    assert_eq!(ch.calls(), ["apply", "restore"]);
}

#[test]
fn update_restart_hands_back_before_the_installer_and_exit_then_has_nothing_left() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    let steps = std::cell::RefCell::new(Vec::new());
    host.request_apply(&mut Vec::new());
    let outcome = lifecycle::taskbar_handback(
        || {
            steps.borrow_mut().push("hide");
            Ok(())
        },
        || {
            steps.borrow_mut().push("tap");
            Ok(host.request_restore(&mut Vec::new()))
        },
        || {
            steps.borrow_mut().push("composition");
            Ok(())
        },
        &mut Vec::new(),
    );
    assert_eq!(outcome, TapRestoreOutcome::Restored);
    assert_eq!(steps.into_inner(), ["hide", "tap", "composition"]);
    assert_eq!(host.shutdown(&mut Vec::new()), TapRestoreOutcome::NotNeeded);
    assert_eq!(ch.calls(), ["apply", "restore"]);
}

#[test]
fn handback_keeps_going_when_a_step_throws() {
    let mut steps = Vec::new();
    let mut log = Vec::new();
    let outcome = lifecycle::taskbar_handback(
        || Err("Cannot access a disposed object. Object name: 'overlay'.".into()),
        || Err("tap".into()),
        || {
            steps.push("composition");
            Ok(())
        },
        &mut log,
    );
    assert_eq!(outcome, TapRestoreOutcome::NoAck);
    assert_eq!(steps, ["composition"]);
    assert_eq!(log.len(), 2);
}

#[test]
fn session_end_restores_through_the_shell_window_and_the_following_exit_is_a_no_op() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    host.request_apply(&mut Vec::new());
    let query = lifecycle::shell_notify_wnd_proc(safety::WM_QUERYENDSESSION, 0);
    assert!(!query.session_ending);
    assert_eq!(ch.calls(), ["apply"]);
    let end = lifecycle::shell_notify_wnd_proc(safety::WM_ENDSESSION, 1);
    assert!(end.session_ending);
    let outcome = lifecycle::taskbar_handback(
        || Ok(()),
        || Ok(host.request_restore(&mut Vec::new())),
        || Ok(()),
        &mut Vec::new(),
    );
    assert_eq!(outcome, TapRestoreOutcome::Restored);
    assert!(!gate.may_be_patched());
    assert_eq!(host.shutdown(&mut Vec::new()), TapRestoreOutcome::NotNeeded);
    assert_eq!(ch.calls(), ["apply", "restore"]);
}

#[test]
fn crash_handler_restores_a_patched_bar() {
    let (gate, ch) = gate_and_tap();
    host(&ch, &gate).request_apply(&mut Vec::new());
    assert_eq!(TaskbarTapHost::emergency_restore(ch.as_ref(), &gate, &mut Vec::new()), TapRestoreOutcome::Restored);
    assert_eq!(ch.calls(), ["apply", "restore"]);
}

#[test]
fn crash_or_process_exit_after_a_clean_quit_sends_nothing() {
    let (gate, ch) = gate_and_tap();
    let host = host(&ch, &gate);
    host.request_apply(&mut Vec::new());
    host.shutdown(&mut Vec::new());
    assert_eq!(TaskbarTapHost::emergency_restore(ch.as_ref(), &gate, &mut Vec::new()), TapRestoreOutcome::NotNeeded);
    assert_eq!(TaskbarTapHost::emergency_restore(ch.as_ref(), &gate, &mut Vec::new()), TapRestoreOutcome::NotNeeded);
    assert_eq!(ch.calls(), ["apply", "restore"]);
}

#[test]
fn crash_handler_never_throws_and_never_signals_without_a_tap() {
    let (gate, ch) = gate_and_tap();
    ch.alive.store(false, Ordering::SeqCst);
    gate.note_apply_requested();
    assert_eq!(TaskbarTapHost::emergency_restore(ch.as_ref(), &gate, &mut Vec::new()), TapRestoreOutcome::NoService);
    assert!(ch.calls().is_empty());
}

#[test]
fn startup_baseline_reaches_a_tap_this_process_never_touched() {
    let (gate, ch) = gate_and_tap();
    assert_eq!(
        TaskbarTapHost::restore_live_tap(ch.as_ref(), &gate, &mut Vec::new(), true),
        TapRestoreOutcome::Restored
    );
    assert_eq!(
        TaskbarTapHost::restore_live_tap(ch.as_ref(), &gate, &mut Vec::new(), false),
        TapRestoreOutcome::NotNeeded
    );
    assert_eq!(ch.calls(), ["restore"]);
}

struct FakeComposition {
    calls: Vec<String>,
    accent: std::collections::HashMap<i64, AccentPolicy>,
    backdrop: std::collections::HashMap<i64, i32>,
    can_read: bool,
    accent_write_ok: bool,
    fail_read: Option<i64>,
    throw_for: Option<i64>,
    armed: bool,
}

impl FakeComposition {
    fn new() -> Self {
        Self {
            calls: Vec::new(),
            accent: std::collections::HashMap::new(),
            backdrop: std::collections::HashMap::new(),
            can_read: true,
            accent_write_ok: true,
            fail_read: None,
            throw_for: None,
            armed: false,
        }
    }

    fn check(&self, hwnd: i64) -> Result<(), lifecycle::CompError> {
        if self.armed && self.throw_for == Some(hwnd) {
            Err(lifecycle::CompError)
        } else {
            Ok(())
        }
    }
}

impl CompositionApi for FakeComposition {
    fn try_read_accent(&mut self, hwnd: i64) -> Result<Option<AccentPolicy>, lifecycle::CompError> {
        self.calls.push("readAccent".into());
        if self.fail_read == Some(hwnd) || !self.can_read {
            return Ok(None);
        }
        Ok(Some(self.accent.get(&hwnd).copied().unwrap_or_default()))
    }

    fn write_accent(&mut self, hwnd: i64, accent: &AccentPolicy) -> Result<bool, lifecycle::CompError> {
        self.calls.push(format!("writeAccent:{}", accent.accent_state));
        self.check(hwnd)?;
        if self.accent_write_ok {
            self.accent.insert(hwnd, *accent);
        }
        Ok(self.accent_write_ok)
    }

    fn try_read_backdrop(&mut self, hwnd: i64) -> Result<Option<i32>, lifecycle::CompError> {
        self.calls.push("readBackdrop".into());
        if self.fail_read == Some(hwnd) || !self.can_read {
            return Ok(None);
        }
        Ok(Some(self.backdrop.get(&hwnd).copied().unwrap_or(0)))
    }

    fn write_backdrop(&mut self, hwnd: i64, backdrop: i32) -> Result<(), lifecycle::CompError> {
        self.calls.push(format!("writeBackdrop:{backdrop}"));
        self.check(hwnd)?;
        self.backdrop.insert(hwnd, backdrop);
        Ok(())
    }

    fn notify_composition_changed(&mut self, hwnd: i64) -> Result<(), lifecycle::CompError> {
        self.calls.push("notify".into());
        self.check(hwnd)?;
        Ok(())
    }
}

#[test]
fn composition_is_captured_before_the_first_change_and_put_back_exactly() {
    let mut api = FakeComposition::new();
    let original = AccentPolicy { accent_state: 3, accent_flags: 0x20, gradient_color: 0x9911_2233, animation_id: 7 };
    api.accent.insert(BAR, original);
    api.backdrop.insert(BAR, 3);
    let mut t = TaskbarTransparency::new(api);
    t.apply(&[BAR], true);
    assert_eq!(t.api.calls, ["readAccent", "readBackdrop", "writeAccent:2", "writeBackdrop:1"]);
    t.reapply(&[BAR]);
    assert_eq!(t.api.calls.iter().filter(|c| c.as_str() == "readAccent").count(), 1);
    t.api.calls.clear();
    t.restore();
    assert_eq!(t.api.calls, ["writeAccent:3", "notify", "writeBackdrop:3"]);
    assert_eq!(t.api.accent[&BAR], original);
    assert_eq!(t.api.backdrop[&BAR], 3);
    assert_eq!(t.modified_len(), 0);
    t.api.calls.clear();
    t.restore();
    t.dispose();
    assert!(t.api.calls.is_empty());
}

#[test]
fn a_bar_whose_accent_write_failed_still_gets_its_backdrop_back() {
    let mut api = FakeComposition::new();
    api.accent_write_ok = false;
    api.backdrop.insert(BAR, 2);
    let mut t = TaskbarTransparency::new(api);
    t.apply(&[BAR], true);
    assert_eq!(t.api.backdrop[&BAR], 1);
    t.apply(&[BAR], false);
    assert_eq!(t.api.backdrop[&BAR], 2);
}

#[test]
fn unreadable_originals_fall_back_to_windows_defaults() {
    let mut api = FakeComposition::new();
    api.can_read = false;
    let mut t = TaskbarTransparency::new(api);
    t.apply(&[BAR], true);
    t.api.calls.clear();
    t.restore();
    assert_eq!(t.api.calls, ["writeAccent:0", "notify", "writeBackdrop:0"]);
    assert_eq!(t.api.accent[&BAR].accent_state, ACCENT_DISABLED);
}

#[test]
fn every_monitor_bar_gets_its_own_original_back() {
    let mut api = FakeComposition::new();
    api.accent.insert(BAR, AccentPolicy { accent_state: 0, ..AccentPolicy::default() });
    api.accent.insert(SECOND, AccentPolicy { accent_state: 3, gradient_color: 0x40FF_FFFF, ..AccentPolicy::default() });
    api.backdrop.insert(BAR, 0);
    api.backdrop.insert(SECOND, 2);
    let mut t = TaskbarTransparency::new(api);
    t.apply(&[BAR, SECOND], true);
    t.api.accent.insert(THIRD, AccentPolicy { accent_state: 4, animation_id: 9, ..AccentPolicy::default() });
    t.api.backdrop.insert(THIRD, 4);
    t.reapply(&[BAR, SECOND, THIRD]);
    assert_eq!(t.modified_len(), 3);
    for hwnd in [BAR, SECOND, THIRD] {
        assert_eq!(t.api.accent[&hwnd].accent_state, ACCENT_ENABLE_TRANSPARENTGRADIENT);
    }
    t.apply(&[], false);
    assert_eq!(t.api.accent[&BAR].accent_state, 0);
    assert_eq!(t.api.accent[&SECOND], AccentPolicy { accent_state: 3, gradient_color: 0x40FF_FFFF, ..AccentPolicy::default() });
    assert_eq!(t.api.accent[&THIRD], AccentPolicy { accent_state: 4, animation_id: 9, ..AccentPolicy::default() });
    assert_eq!(t.api.backdrop[&BAR], 0);
    assert_eq!(t.api.backdrop[&SECOND], 2);
    assert_eq!(t.api.backdrop[&THIRD], 4);
    assert_eq!(t.modified_len(), 0);
}

#[test]
fn a_bar_that_vanished_from_the_list_is_still_restored() {
    let mut api = FakeComposition::new();
    api.backdrop.insert(SECOND, 2);
    let mut t = TaskbarTransparency::new(api);
    t.apply(&[BAR, SECOND], true);
    t.reapply(&[BAR]);
    t.restore();
    assert_eq!(t.api.backdrop[&SECOND], 2);
}

#[test]
fn repeated_on_off_cycles_always_restore_the_first_captured_look() {
    let mut api = FakeComposition::new();
    let original = AccentPolicy { accent_state: 3, accent_flags: 2, gradient_color: 0x1122_3344, animation_id: 0 };
    api.accent.insert(BAR, original);
    api.accent.insert(SECOND, original);
    api.backdrop.insert(BAR, 3);
    api.backdrop.insert(SECOND, 3);
    let mut t = TaskbarTransparency::new(api);
    for _ in 0..20 {
        t.apply(&[BAR, SECOND], true);
        t.reapply(&[BAR, SECOND]);
        t.apply(&[BAR, SECOND], false);
        assert_eq!(t.api.accent[&BAR], original);
        assert_eq!(t.api.accent[&SECOND], original);
        assert_eq!(t.api.backdrop[&BAR], 3);
        assert!(!t.effective);
    }
    assert_eq!(t.api.calls.iter().filter(|c| c.as_str() == "readAccent").count(), 40);
}

#[test]
fn capture_failing_on_one_bar_does_not_spoil_the_others() {
    let mut api = FakeComposition::new();
    api.fail_read = Some(SECOND);
    api.accent.insert(BAR, AccentPolicy { accent_state: 3, ..AccentPolicy::default() });
    api.backdrop.insert(BAR, 2);
    api.accent.insert(SECOND, AccentPolicy { accent_state: 3, ..AccentPolicy::default() });
    api.backdrop.insert(SECOND, 2);
    let mut t = TaskbarTransparency::new(api);
    t.apply(&[BAR, SECOND], true);
    t.restore();
    assert_eq!(t.api.accent[&BAR].accent_state, 3);
    assert_eq!(t.api.backdrop[&BAR], 2);
    assert_eq!(t.api.accent[&SECOND].accent_state, ACCENT_DISABLED);
    assert_eq!(t.api.backdrop[&SECOND], 0);
}

#[test]
fn restore_before_any_apply_touches_nothing() {
    let api = FakeComposition::new();
    let mut t = TaskbarTransparency::new(api);
    t.restore();
    t.apply(&[BAR], false);
    t.dispose();
    assert!(t.api.calls.is_empty());
}

#[test]
fn a_throwing_write_on_one_bar_still_restores_the_rest() {
    let mut api = FakeComposition::new();
    api.throw_for = Some(BAR);
    api.backdrop.insert(SECOND, 2);
    let mut t = TaskbarTransparency::new(api);
    t.apply(&[SECOND], true);
    t.api.armed = true;
    t.apply(&[BAR, SECOND], true);
    t.restore();
    assert_eq!(t.api.backdrop[&SECOND], 2);
    assert_eq!(t.modified_len(), 0);
}

// --- PortalLayoutTests (4) ---

fn footer_inner(cols: &[i32]) -> [i32; 3] {
    [cols[0] - 4, cols[1] - 8, cols[2] - 4]
}

#[test]
fn short_labels_get_three_equal_buttons_spanning_the_card_width() {
    let w = portal_view::footer_columns(440, 8, &[140, 110, 125]);
    assert_eq!(w.iter().sum::<i32>(), 440);
    let inner = footer_inner(&w);
    let spread = inner.iter().copied().max().unwrap() - inner.iter().copied().min().unwrap();
    assert!((0..=2).contains(&spread), "spread {spread} inner {inner:?}");
}

#[test]
fn every_button_gets_at_least_its_text_width_when_possible() {
    for need in [[150, 110, 200], [160, 120, 140], [200, 200, 200]] {
        let w = portal_view::footer_columns(440, 8, &need);
        assert_eq!(w.iter().sum::<i32>(), 440);
        let inner = footer_inner(&w);
        if need.iter().sum::<i32>() <= 440 - 16 {
            for i in 0..3 {
                assert!(inner[i] >= need[i], "col {i}: {} < {}", inner[i], need[i]);
            }
        }
        assert!(inner.iter().all(|x| *x > 0));
    }
}

// --- PortalScrollBarTests / PortalFormV54Tests ---

fn assert_scrollbar_palette(panel: PanelPalette) {
    let ScrollPalette { track, idle, hover, drag } = portal_view::scrollbar_colors(panel);
    assert!(near(track, panel.back, 3), "track {track:?} panel {:?}", panel.back);
    if panel.dark {
        assert!(!portal_view::is_system_light(track));
    }
    for (name, c) in [("idle", idle), ("hover", hover), ("drag", drag)] {
        if panel.dark {
            assert!(!portal_view::is_system_light(c), "{name} {c:?}");
            assert!(c.r < 200 && c.g < 200 && c.b < 200, "{name} {c:?}");
        } else {
            assert!(!(portal_view::is_system_light(c) && !near(c, track, 12)), "{name} {c:?}");
        }
        let contrast = Rgba::contrast_ratio(c, track);
        assert!((1.35..=8.0).contains(&contrast), "{name} contrast {contrast} on {track:?}");
    }
    let idle_c = Rgba::contrast_ratio(idle, track);
    let hover_c = Rgba::contrast_ratio(hover, track);
    let drag_c = Rgba::contrast_ratio(drag, track);
    assert!(hover_c > idle_c - 0.01);
    assert!(drag_c > hover_c - 0.01);
}

#[test]
fn a_short_screen_shows_the_custom_bar_and_a_tall_one_hides_it() {
    for scale in [1.0_f32, 1.25, 1.5, 1.75] {
        let mut view = view_at(scale, 160);
        assert!(view.scrolling());
        assert!(view.dark_scroll_bar_visible());
        assert!(!view.system_autoscroll());
        assert!(view.scroll_max() > 0);
        assert_eq!(view.scroll_y, 0);
        let min_w = ((12.0 * scale).round() as i32).max(8);
        assert!(view.scroll_bar_width() >= min_w);
        view.set_settings_expanded(false);
        view.set_sound_expanded(false);
        view.set_viewport(8000);
        assert!(!view.scrolling());
        assert!(!view.dark_scroll_bar_visible());
        assert_eq!(view.scroll_max(), 0);
        assert_eq!(view.scroll_y, 0);
    }
}

#[test]
fn track_and_thumb_stay_inside_the_panel_palette_in_every_state() {
    for _scale in [1.0_f32, 1.25, 1.5, 1.75] {
        assert_scrollbar_palette(portal_view::dark_panel());
        assert_scrollbar_palette(portal_view::light_panel());
    }
}

#[test]
fn a_forced_dark_panel_never_paints_a_light_system_bar() {
    for _scale in [1.0_f32, 1.25, 1.5, 1.75] {
        let panel = portal_view::dark_panel();
        assert!(panel.dark);
        let colors = portal_view::scrollbar_colors(panel);
        assert!(near(colors.track, panel.back, 0));
        assert!(!portal_view::is_system_light(colors.track));
        for c in [colors.idle, colors.hover, colors.drag] {
            assert!(!portal_view::is_system_light(c));
        }
    }
}

#[test]
fn scroll_range_follows_expand_and_collapse_and_scroll_content_to_moves_the_stack() {
    for scale in [1.0_f32, 1.25, 1.5, 1.75] {
        let mut view = view_at(scale, 160);
        let max_both = view.scroll_max();
        assert!(max_both > (50.0 * scale) as i32, "range {max_both} at {scale}");
        let mid = max_both / 2;
        view.scroll_content_to(mid);
        assert_eq!(view.scroll_y, mid);
        assert_eq!(view.content_y(), view.padding_top - mid);
        view.wheel(WheelTarget::Panel, 120);
        assert!(view.scroll_y < mid);
        view.wheel(WheelTarget::Panel, -120);
        assert!(view.scroll_y >= mid - 1);
        view.set_settings_expanded(false);
        assert!(view.dark_scroll_bar_visible());
        assert!(view.scroll_max() < max_both);
        assert!(view.scroll_y <= view.scroll_max());
        view.set_sound_expanded(false);
        if view.scrolling() {
            assert!(view.dark_scroll_bar_visible());
            assert!(view.scroll_max() < max_both);
        } else {
            assert!(!view.dark_scroll_bar_visible());
            assert_eq!(view.scroll_max(), 0);
        }
    }
}

#[test]
fn after_rescale_to_the_bar_is_still_present_and_the_range_stays_usable() {
    for (from_dpi, to_dpi) in [(96, 120), (120, 144), (144, 96), (120, 168)] {
        let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 180, from_dpi);
        view.set_settings_expanded(true);
        view.set_sound_expanded(true);
        assert!(view.dark_scroll_bar_visible());
        let w_from = view.scroll_bar_width();
        view.scroll_content_to((view.scroll_max() / 3).max(1));
        view.set_dpi(to_dpi);
        view.set_viewport(180);
        assert!(view.scrolling());
        assert!(view.dark_scroll_bar_visible());
        assert!(!view.system_autoscroll());
        if to_dpi > from_dpi {
            assert!(view.scroll_bar_width() >= w_from);
        }
        if to_dpi < from_dpi {
            assert!(view.scroll_bar_width() <= w_from);
        }
        assert!(view.scroll_max() > 0);
        assert!(view.scroll_y <= view.scroll_max());
        view.scroll_content_to(view.scroll_max());
        assert_eq!(view.scroll_y, view.scroll_max());
        assert_eq!(view.content_y(), view.padding_top - view.scroll_y);
        let panel = portal_view::dark_panel();
        let colors = portal_view::scrollbar_colors(panel);
        assert!(near(colors.track, panel.back, 3));
        assert!(!portal_view::is_system_light(colors.idle));
    }
}

#[test]
fn clicking_the_track_pages_and_the_thumb_stays_inside_the_bar() {
    let mut view = view_at(1.25, 200);
    let before = view.scroll_y;
    let thumb = view.thumb_rect();
    assert!(thumb.bottom() < view.viewport_h - 8, "thumb {thumb:?}");
    view.page_towards(view.viewport_h - 2);
    assert!(view.scroll_y > before, "{} -> {}", before, view.scroll_y);
    let paged = view.scroll_y;
    view.page_towards(0);
    assert!(view.scroll_y < paged, "{paged} -> {}", view.scroll_y);
    let t = view.thumb_rect();
    assert!(t.y >= 0 && t.bottom() <= view.viewport_h);
    assert!(t.x >= 0 && t.right() <= view.scroll_bar_width());
}

#[test]
fn opening_a_combo_in_dark_mode_themes_the_drop_down_list_scrollbar() {
    assert_eq!(portal_view::combo_list_theme(true), Some("DarkMode_Explorer"));
    assert_eq!(portal_view::combo_list_theme(false), None);
}

#[test]
fn toggling_settings_keeps_the_scroll_offset_and_the_header_in_view() {
    let mut view = view_at(1.25, 160);
    view.set_settings_expanded(false);
    assert!(view.scrolling());
    let target = (view.scroll_max() / 2).max(1);
    view.scroll_content_to(target);
    assert!(view.scroll_y > 0);
    let before = view.scroll_y;
    view.set_settings_expanded(true);
    assert!(view.settings_expanded);
    assert!(view.scrolling());
    assert_eq!(view.scroll_y, before);
    view.set_settings_expanded(false);
    assert!(!view.settings_expanded);
    assert_eq!(view.scroll_y, before.min(view.scroll_max()));
    assert!(view.scroll_y > 0, "collapsing jumped to {}", view.scroll_y);
}

#[test]
fn wheel_over_a_closed_combo_scrolls_the_panel_and_keeps_the_selection() {
    for lang in i18n::IDS {
        let mut view = view_lang(lang, 220);
        assert_eq!(view.portal.draft.language, lang);
        assert_eq!(i18n::current(), lang);
        assert!(view.scrolling());
        view.scroll_content_to((view.scroll_max() / 2).max(1));
        let mid = view.scroll_y;
        assert!(mid > 0 && mid < view.scroll_max());
        for i in 0..view.combos.len() {
            assert!(view.combos[i].options.len() >= 2);
            assert!(!view.combos[i].open);
            let selected = view.combos[i].selected;
            view.scroll_content_to(mid);
            view.wheel(WheelTarget::Combo(i), -120);
            assert!(!view.combos[i].open);
            assert_eq!(view.combos[i].selected, selected);
            assert!(view.scroll_y > mid, "{lang} combo {i}: {} -> {}", mid, view.scroll_y);
            view.wheel(WheelTarget::Combo(i), 120);
            assert!(!view.combos[i].open);
            assert_eq!(view.combos[i].selected, selected);
            assert_eq!(view.scroll_y, mid);
        }
    }
}

#[test]
fn wheel_over_a_closed_combo_at_the_scroll_edges_keeps_the_selection() {
    let mut view = view_at(1.25, 220);
    assert!(view.scrolling() && view.scroll_max() > 0);
    for i in 0..view.combos.len() {
        let selected = view.combos[i].selected;
        view.scroll_content_to(0);
        view.wheel(WheelTarget::Combo(i), 120);
        assert_eq!(view.scroll_y, 0);
        assert_eq!(view.combos[i].selected, selected);
        assert!(!view.combos[i].open);
        view.scroll_content_to(view.scroll_max());
        view.wheel(WheelTarget::Combo(i), -120);
        assert_eq!(view.scroll_y, view.scroll_max());
        assert_eq!(view.combos[i].selected, selected);
        assert!(!view.combos[i].open);
    }
}

#[test]
fn wheel_over_an_open_combo_scrolls_the_list_and_not_the_panel() {
    let mut view = view_at(1.25, 220);
    view.scroll_content_to((view.scroll_max() / 2).max(1));
    let before = view.scroll_y;
    let index = combo_index(&view, "region");
    assert!(view.combos[index].options.len() >= 2);
    view.click_combo(index);
    assert!(view.combos[index].open);
    let top = view.combos[index].list_top;
    assert_eq!(view.wheel(WheelTarget::Combo(index), -120), portal_view::WheelResult::ListScrolled);
    assert!(view.combos[index].open);
    assert_eq!(view.scroll_y, before);
    assert!(view.combos[index].list_top > top);
    view.wheel(WheelTarget::Combo(index), -120);
    assert!(view.combos[index].open);
    assert_eq!(view.scroll_y, before);
}

#[test]
fn horizontal_wheel_over_a_closed_combo_does_nothing() {
    let mut view = view_at(1.25, 220);
    view.scroll_content_to((view.scroll_max() / 2).max(1));
    let mid = view.scroll_y;
    for i in 0..view.combos.len() {
        let selected = view.combos[i].selected;
        view.horizontal_wheel(WheelTarget::Combo(i), -120);
        view.horizontal_wheel(WheelTarget::Combo(i), 120);
        assert_eq!(view.combos[i].selected, selected);
        assert!(!view.combos[i].open);
        assert_eq!(view.scroll_y, mid);
    }
}

#[test]
fn arrow_keys_on_a_focused_combo_still_change_the_selection() {
    let mut view = view_at(1.25, 220);
    view.scroll_content_to((view.scroll_max() / 2).max(1));
    let mid = view.scroll_y;
    let index = combo_index(&view, "region");
    if view.combos[index].selected + 1 >= view.combos[index].options.len() {
        view.combos[index].selected = 0;
    }
    let selected = view.combos[index].selected;
    view.arrow_on_combo(index, ComboArrow::Down);
    assert_eq!(view.combos[index].selected, selected + 1);
    assert_eq!(view.scroll_y, mid);
    view.arrow_on_combo(index, ComboArrow::Up);
    assert_eq!(view.combos[index].selected, selected);
    assert_eq!(view.scroll_y, mid);
}

#[test]
fn wheel_over_a_number_box_still_changes_its_value() {
    let mut view = view_at(1.25, 220);
    view.scroll_content_to((view.scroll_max() / 2).max(1));
    let mid = view.scroll_y;
    let usable: Vec<usize> = view
        .numbers
        .iter()
        .enumerate()
        .filter(|(_, n)| n.enabled && n.visible && n.max - n.min >= n.increment * 2.0)
        .map(|(i, _)| i)
        .collect();
    assert!(usable.len() >= 2, "found {}", usable.len());
    for i in usable {
        let n = &view.numbers[i];
        let steps = ((n.max - n.min) / 2.0 / n.increment).ceil();
        let mut mid_val = n.min + steps * n.increment;
        mid_val = mid_val.clamp(n.min + n.increment, n.max - n.increment);
        view.numbers[i].value = mid_val;
        view.scroll_content_to(mid);
        assert!(view.wheel_number(i, 120));
        assert_ne!(view.numbers[i].value, mid_val);
        assert_eq!(view.scroll_y, mid);
        let after_up = view.numbers[i].value;
        assert!(view.wheel_number(i, -120));
        assert_ne!(view.numbers[i].value, after_up);
        assert_eq!(view.scroll_y, mid);
    }
}

#[test]
fn edits_apply_live_but_are_saved_only_by_the_save_button() {
    i18n::set("vi");
    let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 400, 96);
    assert!(!view.save_enabled());
    view.set_check("padding", false);
    assert!(!view.portal.draft.show_icon_padding);
    assert!(view.portal.dirty());
    assert_eq!(view.save_count, 0);
    assert!(view.save_enabled());
    view.save();
    assert_eq!(view.save_count, 1);
    assert!(!view.portal.dirty());
    assert!(!view.save_enabled());
    assert_eq!(i18n::text("ButtonSave"), "Lưu cấu hình");
}

#[test]
fn choosing_snow_in_the_panel_switches_to_winter_and_leaving_winter_clears_it() {
    let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 400, 96);
    let weather = combo_index(&view, "weather");
    let season = combo_index(&view, "season");
    let snow = ["live", "random", "sunny", "cloudy", "rain", "storm", "snow", "night"].iter().position(|id| *id == "snow").unwrap();
    assert_eq!(view.combos[weather].options.len(), 8);
    view.choose(weather, snow);
    assert_eq!(view.portal.draft.weather_preview, "snow");
    assert_eq!(view.portal.draft.season, "winter");
    assert_eq!(view.selection("season"), Some(["real", "cycle", "spring", "summer", "autumn", "winter"].iter().position(|id| *id == "winter").unwrap()));
    let summer = ["real", "cycle", "spring", "summer", "autumn", "winter"].iter().position(|id| *id == "summer").unwrap();
    view.choose(season, summer);
    assert_eq!(view.portal.draft.weather_preview, "live");
}

#[test]
fn season_and_weather_lists_carry_the_automatic_modes_and_show_their_interval_only_when_picked() {
    i18n::set("vi");
    let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 400, 96);
    let season = combo_index(&view, "season");
    let weather = combo_index(&view, "weather");
    assert!(view.combos[season].options.iter().any(|s| s == "Tự đổi mùa"));
    assert!(view.combos[season].options.iter().any(|s| s == "Thực tế"));
    assert!(view.combos[weather].options.iter().any(|s| s == "Ngẫu nhiên"));
    for gone in ["Tự đổi thời tiết", "Xuân → hè → thu → đông", "Chu kỳ đổi"] {
        assert!(view.combos.iter().all(|c| c.options.iter().all(|s| s != gone)));
    }
    assert!(!view.season_minutes_shown());
    assert!(!view.weather_interval_shown());
    view.choose(season, 1);
    assert_eq!(view.portal.draft.season, "cycle");
    assert!(view.season_minutes_shown());
    view.choose(season, 0);
    assert_eq!(view.portal.draft.season, "real");
    assert!(!view.season_minutes_shown());
    view.choose(weather, 1);
    assert_eq!(view.portal.draft.weather_preview, "random");
    assert!(view.weather_interval_shown());
    view.set_weather_cycle_minutes(7.0);
    assert_eq!(view.portal.draft.weather_cycle_random_minutes, 7.0);
    view.choose(weather, 2);
    assert!(!view.weather_interval_shown());
}

#[test]
fn language_applies_immediately() {
    for lang in i18n::IDS {
        let view = view_lang(lang, 400);
        assert_eq!(view.portal.draft.language, lang);
        assert_eq!(i18n::current(), lang);
        let weather = view.combos.iter().find(|c| c.id == "weather").unwrap();
        assert_eq!(weather.options[0], i18n::key_in(lang, "Weather.live"));
    }
    i18n::set("vi");
    let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 400, 96);
    let index = combo_index(&view, "language");
    view.choose(index, 1);
    assert_eq!(view.portal.draft.language, "en");
    assert_eq!(i18n::current(), "en");
    let weather = view.combos.iter().find(|c| c.id == "weather").unwrap();
    assert_eq!(weather.options[0], i18n::key_in("en", "Weather.live"));
    assert_eq!(view.selection("language"), Some(1));
}

#[test]
fn leaving_with_nothing_unsaved_never_asks() {
    let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 400, 96);
    let mut asked = 0;
    assert!(view.confirm_leave(&mut || {
        asked += 1;
        panic!("should not prompt");
    }));
    assert_eq!(asked, 0);
}

#[test]
fn leaving_with_unsaved_edits_follows_the_users_choice() {
    for (choice, leaves, saves, discards) in [
        (CloseChoice::Save, true, 1, 0),
        (CloseChoice::Discard, true, 0, 1),
        (CloseChoice::Cancel, false, 0, 0),
    ] {
        let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 400, 96);
        view.set_check("padding", false);
        let mut asked = 0;
        let left = view.confirm_leave(&mut || {
            asked += 1;
            choice
        });
        assert_eq!(left, leaves);
        assert_eq!(asked, 1);
        assert_eq!(view.save_count, saves);
        assert_eq!(view.discard_count, discards);
        assert_eq!(view.portal.dirty(), choice == CloseChoice::Cancel);
        if choice == CloseChoice::Discard {
            assert!(view.portal.draft.show_icon_padding);
        }
    }
}

#[test]
fn saved_hint_follows_the_unsaved_state_and_the_save_button_enables() {
    i18n::set("vi");
    let mut view = PortalView::open(Portal::open(AppConfig::fresh()), 400, 96);
    assert_eq!(view.saved_hint(), "✓ Đã lưu");
    assert!(!view.save_enabled());
    view.set_check("padding", false);
    assert_eq!(view.saved_hint(), "● Chưa lưu");
    assert_ne!(view.saved_hint(), "✓ Đã lưu");
    assert!(view.save_enabled());
}

#[test]
fn portal_info_shows_location_weather_region_and_season() {
    i18n::set("vi");
    let mut cfg = AppConfig::fresh();
    cfg.season = "autumn".into();
    cfg.weather_preview = "rain".into();
    cfg.normalize();
    let weather = WeatherSnapshot {
        ok: true,
        source: "test".into(),
        location_name: "Hà Nội".into(),
        country: "VN".into(),
        latitude: 21.02,
        longitude: 105.85,
        temperature_c: 24.4,
        weather_code: 61,
        is_day: true,
        precipitation: 1.0,
        cloud_cover: 80.0,
        fetched_unix: 0.0,
        error: None,
    };
    let info = portal_view::portal_info_lines(Some(&weather), &cfg, regions::get("hanoi"));
    assert!(info.line1.contains("Hà Nội"), "{}", info.line1);
    assert!(info.line1.contains("24"), "{}", info.line1);
    assert!(info.line2.contains("Mùa thu"), "{}", info.line2);
    assert!(info.line2.to_lowercase().contains("mưa"), "{}", info.line2);
    let missing = portal_view::portal_info_lines(None, &cfg, &regions::DEFAULT);
    assert!(!missing.line1.trim().is_empty());
}

#[test]
fn weather_hud_on_the_taskbar_is_gone_from_the_config_surface() {
    let cfg = config::parse_config_str(r#"{ "configVersion": 51, "showWeatherHud": true }"#).unwrap();
    assert!(!cfg.show_weather_hud);
}

#[test]
fn every_exit_path_is_wired_to_the_restore() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let tray = std::fs::read_to_string(root.join("src/TrayApp.cs")).unwrap();
    let program = std::fs::read_to_string(root.join("src/Program.cs")).unwrap();
    let exit = tray.find("private void ExitApp()").expect("ExitApp");
    let end = tray[exit..].find("ExitThread();").expect("ExitThread") + exit;
    let exit_body = &tray[exit..end];
    assert!(exit_body.contains("_tap.Shutdown("));
    assert!(exit_body.contains("_transparency.Restore()"));
    let close_at = exit_body.find("o.Close()").expect("o.Close");
    let shutdown_at = exit_body.find("_tap.Shutdown(").expect("shutdown");
    assert!(close_at < shutdown_at, "overlays must be gone before the stock fill comes back");
    assert!(tray.contains("TaskbarRestorePolicy.RestoreOnEffectOff("));
    assert!(tray.contains("TaskbarRestorePolicy.RestoreAfterAttach("));
    assert!(tray.contains("TaskbarRestorePolicy.RestoreAtStartup("));
    assert!(tray.contains("OnSessionEnding"));
    assert!(tray.contains("RestoreTaskbarNow(\"update (installer)\""));
    assert!(tray.contains("TaskbarHandback.Run("));
    assert!(program.contains("ProcessExit"));
    assert!(program.contains("TaskbarTapHost.EmergencyRestore("));
    assert!(program.contains("e.IsTerminating"));
}
