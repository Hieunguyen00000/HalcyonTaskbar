//! Anti-aliased scene, authored at 48 px like `DioramaRenderer` and scaled to the bar.
//! tiny-skia stores premultiplied RGBA. The host buffer is premultiplied BGRA.

use tiny_skia::{
    FillRule, GradientStop, LineCap, LinearGradient, Paint, Path, PathBuilder, PixmapMut, Point, RadialGradient, Rect, SpreadMode, Stroke,
    Transform,
};

use crate::config::AppConfig;
use crate::layout::{self, Rect as BarRect};
use crate::regions::{self, VehicleKind, WaterKind};
use crate::scene::SceneMood;
use crate::transit;

use super::{Cloud, Diorama, Drop, Mover};

const LOGICAL_H: f32 = 48.0;

pub fn to_bgra(rgba: &[u8], bgra: &mut [u8]) {
    for (s, d) in rgba.chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = s[3];
    }
}

pub fn draw_static(buf: &mut [u8], w: u32, h: u32, _cfg: &AppConfig, mood: &SceneMood, region_id: &str) {
    let Some(mut pm) = PixmapMut::from_bytes(buf, w, h) else { return };
    pm.fill(tiny_skia::Color::TRANSPARENT);
    let scale = h as f32 / LOGICAL_H;
    let logical_w = w as f32 / scale.max(0.01);
    let ts = Transform::from_scale(scale, scale);
    let ground = LOGICAL_H * 0.72;
    let region = regions::get(region_id);

    fill_vgradient(&mut pm, 0.0, 0.0, logical_w, LOGICAL_H, &ts, &[(0.0, mood.sky_top), (0.48, mood.sky_mid), (1.0, mood.sky_bot)]);
    horizon_glow(&mut pm, mood, logical_w, ground, &ts);
    stars(&mut pm, mood, logical_w, ground, &ts);
    celestial(&mut pm, mood, logical_w, ground, &ts);
    hills(&mut pm, mood, logical_w, ground, 7.5, 0.018, 0.4, 0.45, &ts);
    hills(&mut pm, mood, logical_w, ground, 4.2, 0.031, 1.7, 0.2, &ts);
    if region.water2 != WaterKind::None {
        water(&mut pm, mood, logical_w, ground, &ts);
    }
    ground_strip(&mut pm, mood, logical_w, ground, &ts);
    for (i, id) in region.landmarks.iter().enumerate() {
        let cx = (i as f32 + 0.5) / region.landmarks.len().max(1) as f32 * logical_w;
        landmark(&mut pm, id, cx, ground, mood, &ts);
    }
    if region.palms {
        for i in 0..4 {
            let x = logical_w * (i as f32 + 1.0) / 5.0;
            palm(&mut pm, x, ground, &ts);
        }
    }
    if mood.snow_cover > 0.05 {
        let a = (mood.snow_cover * 210.0) as u8;
        fill_rect(&mut pm, 0.0, ground - 1.2, logical_w, 2.4, 236, 242, 248, a, &ts);
    }
}

