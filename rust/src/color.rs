//! Straight RGBA colours. The frame buffer itself is stored BGRA for GDI.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Self {
            r: ch(self.r, other.r),
            g: ch(self.g, other.g),
            b: ch(self.b, other.b),
            a: ch(self.a, other.a),
        }
    }

    pub fn with_a(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// `#RRGGBB` or `#AARRGGBB`. Anything else returns `fallback`.
    pub fn parse(text: &str, fallback: Self) -> Self {
        let s = text.trim().trim_start_matches('#');
        if s.len() != 6 && s.len() != 8 {
            return fallback;
        }
        let Ok(v) = u32::from_str_radix(s, 16) else {
            return fallback;
        };
        if s.len() == 6 {
            Self::rgb(((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8)
        } else {
            Self::new(
                ((v >> 16) & 0xFF) as u8,
                ((v >> 8) & 0xFF) as u8,
                (v & 0xFF) as u8,
                ((v >> 24) & 0xFF) as u8,
            )
        }
    }

    pub fn luminance(self) -> f64 {
        fn lin(v: u8) -> f64 {
            let s = v as f64 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    pub fn contrast_ratio(a: Self, b: Self) -> f64 {
        let la = a.luminance();
        let lb = b.luminance();
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// Source-over of `top` onto an opaque `under`.
    pub fn over(top: Self, under: Self) -> Self {
        let a = top.a as f64 / 255.0;
        let mix = |t: u8, u: u8| (t as f64 * a + u as f64 * (1.0 - a)).round() as u8;
        Self::rgb(mix(top.r, under.r), mix(top.g, under.g), mix(top.b, under.b))
    }
}
