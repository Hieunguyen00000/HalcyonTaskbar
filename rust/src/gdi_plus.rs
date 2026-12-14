//! Thin GDI+ flat API. The Windows scene uses the same rasterizer as the C# app.
#![cfg(windows)]

use std::sync::Once;

#[repr(C)]
struct StartupInput {
    version: u32,
    callback: usize,
    background: i32,
    external: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PointF {
    x: f32,
    y: f32,
}

static START: Once = Once::new();
static mut TOKEN: usize = 0;

fn startup() {
    START.call_once(|| unsafe {
        let input = StartupInput { version: 1, callback: 0, background: 0, external: 0 };
        let mut token = 0usize;
        let _ = GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        TOKEN = token;
    });
}

pub struct Graphics {
    raw: *mut std::ffi::c_void,
    bmp: *mut std::ffi::c_void,
}

impl Graphics {
    /// Wrap a top-down premultiplied BGRA buffer. GDI+ draws straight into it.
    pub fn from_bgra(buf: &mut [u8], w: u32, h: u32) -> Option<Self> {
        startup();
        if w == 0 || h == 0 || buf.len() < (w as usize) * (h as usize) * 4 {
            return None;
        }
        unsafe {
            let mut bmp = std::ptr::null_mut();
            let status = GdipCreateBitmapFromScan0(w as i32, h as i32, (w * 4) as i32, 0xE200B, buf.as_mut_ptr(), &mut bmp);
            if status != 0 || bmp.is_null() {
                return None;
            }
            let mut g = std::ptr::null_mut();
            if GdipGetImageGraphicsContext(bmp, &mut g) != 0 || g.is_null() {
                GdipDisposeImage(bmp);
                return None;
            }
            GdipSetSmoothingMode(g, 4);
            GdipSetPixelOffsetMode(g, 2);
            GdipSetCompositingQuality(g, 1);
            GdipSetCompositingMode(g, 0);
            GdipSetTextRenderingHint(g, 3);
            Some(Self { raw: g, bmp })
        }
    }

    pub fn crisp(&self) {
        unsafe {
            GdipSetSmoothingMode(self.raw, 0);
            GdipSetPixelOffsetMode(self.raw, 3);
        }
    }

    pub fn smooth(&self) {
        unsafe {
            GdipSetSmoothingMode(self.raw, 4);
            GdipSetPixelOffsetMode(self.raw, 2);
        }
    }

    pub fn scale(&self, s: f32) {
        unsafe { GdipScaleWorldTransform(self.raw, s, s, 0) };
    }

    pub fn clear(&self) {
        unsafe { GdipGraphicsClear(self.raw, 0) };
    }

    pub fn fill_rect(&self, brush: Brush, x: f32, y: f32, w: f32, h: f32) {
        unsafe { GdipFillRectangle(self.raw, brush.0, x, y, w, h) };
    }

    pub fn fill_ellipse(&self, brush: Brush, x: f32, y: f32, w: f32, h: f32) {
        unsafe { GdipFillEllipse(self.raw, brush.0, x, y, w, h) };
    }

    pub fn fill_path(&self, brush: Brush, path: &Path) {
        unsafe { GdipFillPath(self.raw, brush.0, path.0) };
    }

    pub fn draw_line(&self, pen: Pen, x0: f32, y0: f32, x1: f32, y1: f32) {
        unsafe { GdipDrawLine(self.raw, pen.0, x0, y0, x1, y1) };
    }

    pub fn draw_string(&self, text: &str, size: f32, x: f32, y: f32, color: u32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let name: Vec<u16> = "Segoe UI".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let mut family = std::ptr::null_mut();
            if GdipCreateFontFamilyFromName(name.as_ptr(), std::ptr::null_mut(), &mut family) != 0 {
                return;
            }
            let mut font = std::ptr::null_mut();
            if GdipCreateFont(family, size, 0, 2, &mut font) != 0 {
                GdipDeleteFontFamily(family);
                return;
            }
            let brush = Brush::solid(color);
            let rect = RectF { x, y, w: 800.0, h: size * 2.0 };
            GdipDrawString(self.raw, wide.as_ptr(), wide.len() as i32, font, &rect, std::ptr::null_mut(), brush.0);
            drop(brush);
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
        }
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe {
            if !self.raw.is_null() {
                GdipDeleteGraphics(self.raw);
            }
            if !self.bmp.is_null() {
                GdipDisposeImage(self.bmp);
            }
        }
    }
}

pub struct Brush(*mut std::ffi::c_void);

impl Brush {
    pub fn solid(argb: u32) -> Self {
        startup();
        let mut b = std::ptr::null_mut();
        unsafe { GdipCreateSolidFill(argb, &mut b) };
        Self(b)
    }

    pub fn vertical(x: f32, y: f32, w: f32, h: f32, c0: u32, c1: u32) -> Self {
        startup();
        let mut b = std::ptr::null_mut();
        unsafe { GdipCreateLineBrushFromRect(&RectF { x, y, w, h }, c0, c1, 1, 0, &mut b) };
        Self(b)
    }