pub fn draw_dynamic(d: &mut Diorama, cfg: &AppConfig, mood: &SceneMood, region_id: &str, time_secs: f64, cutouts: &[BarRect], bar: BarRect) {
    let w = d.w;
    let h = d.h;
    let scale = h as f32 / LOGICAL_H;
    let logical_w = w as f32 / scale.max(0.01);
    let full = d.full_detail;
    let train_cycle = d.debug_train_cycle;
    let plane_cycle = d.debug_plane_cycle;
    let steps = d.motion_steps;
    let Diorama { work, clouds, rain, snow, birds, flies, bikes, cars, boats, petals, span_a, span_b, span_l, .. } = d;
    let Some(mut pm) = PixmapMut::from_bytes(work, w, h) else { return };
    let ts = Transform::from_scale(scale, scale);
    let ground = LOGICAL_H * 0.72;
    let region = regions::get(region_id);

    clouds_draw(&mut pm, clouds, mood, cfg, logical_w, &ts, steps);
    rain_draw(&mut pm, rain, mood, cfg, logical_w, &ts, steps);
    snow_draw(&mut pm, snow, mood, cfg, logical_w, time_secs, &ts);
    if mood.is_storm && cfg.show_weather_effects {
        let flash = ((time_secs * 3.7).sin()).max(0.0).powf(8.0);
        if flash > 0.02 {
            fill_rect(&mut pm, 0.0, 0.0, logical_w, ground, 220, 230, 255, (flash * 70.0) as u8, &ts);
        }
    }
    if cfg.show_ambient_details {
        lamps(&mut pm, logical_w, ground, mood.lights_k, &ts);
    }
    if cfg.show_cyclist {
        traffic(&mut pm, bikes, cars, boats, region, logical_w, ground, mood.lights_k, &ts, steps);
    }
    if cfg.show_train {
        train(&mut pm, span_a, span_b, span_l, cfg, cutouts, bar, w, scale, logical_w, ground, time_secs, train_cycle, full, mood.lights_k, &ts);
    }
    if cfg.show_airplane {
        plane(&mut pm, cfg, logical_w, ground, time_secs, plane_cycle, full, &ts);
    }
    if cfg.show_ambient_details && mood.day_k > 0.15 && !mood.is_storm {
        birds_draw(&mut pm, birds, mood, logical_w, time_secs, &ts, steps);
        for (i, p) in petals.iter_mut().enumerate() {
            p.x = (p.x + p.v * 0.02 * steps).fract();
            p.y = (p.y + 0.004 * steps).fract();
            fill_oval(&mut pm, p.x * logical_w, p.y * LOGICAL_H * 0.8, 1.6, 1.1, 255, 190, 214, 160, &ts);
            let _ = i;
        }
    }
    if cfg.show_ambient_details && mood.stars_k > 0.05 {
        for f in flies.iter_mut() {
            f.x = (f.x + f.v * steps).fract();
            fill_oval(&mut pm, f.x * logical_w, 10.0 + f.y * 12.0, 1.2, 1.2, 220, 255, 160, (180.0 * mood.stars_k) as u8, &ts);
        }
    }
    if region.landmarks.contains(&"dragon-bridge") {
        let phase = time_secs.rem_euclid(45.0);
        if phase < 3.2 {
            let k = (phase / 3.2) as f32;
            let cx = logical_w * 0.5;
            for i in 0..7 {
                let a = (200.0 * (1.0 - k) * (1.0 - i as f32 / 8.0)) as u8;
                fill_oval(&mut pm, cx + k * (6.0 + i as f32 * 2.2), ground - 16.0 - (i as f32 * 1.7).sin() * 1.2, 2.8 + i as f32 * 0.3, 2.4, 255, (120 + i * 15) as u8, 40, a, &ts);
            }
        }
    }
    drop(pm);
    mask_icons(work, w, h, cfg, cutouts, bar, scale);
}

fn mask_icons(px: &mut [u8], w: u32, h: u32, cfg: &AppConfig, cutouts: &[BarRect], bar: BarRect, scale: f32) {
    if !cfg.icon_safe_fade || cutouts.is_empty() {
        return;
    }
    let pad = if cfg.show_icon_padding { (2.0 * scale).round().max(2.0) as i32 } else { 0 };
    let feather = if cfg.show_icon_padding { (6.0 * scale).round().max(4.0) as i32 } else { (1.5 * scale).round().max(1.0) as i32 };
    let vis = layout::column_visibility(cutouts, bar, w as i32, pad, feather);
    for x in 0..w as usize {
        let v = vis.get(x).copied().unwrap_or(1.0);
        if v >= 0.999 {
            continue;
        }
        for y in 0..h as usize {
            let i = (y * w as usize + x) * 4;
            for c in 0..4 {
                px[i + c] = (px[i + c] as f32 * v) as u8;
            }
        }
    }
}

fn fill_vgradient(pm: &mut PixmapMut, x: f32, y: f32, w: f32, h: f32, ts: &Transform, stops: &[(f32, crate::color::Rgba)]) {
    let grad = LinearGradient::new(
        Point::from_xy(x, y),
        Point::from_xy(x, y + h),
        stops.iter().map(|(p, c)| GradientStop::new(*p, rgba(*c))).collect(),
        SpreadMode::Pad,
        *ts,
    );
    let Some(grad) = grad else { return };
    let Some(rect) = Rect::from_xywh(x, y, w, h) else { return };
    let path = PathBuilder::from_rect(rect);
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = grad;
    pm.fill_path(&path, &paint, FillRule::Winding, *ts, None);
}

fn rgba(c: crate::color::Rgba) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn solid(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color_rgba8(r, g, b, a);
    paint
}

fn fill_path(pm: &mut PixmapMut, path: &Path, r: u8, g: u8, b: u8, a: u8, ts: &Transform) {
    let paint = solid(r, g, b, a);
    pm.fill_path(path, &paint, FillRule::Winding, *ts, None);
}

fn fill_rect(pm: &mut PixmapMut, x: f32, y: f32, w: f32, h: f32, r: u8, g: u8, b: u8, a: u8, ts: &Transform) {
    let Some(rect) = Rect::from_xywh(x, y, w.max(0.0), h.max(0.0)) else { return };
    let path = PathBuilder::from_rect(rect);
    fill_path(pm, &path, r, g, b, a, ts);
}

