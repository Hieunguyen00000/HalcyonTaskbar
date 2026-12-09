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
    let mut spans = vec![(0, width)];
    for c in cutouts {
        let (a, b) = along_span(*c, bounds);
        let l = a - guard;
        let r = b + guard;
        let mut next = Vec::new();
        for s in spans {
            if r <= s.0 || l >= s.1 {
                next.push(s);
                continue;
            }
            if l > s.0 {
                next.push((s.0, l));
            }
            if r < s.1 {
                next.push((r, s.1));
            }
        }
        spans = next;
    }
    spans.retain(|s| s.1 - s.0 >= min_width);
    spans.sort_by_key(|s| s.0);
    spans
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