    /// Three-stop vertical blend, matching `LinearGradientBrush.InterpolationColors`.
    pub fn vertical3(x: f32, y: f32, w: f32, h: f32, c0: u32, c1: u32, c2: u32) -> Self {
        let brush = Self::vertical(x, y, w, h, c0, c2);
        let colors = [c0, c1, c2];
        let pos = [0.0f32, 0.48, 1.0];
        unsafe { GdipSetLinePresetBlend(brush.0, colors.as_ptr(), pos.as_ptr(), 3) };
        brush
    }

    /// Center-to-edge fade, the same brush as `PathGradientBrush`.
    pub fn path_fade(path: &Path, cx: f32, cy: f32, center: u32, edge: u32) -> Self {
        startup();
        let mut b = std::ptr::null_mut();
        unsafe {
            if GdipCreatePathGradientFromPath(path.raw(), &mut b) != 0 || b.is_null() {
                return Self::solid(center);
            }
            GdipSetPathGradientCenterColor(b, center);
            let mut n = 1i32;
            GdipSetPathGradientSurroundColorsWithCount(b, &edge, &mut n);
            let pt = PointF { x: cx, y: cy };
            GdipSetPathGradientCenterPoint(b, &pt);
        }
        Self(b)
    }
}

impl Drop for Brush {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                GdipDeleteBrush(self.0);
            }
        }
    }
}

pub struct Pen(*mut std::ffi::c_void);

impl Pen {
    pub fn new(argb: u32, width: f32) -> Self {
        Self::with_caps(argb, width, 2)
    }

    /// Flat caps. Rain streaks use these; round caps add a blob the C# pen does not.
    pub fn flat(argb: u32, width: f32) -> Self {
        Self::with_caps(argb, width, 0)
    }

    fn with_caps(argb: u32, width: f32, cap: i32) -> Self {
        startup();
        let mut p = std::ptr::null_mut();
        unsafe {
            GdipCreatePen1(argb, width, 2, &mut p);
            GdipSetPenStartCap(p, cap);
            GdipSetPenEndCap(p, cap);
        }
        Self(p)
    }

    pub fn set_color(&self, argb: u32) {
        unsafe { GdipSetPenColor(self.0, argb) };
    }
}

impl Drop for Pen {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                GdipDeletePen(self.0);
            }
        }
    }
}

pub struct Path(*mut std::ffi::c_void);

impl Path {
    pub fn new() -> Self {
        startup();
        let mut p = std::ptr::null_mut();
        unsafe { GdipCreatePath(0, &mut p) };
        Self(p)
    }

    pub fn start(&self) {
        unsafe { GdipStartPathFigure(self.0) };
    }

    pub fn close(&self) {
        unsafe { GdipClosePathFigure(self.0) };
    }

    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        unsafe { GdipAddPathLine(self.0, x0, y0, x1, y1) };
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe { GdipAddPathRectangle(self.0, x, y, w, h) };
    }

    pub fn ellipse(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe { GdipAddPathEllipse(self.0, x, y, w, h) };
    }

    pub fn bezier(&self, pts: &[(f32, f32); 4]) {
        let p: Vec<PointF> = pts.iter().map(|p| PointF { x: p.0, y: p.1 }).collect();
        unsafe { GdipAddPathBeziers(self.0, p.as_ptr(), 4) };
    }

    pub fn arc(&self, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) {
        unsafe { GdipAddPathArc(self.0, x, y, w, h, start, sweep) };
    }

    pub fn pie(&self, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) {
        unsafe { GdipAddPathPie(self.0, x, y, w, h, start, sweep) };
    }

    pub fn curve(&self, pts: &[(f32, f32)], tension: f32) {
        if pts.len() < 2 {
            return;
        }
        let p: Vec<PointF> = pts.iter().map(|q| PointF { x: q.0, y: q.1 }).collect();
        unsafe { GdipAddPathCurve2(self.0, p.as_ptr(), p.len() as i32, tension) };
    }

    pub fn raw(&self) -> *mut std::ffi::c_void {
        self.0
    }

    pub fn poly(&self, pts: &[(f32, f32)]) {
        if pts.len() < 3 {
            return;
        }
        let p: Vec<PointF> = pts.iter().map(|q| PointF { x: q.0, y: q.1 }).collect();
        unsafe {
            GdipStartPathFigure(self.0);
            GdipAddPathPolygon(self.0, p.as_ptr(), p.len() as i32);
            GdipClosePathFigure(self.0);
        }
    }
}

impl Drop for Path {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                GdipDeletePath(self.0);
            }
        }
    }
}

pub fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

