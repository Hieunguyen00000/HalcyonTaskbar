//! Taskbar geometry, icon cut-outs, free spans, and the Start-menu layout hold.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn empty() -> Self {
        Self { x: 0, y: 0, w: 0, h: 0 }
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub fn intersect(self, o: Self) -> Self {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = self.right().min(o.right());
        let y1 = self.bottom().min(o.bottom());
        if x1 <= x0 || y1 <= y0 {
            Self::empty()
        } else {
            Self::new(x0, y0, x1 - x0, y1 - y0)
        }
    }

    pub fn union(self, o: Self) -> Self {
        if self.is_empty() {
            return o;
        }
        if o.is_empty() {
            return self;
        }
        let x0 = self.x.min(o.x);
        let y0 = self.y.min(o.y);
        let x1 = self.right().max(o.right());
        let y1 = self.bottom().max(o.bottom());
        Self::new(x0, y0, x1 - x0, y1 - y0)
    }
}

pub fn is_vertical(bounds: Rect) -> bool {
    bounds.h > bounds.w
}

pub fn thickness(bounds: Rect) -> i32 {
    if is_vertical(bounds) { bounds.w } else { bounds.h }
}

pub fn length(bounds: Rect) -> i32 {
    if is_vertical(bounds) { bounds.h } else { bounds.w }
}

pub fn is_usable(bounds: Rect) -> bool {
    bounds.w >= 8 && bounds.h >= 8
}

pub fn is_auto_hidden(bounds: Rect, monitor: Rect) -> bool {
    if bounds.w <= 4 || bounds.h <= 4 {
        return true;
    }
    if monitor.w <= 0 || monitor.h <= 0 {
        return false;
    }
    let vis = bounds.intersect(monitor);
    vis.is_empty() || vis.w <= 4 || vis.h <= 4
}

pub fn along_span(item: Rect, bounds: Rect) -> (i32, i32) {
    if is_vertical(bounds) {
        (item.y - bounds.y, item.bottom() - bounds.y)
    } else {
        (item.x - bounds.x, item.right() - bounds.x)
    }
}