fn fill_oval(pm: &mut PixmapMut, cx: f32, cy: f32, w: f32, h: f32, r: u8, g: u8, b: u8, a: u8, ts: &Transform) {
    let Some(rect) = Rect::from_xywh(cx - w * 0.5, cy - h * 0.5, w.max(0.2), h.max(0.2)) else { return };
    let mut pb = PathBuilder::new();
    pb.push_oval(rect);
    let Some(path) = pb.finish() else { return };
    fill_path(pm, &path, r, g, b, a, ts);
}

fn stroke_lines(pm: &mut PixmapMut, pts: &[(f32, f32)], width: f32, r: u8, g: u8, b: u8, a: u8, ts: &Transform) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    let Some(path) = pb.finish() else { return };
    let paint = solid(r, g, b, a);
    let stroke = Stroke { width, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() };
    pm.stroke_path(&path, &paint, &stroke, *ts, None);
}

fn horizon_glow(pm: &mut PixmapMut, mood: &SceneMood, logical_w: f32, ground: f32, ts: &Transform) {
    let ga = (40.0 * (1.0 - mood.day_k) + if mood.is_clear { 70.0 } else { 30.0 } * mood.day_k + 120.0 * mood.warm_k) as u8;
    if ga == 0 {
        return;
    }
    let cx = (0.03 + 0.94 * mood.sun_t.clamp(0.0, 1.0)) * logical_w;
    let cy = ground * 0.55;
    let radius = logical_w * 0.42;
    let center = tiny_skia::Color::from_rgba8(mood.horizon_glow.r, mood.horizon_glow.g, mood.horizon_glow.b, ga);
    let edge = tiny_skia::Color::from_rgba8(mood.horizon_glow.r, mood.horizon_glow.g, mood.horizon_glow.b, 0);
    let Some(grad) = RadialGradient::new(Point::from_xy(cx, cy), Point::from_xy(cx, cy), radius, vec![GradientStop::new(0.0, center), GradientStop::new(1.0, edge)], SpreadMode::Pad, *ts) else { return };
    let Some(rect) = Rect::from_xywh(0.0, 0.0, logical_w, LOGICAL_H) else { return };
    let path = PathBuilder::from_rect(rect);
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = grad;
    pm.fill_path(&path, &paint, FillRule::Winding, *ts, None);
}

fn stars(pm: &mut PixmapMut, mood: &SceneMood, logical_w: f32, ground: f32, ts: &Transform) {
    if mood.stars_k < 0.05 {
        return;
    }
    for i in 0..36 {
        let x = ((i * 97) % 1000) as f32 / 1000.0 * logical_w;
        let y = ((i * 41) % 1000) as f32 / 1000.0 * ground * 0.55;
        let tw = 0.45 + 0.55 * (0.5 + 0.5 * (i as f32 * 0.7).sin());
        let a = (tw * 200.0 * mood.stars_k * (1.0 - mood.cloudiness * 0.7)).clamp(0.0, 220.0) as u8;
        let s = 0.7 + (i % 3) as f32 * 0.35;
        fill_oval(pm, x, y, s, s, 230, 236, 255, a, ts);
    }
}