pub fn from_rgba(c: crate::color::Rgba) -> u32 {
    argb(c.a, c.r, c.g, c.b)
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: *mut std::ffi::c_void) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32, scan0: *mut u8, bmp: *mut *mut std::ffi::c_void) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut std::ffi::c_void, g: *mut *mut std::ffi::c_void) -> i32;
    fn GdipDeleteGraphics(g: *mut std::ffi::c_void) -> i32;
    fn GdipDisposeImage(image: *mut std::ffi::c_void) -> i32;
    fn GdipSetSmoothingMode(g: *mut std::ffi::c_void, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: *mut std::ffi::c_void, mode: i32) -> i32;
    fn GdipSetCompositingQuality(g: *mut std::ffi::c_void, q: i32) -> i32;
    fn GdipSetCompositingMode(g: *mut std::ffi::c_void, mode: i32) -> i32;
    fn GdipSetTextRenderingHint(g: *mut std::ffi::c_void, hint: i32) -> i32;
    fn GdipGraphicsClear(g: *mut std::ffi::c_void, color: u32) -> i32;
    fn GdipScaleWorldTransform(g: *mut std::ffi::c_void, sx: f32, sy: f32, order: i32) -> i32;
    fn GdipFillRectangle(g: *mut std::ffi::c_void, brush: *mut std::ffi::c_void, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillEllipse(g: *mut std::ffi::c_void, brush: *mut std::ffi::c_void, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillPath(g: *mut std::ffi::c_void, brush: *mut std::ffi::c_void, path: *mut std::ffi::c_void) -> i32;
    fn GdipDrawLine(g: *mut std::ffi::c_void, pen: *mut std::ffi::c_void, x0: f32, y0: f32, x1: f32, y1: f32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut std::ffi::c_void) -> i32;
    fn GdipCreateLineBrushFromRect(rect: *const RectF, c1: u32, c2: u32, mode: i32, wrap: i32, brush: *mut *mut std::ffi::c_void) -> i32;
    fn GdipSetLinePresetBlend(brush: *mut std::ffi::c_void, colors: *const u32, positions: *const f32, count: i32) -> i32;
    fn GdipDeleteBrush(brush: *mut std::ffi::c_void) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut std::ffi::c_void) -> i32;
    fn GdipSetPenColor(pen: *mut std::ffi::c_void, color: u32) -> i32;
    fn GdipSetPenStartCap(pen: *mut std::ffi::c_void, cap: i32) -> i32;
    fn GdipSetPenEndCap(pen: *mut std::ffi::c_void, cap: i32) -> i32;
    fn GdipDeletePen(pen: *mut std::ffi::c_void) -> i32;
    fn GdipCreatePath(mode: i32, path: *mut *mut std::ffi::c_void) -> i32;
    fn GdipDeletePath(path: *mut std::ffi::c_void) -> i32;
    fn GdipStartPathFigure(path: *mut std::ffi::c_void) -> i32;
    fn GdipClosePathFigure(path: *mut std::ffi::c_void) -> i32;
    fn GdipAddPathLine(path: *mut std::ffi::c_void, x0: f32, y0: f32, x1: f32, y1: f32) -> i32;
    fn GdipAddPathRectangle(path: *mut std::ffi::c_void, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipAddPathEllipse(path: *mut std::ffi::c_void, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipAddPathBeziers(path: *mut std::ffi::c_void, points: *const PointF, count: i32) -> i32;
    fn GdipAddPathPolygon(path: *mut std::ffi::c_void, points: *const PointF, count: i32) -> i32;
    fn GdipAddPathArc(path: *mut std::ffi::c_void, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipAddPathPie(path: *mut std::ffi::c_void, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipAddPathCurve2(path: *mut std::ffi::c_void, points: *const PointF, count: i32, tension: f32) -> i32;
    fn GdipCreatePathGradientFromPath(path: *mut std::ffi::c_void, brush: *mut *mut std::ffi::c_void) -> i32;
    fn GdipSetPathGradientCenterColor(brush: *mut std::ffi::c_void, color: u32) -> i32;
    fn GdipSetPathGradientSurroundColorsWithCount(brush: *mut std::ffi::c_void, colors: *const u32, count: *mut i32) -> i32;
    fn GdipSetPathGradientCenterPoint(brush: *mut std::ffi::c_void, point: *const PointF) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, collection: *mut std::ffi::c_void, family: *mut *mut std::ffi::c_void) -> i32;
    fn GdipDeleteFontFamily(family: *mut std::ffi::c_void) -> i32;
    fn GdipCreateFont(family: *mut std::ffi::c_void, size: f32, style: i32, unit: i32, font: *mut *mut std::ffi::c_void) -> i32;
    fn GdipDeleteFont(font: *mut std::ffi::c_void) -> i32;
    fn GdipDrawString(
        g: *mut std::ffi::c_void,
        text: *const u16,
        len: i32,
        font: *mut std::ffi::c_void,
        rect: *const RectF,
        format: *mut std::ffi::c_void,
        brush: *mut std::ffi::c_void,
    ) -> i32;
}