pub fn is_left_side(bounds: Rect, monitor: Rect) -> bool {
    if monitor.w <= 0 {
        return bounds.x <= 0;
    }
    (bounds.x - monitor.x) <= (monitor.right() - bounds.right())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutSnapshot {
    pub bounds: Rect,
    pub items: Vec<Rect>,
    pub task_area: Rect,
    pub tray_area: Rect,
    pub source: String,
    pub uia_count: i32,
}

impl LayoutSnapshot {
    pub fn signature(&self) -> String {
        let mut h: i32 = self.bounds.w.wrapping_mul(31).wrapping_add(self.bounds.h).wrapping_add(self.bounds.x).wrapping_add(self.bounds.y);
        for r in &self.items {
            h = h.wrapping_mul(31).wrapping_add(r.x).wrapping_add(r.y).wrapping_add(r.w).wrapping_add(r.h);
        }
        format!("{h:08X}:{}", self.items.len())
    }
}

pub fn fallback_conservative_cutout(bounds: Rect) -> Rect {
    if is_vertical(bounds) {
        let keep = (bounds.h / 8).clamp(8, bounds.w * 3);
        Rect::new(bounds.x, bounds.y + keep, bounds.w, (bounds.h - keep).max(0))
    } else {
        let keep = (bounds.w / 8).clamp(8, bounds.h * 3);
        Rect::new(bounds.x + keep, bounds.y, (bounds.w - keep).max(0), bounds.h)
    }
}

pub fn merge_nearby(mut rects: Vec<Rect>, gap: i32, vertical: bool) -> Vec<Rect> {
    if vertical {
        rects.sort_by_key(|r| r.y);
    } else {
        rects.sort_by_key(|r| r.x);
    }
    let mut out: Vec<Rect> = Vec::new();
    for r in rects {
        if let Some(last) = out.last_mut() {
            let touch = if vertical { r.y <= last.bottom() + gap } else { r.x <= last.right() + gap };
            if touch {
                *last = last.union(r);
                continue;
            }
        }
        out.push(r);
    }
    out
}

pub fn column_visibility(cutouts: &[Rect], bounds: Rect, width: i32, pad: i32, feather: i32) -> Vec<f32> {
    let width = width.max(0) as usize;
    let mut vis = vec![1.0f32; width];
    for c in cutouts {
        let (span_l, span_r) = along_span(*c, bounds);
        let l = span_l - pad;
        let r = span_r + pad;
        let a = 0.max(l - feather) as usize;
        let b = (width as i32).min(r + feather).max(0) as usize;
        for x in a..b.min(width) {
            let xi = x as i32;
            let v = if xi >= l && xi < r {
                0.0
            } else {
                let d = if xi < l { (l - xi) as f32 } else { (xi - r + 1) as f32 };
                let t = (d / (feather as f32 + 1.0)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            if v < vis[x] {
                vis[x] = v;
            }
        }
    }
    vis
}

pub fn free_spans(cutouts: &[Rect], bounds: Rect, width: i32, guard: i32, min_width: i32) -> Vec<(i32, i32)> {
    let mut spans = Vec::new();
    let mut scratch = Vec::new();
    free_spans_reuse(&mut spans, &mut scratch, cutouts, bounds, width, guard, min_width);
    spans
}

/// Same result as [`free_spans`], writing into two buffers the caller keeps.
/// The render loop reuses them so a frame with the train on does not allocate.
pub fn free_spans_reuse(spans: &mut Vec<(i32, i32)>, scratch: &mut Vec<(i32, i32)>, cutouts: &[Rect], bounds: Rect, width: i32, guard: i32, min_width: i32) {
    spans.clear();
    spans.push((0, width));
    for c in cutouts {
        let (a, b) = along_span(*c, bounds);
        let l = a - guard;
        let r = b + guard;
        scratch.clear();
        for s in spans.iter().copied() {
            if r <= s.0 || l >= s.1 {
                scratch.push(s);
                continue;
            }
            if l > s.0 {
                scratch.push((s.0, l));
            }
            if r < s.1 {
                scratch.push((r, s.1));
            }
        }
        std::mem::swap(spans, scratch);
    }
    spans.retain(|s| s.1 - s.0 >= min_width);
    spans.sort_by_key(|s| s.0);
}

pub fn place_badge(spans: &[(i32, i32)], width: f32, height: f32, margin: f32, bar_height: i32, right: bool) -> Option<(f32, f32, f32, f32)> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let fits: Vec<_> = spans.iter().copied().filter(|sp| (sp.1 - sp.0) as f32 >= width + 2.0 * margin).collect();
    if fits.is_empty() {
        return None;
    }
    let span = if right { fits[fits.len() - 1] } else { fits[0] };
    let bx = if right { span.1 as f32 - margin - width } else { span.0 as f32 + margin };
    Some((bx, (bar_height as f32 - height) / 2.0, width, height))
}

pub fn is_reliable(snap: &LayoutSnapshot) -> bool {
    if snap.uia_count <= 0 {
        return false;
    }
    let src = snap.source.to_ascii_lowercase();
    if src.starts_with("fallback") || src.starts_with("autohidden") {
        return false;
    }
    true
}

pub fn is_degraded(previous: &LayoutSnapshot, next: &LayoutSnapshot) -> bool {
    if !is_reliable(next) {
        return true;
    }
    if previous.uia_count >= 8 && next.uia_count <= previous.uia_count / 2 && next.tray_area.is_empty() && !previous.tray_area.is_empty() {
        return true;
    }
    false
}

pub fn should_retain(previous: Option<&LayoutSnapshot>, next: Option<&LayoutSnapshot>) -> bool {
    let (Some(previous), Some(next)) = (previous, next) else { return false };
    if !is_reliable(previous) || previous.bounds != next.bounds {
        return false;
    }
    if next.source.to_ascii_lowercase().starts_with("autohidden") {
        return false;
    }
    is_degraded(previous, next)
}

pub fn is_transient_failure(source: &str) -> bool {
    source.to_ascii_lowercase().starts_with("fallback")
}

pub fn should_keep_existing_overlay_layout(layout_source: &str, has_existing: bool) -> bool {
    has_existing && is_transient_failure(layout_source)
}

/// Where each landmark's left edge goes. Same rule as `RegionScenery.PlaceLandmarks`:
/// prefer the roomiest free span that can hold the silhouette, then share that
/// span's slack. One span covering the bar matches the even full-width spread.
/// A landmark that fits nowhere is `None` (C# skips it).
pub fn landmark_origins(widths: &[f32], spans_in: &[(f32, f32)], bar_w: f32) -> Vec<Option<f32>> {
    struct Span {
        l: f32,
        r: f32,
        used: f32,
        items: Vec<(usize, f32)>,
    }
    let mut spans: Vec<Span> = spans_in
        .iter()
        .copied()
        .filter(|(l, r)| r - l >= 12.0)
        .map(|(l, r)| Span { l, r, used: 0.0, items: Vec::new() })
        .collect();
    if spans.is_empty() {
        spans.push(Span { l: 0.0, r: bar_w, used: 0.0, items: Vec::new() });
    }
    for (i, &w) in widths.iter().enumerate() {
        let mut best: Option<usize> = None;
        let mut best_score = f32::MIN;
        for (s, span) in spans.iter().enumerate() {
            let free = span.r - span.l - span.used;
            if free < w + 4.0 {
                continue;
            }
            let score = free / (span.items.len() as f32 + 1.0);
            if score > best_score {
                best_score = score;
                best = Some(s);
            }
        }
        if let Some(s) = best {
            spans[s].used += w + 4.0;
            spans[s].items.push((i, w));
        }
    }
    let mut out = vec![None; widths.len()];
    for span in &spans {
        if span.items.is_empty() {
            continue;
        }
        let total: f32 = span.items.iter().map(|(_, w)| *w).sum();
        let slack = (span.r - span.l - total).max(0.0);
        let gap = slack / (span.items.len() as f32 + 1.0);
        let mut x = span.l + gap;
        for (i, w) in &span.items {
            out[*i] = Some(x);
            x += *w + gap;
        }
    }
    out
}

pub fn should_expand_collapsed_spans(layout_source: &str, total_free: f32, bar_width: f32) -> bool {
    if is_transient_failure(layout_source) {
        return false;
    }
    bar_width > 0.0 && total_free < bar_width * 0.08
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayRetention {
    Keep,
    Park,
    Dispose,
}

const INTERACTIVE_IDS: &[&str] = &[
    "StartButton", "SearchButton", "TaskViewButton", "WidgetsButton", "CopilotButton", "SystemTrayIcon",
    "NotificationCenterButton", "ControlCenterButton", "ShowDesktopButton",
];

/// Same filter the C# probe uses: keep real buttons and tray/task items, drop full-width frames.
pub fn accept_uia_item(class_name: &str, automation_id: &str, control_type: i32, item: Rect, bounds: Rect, offscreen: bool) -> bool {
    if item.w < 2 || item.h < 2 {
        return false;
    }
    if offscreen && item.w < 4 {
        return false;
    }
    let vertical = is_vertical(bounds);
    if !vertical && bounds.w > bounds.h && item.w >= (bounds.w as f32 * 0.6) as i32 {
        return false;
    }
    if vertical && bounds.h > bounds.w && item.h >= (bounds.h as f32 * 0.6) as i32 {
        return false;
    }
    let buttonish = matches!(control_type, 50000 | 50031 | 50011 | 50007 | 50002 | 50013 | 50005)
        || (control_type == 50021 && item.w < bounds.w / 3);
    let trayish = class_name.to_ascii_lowercase().starts_with("systemtray")
        || matches!(class_name, "TrayNotifyWnd" | "TrayClockWClass" | "NotifyIconOverflowWindow")
        || matches!(automation_id, "SystemTrayIcon" | "NotificationCenterButton" | "ControlCenterButton");
    let taskish = class_name.to_ascii_lowercase().contains("tasklistbutton")
        || matches!(automation_id, "StartButton" | "SearchButton" | "TaskViewButton" | "CopilotButton")
        || matches!(class_name, "MSTaskSwWClass" | "MSTaskListWClass");
    let known = INTERACTIVE_IDS.iter().any(|id| id.eq_ignore_ascii_case(automation_id))
        || trayish
        || taskish
        || automation_id.to_ascii_lowercase().starts_with("appid:");
    buttonish || known
}

pub fn is_legacy_taskbar_class(class_name: &str) -> bool {
    matches!(class_name, "TrayNotifyWnd" | "Start" | "TrayButton" | "TrayClockWClass" | "MSTaskSwWClass" | "MSTaskListWClass")
}

pub fn decide_overlay_retention(listed: bool, hwnd_alive: bool) -> OverlayRetention {
    if listed {
        OverlayRetention::Keep
    } else if hwnd_alive {
        OverlayRetention::Park
    } else {
        OverlayRetention::Dispose
    }
}

/// One taskbar window. `hwnd` is the native handle as a signed pointer-sized value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskbarInfo {
    pub hwnd: i64,
    pub bounds: Rect,
    pub is_primary: bool,
}

/// Combine the bars found this pass with last-known secondary hwnds that are still readable.
/// The primary hwnd is never re-added as a secondary. A hwnd already in `found`, or one
/// `try_read` cannot describe, is left out. Duplicates in `known_secondaries` are ignored.
pub fn merge_secondary_taskbars(
    found: &[TaskbarInfo],
    known_secondaries: &[i64],
    primary: i64,
    mut try_read: impl FnMut(i64) -> Option<TaskbarInfo>,
) -> Vec<TaskbarInfo> {
    let mut list = found.to_vec();
    let mut seen: std::collections::HashSet<i64> = list.iter().map(|b| b.hwnd).collect();
    if primary != 0 {
        seen.insert(primary);
    }
    for &h in known_secondaries {
        if h == 0 || !seen.insert(h) {
            continue;
        }
        if let Some(info) = try_read(h) {
            list.push(info);
        }
    }
    list
}

/// Already-materialized regions used by the per-bar layout hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionsHold {
    pub bounds: Rect,
    pub layout_source: String,
    pub auto_hidden: bool,
}

/// A source the overlay may trust: a real UIA read, not a fallback or auto-hide snapshot.
pub fn is_reliable_source(source: &str) -> bool {
    if source.is_empty() || is_transient_failure(source) {
        return false;
    }
    let src = source.to_ascii_lowercase();
    if src.starts_with("autohidden") {
        return false;
    }
    src.starts_with("uia(") || src.contains("uia(")
}

/// Same hold as `should_retain`, for regions already built for one hwnd.
/// A fallback on one bar does not affect the other bar.
pub fn should_retain_regions(previous: Option<&RegionsHold>, next: Option<&RegionsHold>) -> bool {
    let (Some(previous), Some(next)) = (previous, next) else {
        return false;
    };
    if !is_reliable_source(&previous.layout_source) || previous.bounds != next.bounds || next.auto_hidden {
        return false;
    }
    is_transient_failure(&next.layout_source)
}

#[cfg(test)]
mod reuse_tests {
    use super::{free_spans, free_spans_reuse, Rect};

    #[test]
    fn reused_spans_match_the_allocating_path() {
        let bar = Rect::new(0, 0, 400, 48);
        let cuts = [Rect::new(10, 0, 40, 48), Rect::new(200, 0, 30, 48)];
        let once = free_spans(&cuts, bar, 400, 0, 8);
        let mut a = Vec::new();
        let mut b = Vec::new();
        free_spans_reuse(&mut a, &mut b, &cuts, bar, 400, 0, 8);
        assert_eq!(a, once);
        let cap = a.capacity();
        free_spans_reuse(&mut a, &mut b, &cuts, bar, 400, 0, 8);
        assert!(a.capacity() >= cap);
        assert_eq!(a, once);
    }
}

#[cfg(test)]
mod landmark_tests {
    use super::landmark_origins;

    #[test]
    fn one_span_spreads_landmarks_the_way_a_full_bar_does() {
        let widths = [15.0, 13.0, 21.0];
        let lw = 400.0;
        let xs = landmark_origins(&widths, &[(0.0, lw)], lw);
        let total: f32 = widths.iter().sum();
        let gap = (lw - total) / (widths.len() as f32 + 1.0);
        let mut x = gap;
        for (i, w) in widths.iter().enumerate() {
            assert!((xs[i].unwrap() - x).abs() < 0.01, "{i}");
            x += w + gap;
        }
    }

    #[test]
    fn landmarks_sit_in_the_free_side_not_on_the_icon_cluster() {
        // Icons occupy the middle. Fuji is wide and belongs in the roomy left gap.
        let xs = landmark_origins(&[112.0, 19.0], &[(0.0, 280.0), (900.0, 1200.0)], 1200.0);
        for (x, w) in [(xs[0].unwrap(), 112.0), (xs[1].unwrap(), 19.0)] {
            let clear = x + w <= 280.0 + 0.1 || x >= 900.0 - 0.1;
            assert!(clear, "landmark at {x} overlaps the icon cluster");
        }
    }

    #[test]
    fn hanoi_keeps_the_turtle_tower_when_the_bridge_fits() {
        // Same widths and order as RegionScenery.PlaceLandmarks. The tower is
        // narrower than Long Biên and is considered first, so any gap that
        // holds the bridge also holds the tower. A gap under 34 px drops the
        // tower, and C# drops it for the same reason.
        let widths = [30.0_f32, 86.0, 17.0, 30.0];
        let placed = landmark_origins(&widths, &[(0.0, 220.0), (900.0, 1400.0)], 1400.0);
        assert!(placed.iter().all(|x| x.is_some()), "{placed:?}");
        let tight = landmark_origins(&widths, &[(0.0, 40.0), (200.0, 250.0)], 250.0);
        assert!(tight[0].is_some(), "30 px tower fits a 50 px gap");
        assert!(tight[1].is_none(), "86 px bridge does not");
        let none = landmark_origins(&widths, &[(0.0, 20.0)], 20.0);
        assert!(none[0].is_none() && none[1].is_none());
    }
}