fn arc_point(t: f32, r: f32, logical_w: f32, ground: f32) -> (f32, f32, f32) {
    let t = t.clamp(-0.05, 1.05);
    let elev = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0);
    let x = logical_w * (0.03 + 0.94 * t.clamp(0.0, 1.0));
    let horizon = ground + r * 0.35;
    let top = r + 1.6;
    let y = horizon - elev * (horizon - top);
    (x, y, elev)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn celestial(pm: &mut PixmapMut, mood: &SceneMood, logical_w: f32, ground: f32, ts: &Transform) {
    if mood.moon_t > -0.02 && mood.moon_t < 1.02 {
        let mr = LOGICAL_H * 0.115;
        let (mx, my, elev) = arc_point(mood.moon_t, mr, logical_w, ground);
        let edge = smoothstep(-0.02, 0.06, mood.moon_t) * (1.0 - smoothstep(0.94, 1.02, mood.moon_t));
        let veil = (1.0 - mood.cloudiness * 0.6 - if mood.is_rainy { 0.25 } else { 0.0 } - if mood.is_snow { 0.2 } else { 0.0 }).clamp(0.12, 1.0);
        let k = edge * (1.0 - 0.85 * mood.day_k) * veil;
        if k > 0.02 {
            fill_oval(pm, mx, my, mr * 6.4, mr * 6.4, 200, 212, 255, ((45.0 + 45.0 * mood.moon_phase) * k) as u8, ts);
            fill_oval(pm, mx, my, mr * 2.0, mr * 2.0, 238, 236, 220, (235.0 * k) as u8, ts);
            fill_oval(pm, mx - mr * 0.15, my - mr * 0.1, mr * 0.5, mr * 0.45, 120, 120, 130, (36.0 * k) as u8, ts);
            let _ = elev;
        }
    }
    if mood.sun_t > -0.02 && mood.sun_t < 1.02 && !mood.is_storm {
        let r0 = LOGICAL_H * 0.13;
        let (_, _, e0) = arc_point(mood.sun_t, r0, logical_w, ground);
        let r = r0 * (1.0 + 0.25 * (1.0 - e0));
        let (cx, cy, elev) = arc_point(mood.sun_t, r, logical_w, ground);
        let edge = smoothstep(-0.02, 0.05, mood.sun_t) * (1.0 - smoothstep(0.95, 1.02, mood.sun_t));
        let veil = (1.0 - mood.cloudiness * 0.6 - if mood.is_rainy { 0.25 } else { 0.0 }).clamp(0.12, 1.0);
        let k = edge * veil;
        if k > 0.02 {
            let hi = smoothstep(0.05, 0.6, elev);
            let core_r = (255.0 * (1.0 - hi) + 255.0 * hi) as u8;
            let core_g = (148.0 + (246.0 - 148.0) * hi) as u8;
            let core_b = (64.0 + (216.0 - 64.0) * hi) as u8;
            fill_oval(pm, cx, cy, r * 6.8, r * 6.8, 255, (140.0 + 90.0 * hi) as u8, (70.0 + 90.0 * hi) as u8, (105.0 * k) as u8, ts);
            fill_oval(pm, cx, cy, r * 2.6, r * 2.6, core_r, core_g, core_b, (85.0 * k) as u8, ts);
            fill_oval(pm, cx, cy, r * 2.0, r * 2.0, core_r, core_g, core_b, (245.0 * k) as u8, ts);
            fill_oval(pm, cx - r * 0.15, cy - r * 0.2, r * 0.8, r * 0.8, 255, 255, 240, (110.0 * k) as u8, ts);
        }
    }
}

fn hills(pm: &mut PixmapMut, mood: &SceneMood, logical_w: f32, ground: f32, amp: f32, freq: f32, phase: f32, mix_sky: f32, ts: &Transform) {
    let col = mood.silhouette.mix(mood.sky_bot, mix_sky);
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, LOGICAL_H);
    pb.line_to(0.0, ground);
    let steps = 48;
    for i in 0..=steps {
        let x = logical_w * i as f32 / steps as f32;
        let y = ground - amp * (x * freq + phase).sin().abs() - amp * 0.35 * (x * freq * 0.47 + phase).cos();
        pb.line_to(x, y);
    }
    pb.line_to(logical_w, LOGICAL_H);
    pb.close();
    let Some(path) = pb.finish() else { return };
    fill_path(pm, &path, col.r, col.g, col.b, 255, ts);
}

fn water(pm: &mut PixmapMut, mood: &SceneMood, logical_w: f32, ground: f32, ts: &Transform) {
    let top = mood.sky_bot.mix(crate::color::Rgba::rgb(40, 90, 130), 0.45);
    let bot = mood.ground.mix(crate::color::Rgba::rgb(20, 50, 80), 0.5);
    let y0 = ground - 7.0;
    fill_vgradient(pm, 0.0, y0, logical_w, 8.0, ts, &[(0.0, top), (1.0, bot)]);
    for i in 0..((logical_w / 18.0) as i32) {
        let x = (i as f32 * 18.0 + 4.0) % logical_w;
        stroke_lines(pm, &[(x, y0 + 1.5), (x + 2.5, y0 + 1.5)], 0.6, 255, 255, 255, (70.0 - 20.0 * mood.lights_k) as u8, ts);
    }
}

fn ground_strip(pm: &mut PixmapMut, mood: &SceneMood, logical_w: f32, ground: f32, ts: &Transform) {
    fill_vgradient(pm, 0.0, ground, logical_w, LOGICAL_H - ground + 1.0, ts, &[(0.0, mood.ground_hi), (1.0, mood.ground)]);
    stroke_lines(pm, &[(0.0, LOGICAL_H - 4.5), (logical_w, LOGICAL_H - 4.5)], 1.2, mood.ground_hi.r, mood.ground_hi.g, mood.ground_hi.b, 160, ts);
}

