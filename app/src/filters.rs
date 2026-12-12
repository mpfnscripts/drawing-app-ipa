//! Adjustments and filters applied to a layer (respecting the selection).

use crate::tools::box_blur_channel;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Filter {
    HueSatLight { hue: f32, sat: f32, light: f32 },
    BrightnessContrast { brightness: f32, contrast: f32 },
    ColorBalance { r: f32, g: f32, b: f32 },
    Levels { black: f32, white: f32, gamma: f32 },
    Curves { shadows: f32, midtones: f32, highlights: f32 },
    GaussianBlur { radius: f32 },
    MotionBlur { angle: f32, distance: f32 },
    Sharpen { amount: f32, radius: f32 },
    Noise { amount: f32, mono: bool },
    Pixelate { size: f32 },
    Posterize { levels: f32 },
    Threshold { level: f32 },
    Invert,
    Desaturate,
    Sepia,
    GradientMap { dark: [f32; 3], light: [f32; 3] },
    Bloom { radius: f32, strength: f32, threshold: f32 },
    ChromaticAberration { amount: f32 },
}

impl Filter {
    pub fn catalog() -> Vec<(&'static str, Filter)> {
        vec![
            ("Hue / Saturation / Lightness", Filter::HueSatLight { hue: 0.0, sat: 0.0, light: 0.0 }),
            ("Brightness / Contrast", Filter::BrightnessContrast { brightness: 0.0, contrast: 0.0 }),
            ("Color Balance", Filter::ColorBalance { r: 0.0, g: 0.0, b: 0.0 }),
            ("Levels", Filter::Levels { black: 0.0, white: 1.0, gamma: 1.0 }),
            ("Curves", Filter::Curves { shadows: 0.0, midtones: 0.0, highlights: 0.0 }),
            ("Gradient Map", Filter::GradientMap { dark: [0.1, 0.05, 0.3], light: [1.0, 0.85, 0.4] }),
            ("Gaussian Blur", Filter::GaussianBlur { radius: 6.0 }),
            ("Motion Blur", Filter::MotionBlur { angle: 0.0, distance: 20.0 }),
            ("Sharpen", Filter::Sharpen { amount: 0.8, radius: 2.0 }),
            ("Noise", Filter::Noise { amount: 0.15, mono: true }),
            ("Bloom", Filter::Bloom { radius: 12.0, strength: 0.6, threshold: 0.6 }),
            ("Chromatic Aberration", Filter::ChromaticAberration { amount: 4.0 }),
            ("Pixelate", Filter::Pixelate { size: 8.0 }),
            ("Posterize", Filter::Posterize { levels: 5.0 }),
            ("Threshold", Filter::Threshold { level: 0.5 }),
            ("Invert", Filter::Invert),
            ("Desaturate", Filter::Desaturate),
            ("Sepia", Filter::Sepia),
        ]
    }

    pub fn has_params(&self) -> bool {
        !matches!(self, Filter::Invert | Filter::Desaturate | Filter::Sepia)
    }
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn hue2rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 0.5 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s == 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    (hue2rgb(p, q, h + 1.0 / 3.0), hue2rgb(p, q, h), hue2rgb(p, q, h - 1.0 / 3.0))
}