fn landmark(pm: &mut PixmapMut, id: &str, cx: f32, ground: f32, mood: &SceneMood, ts: &Transform) {
    let s = mood.silhouette;
    match id {
        "landmark81" => fill_rect(pm, cx - 3.0, ground - 28.0, 6.0, 28.0, s.r, s.g, s.b, 255, ts),
        "bitexco" | "tokyo-tower" | "sydney-tower" | "empire-state" => {
            fill_tri(pm, cx, ground - 30.0, 16.0, 30.0, s.r, s.g, s.b, ts);
            fill_oval(pm, cx + 4.0, ground - 22.0, 3.0, 3.0, 255, 210, 80, (200.0 * mood.lights_k.max(0.15)) as u8, ts);
        }
        "eiffel" => {
            fill_tri(pm, cx, ground - 32.0, 18.0, 32.0, s.r, s.g, s.b, ts);
            stroke_lines(pm, &[(cx - 6.0, ground - 16.0), (cx + 6.0, ground - 16.0)], 0.8, s.r, s.g, s.b, 255, ts);
        }
        "fuji" => fill_tri(pm, cx, ground - 26.0, 36.0, 26.0, 240, 246, 252, ts),
        "torii" => {
            stroke_lines(pm, &[(cx - 8.0, ground), (cx - 8.0, ground - 16.0)], 1.4, 180, 40, 40, 255, ts);
            stroke_lines(pm, &[(cx + 8.0, ground), (cx + 8.0, ground - 16.0)], 1.4, 180, 40, 40, 255, ts);
            stroke_lines(pm, &[(cx - 10.0, ground - 16.0), (cx + 10.0, ground - 16.0)], 1.6, 180, 40, 40, 255, ts);
        }
        "harbour-bridge" | "brooklyn-bridge" | "longbien" | "hills-bridge" | "baSonBridge" | "golden-bridge" => {
            stroke_lines(pm, &[(cx - 28.0, ground - 2.0), (cx, ground - 14.0), (cx + 28.0, ground - 2.0)], 1.6, s.r, s.g, s.b, 255, ts);
        }
        "opera-house" => {
            fill_oval(pm, cx - 8.0, ground - 4.0, 10.0, 12.0, s.r, s.g, s.b, 255, ts);
            fill_oval(pm, cx, ground - 6.0, 12.0, 14.0, s.r, s.g, s.b, 255, ts);
            fill_oval(pm, cx + 8.0, ground - 4.0, 10.0, 12.0, s.r, s.g, s.b, 255, ts);
        }
        "statue-liberty" => fill_rect(pm, cx - 2.0, ground - 22.0, 4.0, 22.0, s.r, s.g, s.b, 255, ts),
        "arc-triomphe" => fill_rect(pm, cx - 10.0, ground - 12.0, 20.0, 12.0, s.r, s.g, s.b, 255, ts),
        "turtle-tower" => fill_rect(pm, cx - 6.0, ground - 14.0, 12.0, 14.0, s.r, s.g, s.b, 255, ts),
        "cozy-skyline" => {
            for (dx, bh) in [(-14.0, 10.0), (-6.0, 16.0), (2.0, 12.0), (10.0, 18.0)] {
                fill_rect(pm, cx + dx, ground - bh, 6.0, bh, s.r, s.g, s.b, 255, ts);
            }
        }
        _ => fill_rect(pm, cx - 4.0, ground - 16.0, 8.0, 16.0, s.r, s.g, s.b, 255, ts),
    }
}

fn fill_tri(pm: &mut PixmapMut, cx: f32, top: f32, width: f32, height: f32, r: u8, g: u8, b: u8, ts: &Transform) {
    let path = polygon(&[(cx, top), (cx - width * 0.5, top + height), (cx + width * 0.5, top + height)]);
    let Some(path) = path else { return };
    fill_path(pm, &path, r, g, b, 255, ts);
}

fn polygon(pts: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    pb.finish()
}

fn palm(pm: &mut PixmapMut, x: f32, ground: f32, ts: &Transform) {
    stroke_lines(pm, &[(x, ground), (x + 1.0, ground - 14.0)], 1.3, 40, 90, 40, 255, ts);
    stroke_lines(pm, &[(x + 1.0, ground - 14.0), (x - 6.0, ground - 10.0)], 1.1, 40, 120, 50, 255, ts);
    stroke_lines(pm, &[(x + 1.0, ground - 14.0), (x + 8.0, ground - 10.0)], 1.1, 40, 120, 50, 255, ts);
    stroke_lines(pm, &[(x + 1.0, ground - 14.0), (x + 2.0, ground - 18.0)], 1.0, 40, 120, 50, 255, ts);
}

fn clouds_draw(pm: &mut PixmapMut, clouds: &mut [Cloud], mood: &SceneMood, cfg: &AppConfig, logical_w: f32, ts: &Transform, steps: f32) {
    if !(cfg.show_weather_effects || mood.cloudiness > 0.2) {
        return;
    }
    let wind = if mood.is_storm { 1.8 } else if mood.is_rainy { 1.25 } else { 0.7 };
    let col_r = (90.0 + (242.0 - 90.0) * mood.day_k) as u8;
    let col_g = (98.0 + (246.0 - 98.0) * mood.day_k) as u8;
    let col_b = (120.0 + (250.0 - 120.0) * mood.day_k) as u8;
    for (i, c) in clouds.iter_mut().enumerate() {
        c.x = (c.x + c.s * wind * steps).rem_euclid(1.2);
        if c.x > 1.05 {
            c.x = -0.15;
        }
        let x = c.x * logical_w;
        let y = 3.0 + c.y * 18.0;
        let w = 22.0 + c.r;
        let h = 7.0 + (i % 3) as f32;
        let a = (70.0 + 80.0 * mood.cloudiness).clamp(0.0, 170.0) as u8;
        fill_oval(pm, x, y + h * 0.35, w * 0.55, h * 0.8, col_r, col_g, col_b, a, ts);
        fill_oval(pm, x + w * 0.28, y, w * 0.5, h * 0.85, col_r, col_g, col_b, a, ts);
        fill_oval(pm, x + w * 0.5, y + h * 0.25, w * 0.5, h * 0.75, col_r, col_g, col_b, a, ts);
    }
}

fn rain_draw(pm: &mut PixmapMut, drops: &mut [Drop], mood: &SceneMood, cfg: &AppConfig, logical_w: f32, ts: &Transform, steps: f32) {
    if !(cfg.show_weather_effects && mood.rain_amt > 0.05) {
        return;
    }
    let n = ((drops.len() as f32) * mood.rain_amt) as usize;
    let speed = if mood.is_storm { 1.45 } else { 1.0 };
    for d in drops.iter_mut().take(n) {
        d.x += d.v * 0.04 * speed * steps;
        d.y += d.v * 0.15 * speed * steps;
        if d.y > LOGICAL_H + 2.0 {
            d.y = -2.0;
            d.x = (d.x + 17.0) % logical_w.max(1.0);
        }
        let x = d.x.rem_euclid(logical_w.max(1.0));
        stroke_lines(pm, &[(x, d.y), (x + 1.2, d.y + d.len)], 1.05, 186, 206, 224, 150, ts);
    }
}

fn snow_draw(pm: &mut PixmapMut, flakes: &mut [Drop], mood: &SceneMood, cfg: &AppConfig, logical_w: f32, time_secs: f64, ts: &Transform) {
    if !(cfg.show_weather_effects && mood.snow_amt > 0.05) {
        return;
    }
    let n = ((flakes.len() as f32) * mood.snow_amt) as usize;
    for d in flakes.iter_mut().take(n) {
        d.y += d.v * 0.05;
        d.x += (time_secs as f32 * 0.4 + d.v).sin() * 0.2;
        if d.y > LOGICAL_H + 1.0 {
            d.y = -1.0;
        }
        let x = d.x.rem_euclid(logical_w.max(1.0));
        fill_oval(pm, x, d.y, 1.6, 1.6, 245, 248, 252, 220, ts);
    }
}

fn lamps(pm: &mut PixmapMut, logical_w: f32, ground: f32, lights: f32, ts: &Transform) {
    let mut x = 36.0;
    while x < logical_w - 8.0 {
        stroke_lines(pm, &[(x, ground - 14.0), (x, ground)], 1.15, 20, 18, 16, 200, ts);
        let head = (220.0 * (1.0 - lights) + 255.0 * lights) as u8;
        fill_oval(pm, x, ground - 14.5, 2.4, 2.8, head, (180.0 + 40.0 * lights) as u8, (80.0 + 70.0 * lights) as u8, 230, ts);
        if lights > 0.05 {
            fill_oval(pm, x, ground - 14.5, 6.0, 6.0, 255, 214, 140, (70.0 * lights) as u8, ts);
        }
        x += 70.0;
    }
}

fn traffic(pm: &mut PixmapMut, bikes: &mut [Mover], cars: &mut [Mover], boats: &mut [Mover], region: &regions::RegionProfile, logical_w: f32, ground: f32, lights: f32, ts: &Transform, steps: f32) {
    for b in bikes.iter_mut() {
        b.x = (b.x + b.v * 0.015 * steps).fract();
        let x = b.x * logical_w;
        stroke_lines(pm, &[(x, ground - 1.0), (x + 8.0, ground - 1.0)], 1.0, 40, 40, 44, 255, ts);
        fill_oval(pm, x + 1.5, ground - 1.0, 3.2, 3.2, 30, 30, 34, 255, ts);
        fill_oval(pm, x + 7.0, ground - 1.0, 3.2, 3.2, 30, 30, 34, 255, ts);
    }
    for (i, car) in cars.iter_mut().enumerate() {
        let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
        car.x = (car.x + dir * car.v * 0.012 * steps).rem_euclid(1.0);
        let x = car.x * logical_w;
        let kind = region.road.get(i % region.road.len().max(1)).map(|k| k.0).unwrap_or(VehicleKind::Car);
        let (rw, rh, r, g, b) = match kind {
            VehicleKind::CityBus | VehicleKind::TourBus => (16.0, 6.0, 40, 90, 160),
            VehicleKind::Taxi => (12.0, 4.5, 230, 190, 40),
            _ => (12.0, 4.2, 70, 78, 88),
        };
        fill_rect(pm, x, ground - rh - 1.0, rw, rh, r, g, b, 235, ts);
        if lights > 0.2 {
            fill_oval(pm, x + rw, ground - rh * 0.5, 2.2, 1.6, 255, 220, 140, (lights * 220.0) as u8, ts);
        }
    }
    if region.water2 != WaterKind::None {
        for boat in boats.iter_mut() {
            boat.x = (boat.x + boat.v * steps).fract();
            let x = boat.x * logical_w;
            fill_oval(pm, x, ground - 6.0, 14.0, 4.0, 90, 70, 50, 230, ts);
        }
    }
}