fn per_pixel(src: &[u8], f: impl Fn(f32, f32, f32) -> (f32, f32, f32)) -> Vec<u8> {
    let mut out = src.to_vec();
    for p in out.chunks_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let (r, g, b) = f(p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        p[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        p[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        p[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

/// Blur straight-alpha RGBA in premultiplied space.
fn blur(src: &[u8], w: usize, h: usize, radius: f32) -> Vec<u8> {
    let r = (radius / 1.7).round().max(1.0) as usize;
    let mut ch: Vec<Vec<f32>> = vec![vec![0.0; w * h]; 4];
    for i in 0..w * h {
        let a = src[i * 4 + 3] as f32;
        ch[0][i] = src[i * 4] as f32 * a / 255.0;
        ch[1][i] = src[i * 4 + 1] as f32 * a / 255.0;
        ch[2][i] = src[i * 4 + 2] as f32 * a / 255.0;
        ch[3][i] = a;
    }
    for c in ch.iter_mut() {
        for _ in 0..3 {
            box_blur_channel(c, w, h, r);
        }
    }
    let mut out = vec![0u8; src.len()];
    for i in 0..w * h {
        let a = ch[3][i];
        if a > 0.01 {
            out[i * 4] = (ch[0][i] * 255.0 / a).round().clamp(0.0, 255.0) as u8;
            out[i * 4 + 1] = (ch[1][i] * 255.0 / a).round().clamp(0.0, 255.0) as u8;
            out[i * 4 + 2] = (ch[2][i] * 255.0 / a).round().clamp(0.0, 255.0) as u8;
        }
        out[i * 4 + 3] = a.round().clamp(0.0, 255.0) as u8;
    }
    out
}

pub fn apply(filter: &Filter, src: &[u8], w: usize, h: usize) -> Vec<u8> {
    match *filter {
        Filter::Invert => per_pixel(src, |r, g, b| (1.0 - r, 1.0 - g, 1.0 - b)),
        Filter::Desaturate => per_pixel(src, |r, g, b| {
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            (l, l, l)
        }),
        Filter::Sepia => per_pixel(src, |r, g, b| {
            (
                0.393 * r + 0.769 * g + 0.189 * b,
                0.349 * r + 0.686 * g + 0.168 * b,
                0.272 * r + 0.534 * g + 0.131 * b,
            )
        }),
        Filter::HueSatLight { hue, sat, light } => per_pixel(src, |r, g, b| {
            let (mut hh, mut s, mut l) = rgb_to_hsl(r, g, b);
            hh = (hh + hue / 360.0).rem_euclid(1.0);
            s = if sat >= 0.0 { s + (1.0 - s) * sat * s.min(1.0) } else { s * (1.0 + sat) };
            l = if light >= 0.0 { l + (1.0 - l) * light } else { l * (1.0 + light) };
            hsl_to_rgb(hh, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
        }),
        Filter::BrightnessContrast { brightness, contrast } => {
            let k = (1.0 + contrast).max(0.0).powf(2.0);
            per_pixel(src, move |r, g, b| {
                let f = |v: f32| (v - 0.5) * k + 0.5 + brightness;
                (f(r), f(g), f(b))
            })
        }
        Filter::ColorBalance { r: dr, g: dg, b: db } => per_pixel(src, move |r, g, b| (r + dr * 0.5, g + dg * 0.5, b + db * 0.5)),
        Filter::Levels { black, white, gamma } => per_pixel(src, move |r, g, b| {
            let f = |v: f32| (((v - black) / (white - black).max(0.01)).clamp(0.0, 1.0)).powf(1.0 / gamma.max(0.05));
            (f(r), f(g), f(b))
        }),
        Filter::Curves { shadows, midtones, highlights } => per_pixel(src, move |r, g, b| {
            // smooth 3-point curve through (0.25, 0.25+s), (0.5, 0.5+m), (0.75, 0.75+h)
            let f = |v: f32| {
                let ws = (1.0 - (v - 0.25).abs() * 4.0).max(0.0);
                let wm = (1.0 - (v - 0.5).abs() * 4.0).max(0.0);
                let wh = (1.0 - (v - 0.75).abs() * 4.0).max(0.0);
                v + (shadows * ws + midtones * wm + highlights * wh) * 0.5
            };
            (f(r), f(g), f(b))
        }),
        Filter::GradientMap { dark, light } => per_pixel(src, move |r, g, b| {
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            (dark[0] + (light[0] - dark[0]) * l, dark[1] + (light[1] - dark[1]) * l, dark[2] + (light[2] - dark[2]) * l)
        }),
        Filter::Posterize { levels } => {
            let n = levels.max(2.0) - 1.0;
            per_pixel(src, move |r, g, b| ((r * n).round() / n, (g * n).round() / n, (b * n).round() / n))
        }
        Filter::Threshold { level } => per_pixel(src, move |r, g, b| {
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            let v = if l >= level { 1.0 } else { 0.0 };
            (v, v, v)
        }),
        Filter::GaussianBlur { radius } => blur(src, w, h, radius),
        Filter::MotionBlur { angle, distance } => {
            let (s, c) = angle.to_radians().sin_cos();
            let steps = distance.max(1.0) as i32;
            let mut out = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let mut acc = [0.0f32; 4];
                    for k in -steps / 2..=steps / 2 {
                        let sx = (x as f32 + c * k as f32).round() as i64;
                        let sy = (y as f32 + s * k as f32).round() as i64;
                        let sx = sx.clamp(0, w as i64 - 1) as usize;
                        let sy = sy.clamp(0, h as i64 - 1) as usize;
                        let i = (sy * w + sx) * 4;
                        let a = src[i + 3] as f32;
                        acc[0] += src[i] as f32 * a;
                        acc[1] += src[i + 1] as f32 * a;
                        acc[2] += src[i + 2] as f32 * a;
                        acc[3] += a;
                    }
                    let n = (steps / 2 * 2 + 1) as f32;
                    let o = (y * w + x) * 4;
                    if acc[3] > 0.0 {
                        out[o] = (acc[0] / acc[3]) as u8;
                        out[o + 1] = (acc[1] / acc[3]) as u8;
                        out[o + 2] = (acc[2] / acc[3]) as u8;
                    }
                    out[o + 3] = (acc[3] / n) as u8;
                }
            }
            out
        }
        Filter::Sharpen { amount, radius } => {
            let bl = blur(src, w, h, radius);
            let mut out = src.to_vec();
            for i in 0..w * h {
                for ch in 0..3 {
                    let o = src[i * 4 + ch] as f32;
                    let b = bl[i * 4 + ch] as f32;
                    out[i * 4 + ch] = (o + (o - b) * amount * 2.0).round().clamp(0.0, 255.0) as u8;
                }
            }
            out
        }
        Filter::Noise { amount, mono } => {
            let mut out = src.to_vec();
            let mut s: u32 = 12345;
            let mut rnd = || {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                (s & 0xffff) as f32 / 65535.0 - 0.5
            };
            for p in out.chunks_mut(4) {
                if p[3] == 0 {
                    continue;
                }
                let n0 = rnd() * amount * 255.0 * 2.0;
                for ch in 0..3 {
                    let n = if mono { n0 } else { rnd() * amount * 255.0 * 2.0 };
                    p[ch] = (p[ch] as f32 + n).round().clamp(0.0, 255.0) as u8;
                }
            }
            out
        }
        Filter::Pixelate { size } => {
            let s = size.max(1.0) as usize;
            let mut out = src.to_vec();
            let mut by = 0;
            while by < h {
                let mut bx = 0;
                while bx < w {
                    let mut acc = [0.0f32; 4];
                    let mut n = 0.0;
                    for y in by..(by + s).min(h) {
                        for x in bx..(bx + s).min(w) {
                            let i = (y * w + x) * 4;
                            let a = src[i + 3] as f32;
                            acc[0] += src[i] as f32 * a;
                            acc[1] += src[i + 1] as f32 * a;
                            acc[2] += src[i + 2] as f32 * a;
                            acc[3] += a;
                            n += 1.0;
                        }
                    }
                    let px = if acc[3] > 0.0 {
                        [(acc[0] / acc[3]) as u8, (acc[1] / acc[3]) as u8, (acc[2] / acc[3]) as u8, (acc[3] / n) as u8]
                    } else {
                        [0, 0, 0, 0]
                    };
                    for y in by..(by + s).min(h) {
                        for x in bx..(bx + s).min(w) {
                            let i = (y * w + x) * 4;
                            out[i..i + 4].copy_from_slice(&px);
                        }
                    }
                    bx += s;
                }
                by += s;
            }
            out
        }
        Filter::Bloom { radius, strength, threshold } => {
            let mut bright = src.to_vec();
            for p in bright.chunks_mut(4) {
                let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
                if l < threshold {
                    p[3] = 0;
                }
            }
            let bl = blur(&bright, w, h, radius);
            let mut out = src.to_vec();
            for i in 0..w * h {
                let ba = bl[i * 4 + 3] as f32 / 255.0 * strength;
                for ch in 0..3 {
                    let o = out[i * 4 + ch] as f32;
                    out[i * 4 + ch] = (o + bl[i * 4 + ch] as f32 * ba).min(255.0) as u8;
                }
                out[i * 4 + 3] = out[i * 4 + 3].max((ba * 255.0).min(255.0) as u8);
            }
            out
        }
        Filter::ChromaticAberration { amount } => {
            let d = amount.round() as i64;
            let mut out = src.to_vec();
            for y in 0..h {
                for x in 0..w {
                    let o = (y * w + x) * 4;
                    let rx = (x as i64 - d).clamp(0, w as i64 - 1) as usize;
                    let bx = (x as i64 + d).clamp(0, w as i64 - 1) as usize;
                    out[o] = src[(y * w + rx) * 4];
                    out[o + 2] = src[(y * w + bx) * 4 + 2];
                    out[o + 3] = src[o + 3].max(src[(y * w + rx) * 4 + 3]).max(src[(y * w + bx) * 4 + 3]);
                }
            }
            out
        }
    }
}

/// Apply filter and blend with the original according to the selection.
pub fn apply_masked(filter: &Filter, src: &[u8], w: usize, h: usize, sel: Option<&Vec<u8>>, alpha_lock: bool) -> Vec<u8> {
    let mut out = apply(filter, src, w, h);
    if let Some(s) = sel {
        for i in 0..w * h {
            let t = s[i] as f32 / 255.0;
            if t >= 1.0 {
                continue;
            }
            let m = crate::doc::mix_px(&src[i * 4..i * 4 + 4], &out[i * 4..i * 4 + 4], t);
            out[i * 4..i * 4 + 4].copy_from_slice(&m);
        }
    }
    if alpha_lock {
        for i in 0..w * h {
            out[i * 4 + 3] = src[i * 4 + 3];
        }
    }
    out
}