fn train(
    pm: &mut PixmapMut,
    span_a: &mut Vec<(i32, i32)>,
    span_b: &mut Vec<(i32, i32)>,
    span_l: &mut Vec<(f32, f32)>,
    cfg: &AppConfig,
    cutouts: &[BarRect],
    bar: BarRect,
    width: u32,
    scale: f32,
    logical_w: f32,
    ground: f32,
    time_secs: f64,
    debug_cycle: Option<f64>,
    full: bool,
    lights: f32,
    ts: &Transform,
) {
    layout::free_spans_reuse(span_a, span_b, cutouts, bar, width as i32, 0, 8);
    span_l.clear();
    if span_a.is_empty() {
        span_l.push((0.0, logical_w));
    } else {
        span_l.extend(span_a.iter().map(|(l, r)| (*l as f32 / scale, *r as f32 / scale)));
    }
    let (sl, sr) = transit::station_span(span_l, logical_w);
    let train_w = 90.0;
    let stop_left = (sl + 12.0).min(logical_w - train_w);
    fill_rect(pm, sl, ground - 3.0, ((sr - sl).max(40.0)) * 0.35, 3.2, 90, 78, 64, 230, ts);
    let period = (cfg.train_crossing_minutes as f64 * 60.0).max(1.0);
    let phase0 = transit::train_stop_start();
    let p = debug_cycle.unwrap_or_else(|| transit::cycle(phase0, time_secs, period));
    let st = transit::train_evaluate(p, logical_w, train_w, stop_left);
    if st.visible {
        draw_consist(pm, st.x, ground - 1.2, lights, st.doors, ts);
        if full {
            passengers(pm, st.x, ground, st.alighting, st.boarding, sl, sr, ts);
        }
    }
}

/// Locomotive and three carriages, scaled so the consist matches the 90 px cycle width.
fn draw_consist(pm: &mut PixmapMut, x: f32, y: f32, lights: f32, doors: f32, ts: &Transform) {
    let s = 90.0 / (176.0 * 0.8);
    let g = |v: f32| v * s;
    let mut cx = x;
    for idx in 0..3 {
        let w = g(38.0);
        fill_rect(pm, cx, y - g(14.0), w, g(12.0), 54 + idx * 2, 38, 42, 255, ts);
        fill_rect(pm, cx - g(0.5), y - g(16.0), w + g(1.0), g(2.4), 34, 24, 28, 255, ts);
        let wa = (140.0 + 80.0 * lights) as u8;
        fill_rect(pm, cx + g(5.0), y - g(12.0), g(6.0), g(5.0), 255, 210, 120, wa, ts);
        fill_rect(pm, cx + g(27.0), y - g(12.0), g(6.0), g(5.0), 255, 210, 120, wa, ts);
        fill_rect(pm, cx + g(16.0), y - g(12.4), g(6.0), g(9.6), 78, 54, 58, 255, ts);
        if doors > 0.01 {
            fill_rect(pm, cx + g(16.6), y - g(11.8), g(4.8) * (0.35 + 0.65 * doors), g(8.8), 255, 226, 160, (235.0 * doors) as u8, ts);
        }
        wheel(pm, cx + g(8.0), y, ts);
        wheel(pm, cx + g(26.0), y, ts);
        cx += g(40.0);
    }
    fill_rect(pm, cx + g(6.0), y - g(13.0), g(36.0), g(11.0), 48, 36, 40, 255, ts);
    fill_oval(pm, cx + g(40.0), y - g(7.5), g(12.0), g(11.0), 48, 36, 40, 255, ts);
    fill_rect(pm, cx, y - g(18.0), g(16.0), g(16.0), 62, 42, 44, 255, ts);
    fill_rect(pm, cx - g(1.0), y - g(20.0), g(18.0), g(3.0), 36, 24, 26, 255, ts);
    fill_rect(pm, cx + g(28.0), y - g(21.0), g(5.0), g(9.0), 36, 24, 26, 255, ts);
    let wa = (160.0 + 70.0 * lights) as u8;
    fill_rect(pm, cx + g(3.0), y - g(16.0), g(5.0), g(5.0), 255, 214, 130, wa, ts);
    fill_rect(pm, cx + g(9.0), y - g(16.0), g(5.0), g(5.0), 255, 214, 130, wa, ts);
    fill_oval(pm, cx + g(48.0), y - g(9.0), g(4.2), g(4.2), 255, 236, 180, (180.0 + 75.0 * lights) as u8, ts);
    wheel(pm, cx + g(12.0), y, ts);
    wheel(pm, cx + g(28.0), y, ts);
}

fn wheel(pm: &mut PixmapMut, x: f32, y: f32, ts: &Transform) {
    fill_oval(pm, x, y - 1.2, 6.2, 6.2, 22, 20, 20, 255, ts);
    fill_oval(pm, x, y - 1.2, 2.2, 2.2, 80, 72, 68, 255, ts);
}

fn passengers(pm: &mut PixmapMut, train_x: f32, ground: f32, alighting: f32, boarding: f32, plat_l: f32, plat_r: f32, ts: &Transform) {
    let shirts = [(214, 90, 80), (70, 130, 200), (232, 180, 60), (96, 170, 120), (170, 100, 190), (236, 236, 232)];
    let n = 6i32;
    for k in 0..n {
        let door = k / 2;
        let dir = if k % 2 == 0 { -1.0 } else { 1.0 };
        let door_x = train_x + (door as f32 * 22.0 + 10.0);
        if door_x < plat_l + 4.0 || door_x > plat_r - 4.0 {
            continue;
        }
        let (progress, color_i) = if alighting > 0.0 && alighting < 1.0 {
            (transit::passenger_walk(alighting, k, n), k)
        } else if boarding > 0.0 && boarding < 1.0 {
            (transit::passenger_walk(boarding, k, n), k + 3)
        } else {
            continue;
        };
        if progress <= 0.0 || progress >= 1.0 {
            continue;
        }
        let along = if boarding > 0.0 && boarding < 1.0 { 1.0 - progress } else { progress };
        let x = door_x + dir * (10.0 + 8.0 * along);
        let (r, g, b) = shirts[(color_i as usize) % shirts.len()];
        fill_rect(pm, x - 1.2, ground - 7.0, 2.6, 4.2, r, g, b, 255, ts);
        fill_oval(pm, x, ground - 8.2, 2.2, 2.2, 238, 200, 164, 255, ts);
    }
}

fn plane(pm: &mut PixmapMut, cfg: &AppConfig, logical_w: f32, ground: f32, time_secs: f64, debug_cycle: Option<f64>, full: bool, ts: &Transform) {
    let period = (cfg.airplane_cycle_minutes as f64 * 60.0).max(1.0);
    let phase0 = if full { 0.24 } else { 0.0 };
    let p = debug_cycle.unwrap_or_else(|| transit::cycle(phase0, time_secs, period));
    let st = transit::plane_evaluate(p, logical_w);
    if !st.visible {
        return;
    }
    let x = st.x;
    let y = ground - st.alt;
    let path = polygon(&[(x - 8.0, y + 1.0), (x + 10.0, y - st.pitch_deg * 0.05), (x + 8.0, y + 1.4), (x - 2.0, y + 4.0)]);
    let Some(path) = path else { return };
    fill_path(pm, &path, 236, 240, 244, 240, ts);
    stroke_lines(pm, &[(x - 1.0, y), (x + 2.0, y - 3.5)], 1.1, 210, 214, 220, 230, ts);
}

fn birds_draw(pm: &mut PixmapMut, birds: &mut [Mover], mood: &SceneMood, logical_w: f32, time_secs: f64, ts: &Transform, steps: f32) {
    let a = (160.0 * mood.day_k) as u8;
    if a < 8 {
        return;
    }
    for (i, b) in birds.iter_mut().enumerate() {
        b.x = (b.x + b.v * 0.01 * steps).fract();
        let x = b.x * logical_w;
        let y = 6.0 + b.y * 10.0 + b.kind as f32 + (time_secs as f32 * 1.5 + i as f32).sin() * 1.5;
        let flap = 2.2 + (time_secs as f32 * 6.0 + i as f32).sin() * 1.2;
        stroke_lines(pm, &[(x - 3.5, y + flap * 0.2), (x, y), (x + 3.5, y + flap * 0.2)], 1.05, 30, 30, 32, a, ts);
    }
}
