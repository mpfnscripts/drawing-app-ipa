//! Pixel tools: flood fill, selections, gradient, transforms, canvas operations.

use crate::doc::{over, Document, IRect};

/// Flood region from (x,y) comparing colors in `src` (RGBA) with tolerance 0..1.
pub fn flood_region(src: &[u8], w: usize, h: usize, x: usize, y: usize, tol: f32, contiguous: bool) -> Vec<u8> {
    let mut mask = vec![0u8; w * h];
    if x >= w || y >= h {
        return mask;
    }
    let i0 = (y * w + x) * 4;
    let target = [src[i0] as i32, src[i0 + 1] as i32, src[i0 + 2] as i32, src[i0 + 3] as i32];
    let limit = (tol * 255.0 * 2.0) as i32;
    let close = |i: usize| -> bool {
        let p = &src[i * 4..i * 4 + 4];
        let ta = target[3];
        let pa = p[3] as i32;
        if ta == 0 && pa == 0 {
            return true;
        }
        let d = (p[0] as i32 - target[0]).abs().max((p[1] as i32 - target[1]).abs()).max((p[2] as i32 - target[2]).abs());
        let dc = d * pa.min(ta) / 255;
        dc.max((pa - ta).abs()) <= limit
    };
    if !contiguous {
        for i in 0..w * h {
            if close(i) {
                mask[i] = 255;
            }
        }
        return mask;
    }
    let mut stack = vec![(x, y)];
    while let Some((sx, sy)) = stack.pop() {
        let row = sy * w;
        if mask[row + sx] != 0 || !close(row + sx) {
            continue;
        }
        let mut l = sx;
        while l > 0 && mask[row + l - 1] == 0 && close(row + l - 1) {
            l -= 1;
        }
        let mut r = sx;
        while r + 1 < w && mask[row + r + 1] == 0 && close(row + r + 1) {
            r += 1;
        }
        let mut up = false;
        let mut down = false;
        for xx in l..=r {
            mask[row + xx] = 255;
            if sy > 0 {
                let ok = mask[row - w + xx] == 0 && close(row - w + xx);
                if ok && !up {
                    stack.push((xx, sy - 1));
                }
                up = ok;
            }
            if sy + 1 < h {
                let ok = mask[row + w + xx] == 0 && close(row + w + xx);
                if ok && !down {
                    stack.push((xx, sy + 1));
                }
                down = ok;
            }
        }
    }
    // grow by one pixel to avoid halos around anti-aliased lines
    let mut grown = mask.clone();
    for yy in 0..h {
        for xx in 0..w {
            if mask[yy * w + xx] == 0 {
                let mut n = false;
                if xx > 0 && mask[yy * w + xx - 1] != 0 { n = true; }
                if xx + 1 < w && mask[yy * w + xx + 1] != 0 { n = true; }
                if yy > 0 && mask[(yy - 1) * w + xx] != 0 { n = true; }
                if yy + 1 < h && mask[(yy + 1) * w + xx] != 0 { n = true; }
                if n {
                    grown[yy * w + xx] = 160;
                }
            }
        }
    }
    grown
}

#[inline]
pub fn sel_val(sel: Option<&Vec<u8>>, i: usize) -> f32 {
    match sel {
        Some(s) => s[i] as f32 / 255.0,
        None => 1.0,
    }
}

/// Fill the active layer using a region mask.
pub fn fill_with_mask(doc: &mut Document, region: &[u8], color: [f32; 3], opacity: f32, label: &str) {
    let idx = doc.active;
    let before = doc.layers[idx].pixels.clone();
    let w = doc.w;
    let mut bbox = IRect::empty();
    let alpha_lock = doc.layers[idx].alpha_lock;
    for i in 0..doc.w * doc.h {
        if region[i] == 0 {
            continue;
        }
        let a = region[i] as f32 / 255.0 * sel_val(doc.selection.as_ref(), i) * opacity;
        if a <= 0.0 {
            continue;
        }
        let p = &mut doc.layers[idx].px_mut()[i * 4..i * 4 + 4];
        let keep = p[3];
        over(p, color, a);
        if alpha_lock {
            p[3] = keep;
        }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        bbox = bbox.union(&IRect::new(x, y, x + 1, y + 1));
    }
    if !bbox.is_empty() {
        doc.mark_dirty(bbox);
        doc.push_pixels(idx, bbox, &before, label);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SelOp {
    Replace,
    Add,
    Subtract,
    Intersect,
}

pub fn combine_selection(doc: &Document, new_mask: Vec<u8>, op: SelOp) -> Option<Vec<u8>> {
    let out: Vec<u8> = match (op, &doc.selection) {
        (SelOp::Replace, _) => new_mask,
        (SelOp::Add, None) | (SelOp::Intersect, None) => new_mask,
        (SelOp::Subtract, None) => return None,
        (SelOp::Add, Some(s)) => s.iter().zip(new_mask.iter()).map(|(a, b)| (*a).max(*b)).collect(),
        (SelOp::Subtract, Some(s)) => s.iter().zip(new_mask.iter()).map(|(a, b)| a.saturating_sub(*b)).collect(),
        (SelOp::Intersect, Some(s)) => s.iter().zip(new_mask.iter()).map(|(a, b)| (*a).min(*b)).collect(),
    };
    if out.iter().all(|v| *v == 0) {
        None
    } else {
        Some(out)
    }
}

pub fn rect_mask(w: usize, h: usize, a: [f32; 2], b: [f32; 2]) -> Vec<u8> {
    let mut m = vec![0u8; w * h];
    let x0 = a[0].min(b[0]).round().clamp(0.0, w as f32) as usize;
    let x1 = a[0].max(b[0]).round().clamp(0.0, w as f32) as usize;
    let y0 = a[1].min(b[1]).round().clamp(0.0, h as f32) as usize;
    let y1 = a[1].max(b[1]).round().clamp(0.0, h as f32) as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            m[y * w + x] = 255;
        }
    }
    m
}

pub fn ellipse_mask(w: usize, h: usize, a: [f32; 2], b: [f32; 2]) -> Vec<u8> {
    let mut m = vec![0u8; w * h];
    let cx = (a[0] + b[0]) * 0.5;
    let cy = (a[1] + b[1]) * 0.5;
    let rx = ((a[0] - b[0]).abs() * 0.5).max(0.5);
    let ry = ((a[1] - b[1]).abs() * 0.5).max(0.5);
    let r = IRect::new((cx - rx) as i32 - 1, (cy - ry) as i32 - 1, (cx + rx) as i32 + 2, (cy + ry) as i32 + 2).clamp(w, h);
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            let edge = ((1.0 - d) * rx.min(ry)).clamp(0.0, 1.0);
            m[y as usize * w + x as usize] = (edge * 255.0) as u8;
        }
    }
    m
}

pub fn polygon_mask(w: usize, h: usize, pts: &[[f32; 2]]) -> Vec<u8> {
    let mut m = vec![0u8; w * h];
    if pts.len() < 3 {
        return m;
    }
    for y in 0..h {
        let fy = y as f32 + 0.5;
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            if (a[1] <= fy && b[1] > fy) || (b[1] <= fy && a[1] > fy) {
                let t = (fy - a[1]) / (b[1] - a[1]);
                xs.push(a[0] + t * (b[0] - a[0]));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks(2) {
            if pair.len() < 2 {
                break;
            }
            let x0 = pair[0].round().clamp(0.0, w as f32) as usize;
            let x1 = pair[1].round().clamp(0.0, w as f32) as usize;
            for x in x0..x1 {
                m[y * w + x] = 255;
            }
        }
    }
    m
}

pub fn feather_mask(m: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    let mut f: Vec<f32> = m.iter().map(|v| *v as f32).collect();
    for _ in 0..3 {
        box_blur_channel(&mut f, w, h, radius);
    }
    for (o, v) in m.iter_mut().zip(f.iter()) {
        *o = v.round().clamp(0.0, 255.0) as u8;
    }
}

pub fn box_blur_channel(f: &mut [f32], w: usize, h: usize, r: usize) {
    let mut tmp = vec![0.0f32; f.len()];
    let r = r as i64;
    let norm = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = y * w;
        let mut acc = 0.0;
        for k in -r..=r {
            acc += f[row + k.clamp(0, w as i64 - 1) as usize];
        }
        for x in 0..w {
            tmp[row + x] = acc * norm;
            let add = (x as i64 + r + 1).clamp(0, w as i64 - 1) as usize;
            let sub = (x as i64 - r).clamp(0, w as i64 - 1) as usize;
            acc += f[row + add] - f[row + sub];
        }
    }
    for x in 0..w {
        let mut acc = 0.0;
        for k in -r..=r {
            acc += tmp[k.clamp(0, h as i64 - 1) as usize * w + x];
        }
        for y in 0..h {
            f[y * w + x] = acc * norm;
            let add = (y as i64 + r + 1).clamp(0, h as i64 - 1) as usize;
            let sub = (y as i64 - r).clamp(0, h as i64 - 1) as usize;
            acc += tmp[add * w + x] - tmp[sub * w + x];
        }
    }
}

/// Linear or radial gradient from fg to bg (or transparent) over the active layer.
pub fn gradient(doc: &mut Document, a: [f32; 2], b: [f32; 2], c0: [f32; 3], c1: Option<[f32; 3]>, radial: bool, opacity: f32) {
    let idx = doc.active;
    let before = doc.layers[idx].pixels.clone();
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = (dx * dx + dy * dy).max(1.0);
    let w = doc.w;
    let alpha_lock = doc.layers[idx].alpha_lock;
    let selection = doc.selection.as_ref();
    let pixels = std::sync::Arc::make_mut(&mut doc.layers[idx].pixels);
    for y in 0..doc.h {
        for x in 0..w {
            let i = y * w + x;
            let s = sel_val(selection, i);
            if s <= 0.0 {
                continue;
            }
            let (px, py) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
            let t = if radial {
                ((px * px + py * py) / len2).sqrt()
            } else {
                (px * dx + py * dy) / len2
            }
            .clamp(0.0, 1.0);
            let (col, al) = match c1 {
                Some(c1) => ([c0[0] + (c1[0] - c0[0]) * t, c0[1] + (c1[1] - c0[1]) * t, c0[2] + (c1[2] - c0[2]) * t], 1.0),
                None => (c0, 1.0 - t),
            };
            let p = &mut pixels[i * 4..i * 4 + 4];
            let keep = p[3];
            over(p, col, al * s * opacity);
            if alpha_lock {
                p[3] = keep;
            }
        }
    }
    doc.mark_dirty(IRect::full(doc.w, doc.h));
    doc.push_pixels(idx, IRect::full(doc.w, doc.h), &before, "Gradient");
}

/// Bilinear sample of straight RGBA buffer (premultiplied interpolation).
pub fn sample_bilinear(src: &[u8], w: usize, h: usize, x: f32, y: f32) -> [u8; 4] {
    let x = x - 0.5;
    let y = y - 0.5;
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let mut acc = [0.0f32; 4];
    for (ox, oy, wgt) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let xi = x0 as i64 + ox;
        let yi = y0 as i64 + oy;
        if xi < 0 || yi < 0 || xi >= w as i64 || yi >= h as i64 || wgt <= 0.0 {
            continue;
        }
        let i = (yi as usize * w + xi as usize) * 4;
        let a = src[i + 3] as f32 / 255.0 * wgt;
        acc[0] += src[i] as f32 * a;
        acc[1] += src[i + 1] as f32 * a;
        acc[2] += src[i + 2] as f32 * a;
        acc[3] += a;
    }
    if acc[3] <= 0.0 {
        return [0, 0, 0, 0];
    }
    [
        (acc[0] / acc[3]).round().clamp(0.0, 255.0) as u8,
        (acc[1] / acc[3]).round().clamp(0.0, 255.0) as u8,
        (acc[2] / acc[3]).round().clamp(0.0, 255.0) as u8,
        (acc[3] * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

#[derive(Clone, Copy, PartialEq)]
pub struct XForm {
    pub dx: f32,
    pub dy: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotate_deg: f32,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Default for XForm {
    fn default() -> Self {
        XForm { dx: 0.0, dy: 0.0, scale_x: 1.0, scale_y: 1.0, rotate_deg: 0.0, flip_x: false, flip_y: false }
    }
}

/// Transform (lifted) content around `center`. `base` is what stays behind,
/// `lifted` is what moves. Returns resulting layer pixels.
pub fn apply_xform(base: &[u8], lifted: &[u8], w: usize, h: usize, center: [f32; 2], t: &XForm, smooth: bool) -> Vec<u8> {
    let mut out = base.to_vec();
    let (s, c) = t.rotate_deg.to_radians().sin_cos();
    let sx = if t.flip_x { -t.scale_x } else { t.scale_x };
    let sy = if t.flip_y { -t.scale_y } else { t.scale_y };
    let identity = t.rotate_deg == 0.0 && sx == 1.0 && sy == 1.0;
    for y in 0..h {
        for x in 0..w {
            // inverse map: out pixel -> source pixel
            let px = x as f32 + 0.5 - center[0] - t.dx;
            let py = y as f32 + 0.5 - center[1] - t.dy;
            let rx = px * c + py * s;
            let ry = -px * s + py * c;
            let ux = rx / sx + center[0];
            let uy = ry / sy + center[1];
            let p = if identity || !smooth {
                let xi = ux.floor() as i64;
                let yi = uy.floor() as i64;
                if xi < 0 || yi < 0 || xi >= w as i64 || yi >= h as i64 {
                    continue;
                }
                let i = (yi as usize * w + xi as usize) * 4;
                [lifted[i], lifted[i + 1], lifted[i + 2], lifted[i + 3]]
            } else {
                sample_bilinear(lifted, w, h, ux, uy)
            };
            if p[3] == 0 {
                continue;
            }
            let o = (y * w + x) * 4;
            over(&mut out[o..o + 4], [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0], p[3] as f32 / 255.0);
        }
    }
    out
}

/// Transform a selection mask the same way.
pub fn xform_mask(mask: &[u8], w: usize, h: usize, center: [f32; 2], t: &XForm) -> Vec<u8> {
    let rgba: Vec<u8> = mask.iter().flat_map(|m| [255, 255, 255, *m]).collect();
    let empty = vec![0u8; w * h * 4];
    let out = apply_xform(&empty, &rgba, w, h, center, t, true);
    out.chunks(4).map(|p| p[3]).collect()
}

// ------------------------------------------------------------ canvas ops

pub fn flip_buf(buf: &[u8], w: usize, h: usize, bpp: usize, horizontal: bool) -> Vec<u8> {
    let mut out = vec![0u8; buf.len()];
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = if horizontal { (w - 1 - x, y) } else { (x, h - 1 - y) };
            let d = (y * w + x) * bpp;
            let s = (sy * w + sx) * bpp;
            out[d..d + bpp].copy_from_slice(&buf[s..s + bpp]);
        }
    }
    out
}

pub fn rotate90_buf(buf: &[u8], w: usize, h: usize, bpp: usize, cw: bool) -> Vec<u8> {
    let mut out = vec![0u8; buf.len()];
    // new size: h x w
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = if cw { (h - 1 - y, x) } else { (y, w - 1 - x) };
            let d = (ny * h + nx) * bpp;
            let s = (y * w + x) * bpp;
            out[d..d + bpp].copy_from_slice(&buf[s..s + bpp]);
        }
    }
    out
}

pub fn resize_canvas_buf(buf: &[u8], w: usize, h: usize, nw: usize, nh: usize, ox: i64, oy: i64, bpp: usize) -> Vec<u8> {
    let mut out = vec![0u8; nw * nh * bpp];
    for y in 0..nh {
        let sy = y as i64 - oy;
        if sy < 0 || sy >= h as i64 {
            continue;
        }
        for x in 0..nw {
            let sx = x as i64 - ox;
            if sx < 0 || sx >= w as i64 {
                continue;
            }
            let d = (y * nw + x) * bpp;
            let s = (sy as usize * w + sx as usize) * bpp;
            out[d..d + bpp].copy_from_slice(&buf[s..s + bpp]);
        }
    }
    out
}

pub fn scale_buf(buf: &[u8], w: usize, h: usize, nw: usize, nh: usize) -> Vec<u8> {
    let mut out = vec![0u8; nw * nh * 4];
    let fx = w as f32 / nw as f32;
    let fy = h as f32 / nh as f32;
    // box-filter when shrinking a lot, bilinear otherwise
    for y in 0..nh {
        for x in 0..nw {
            let p = if fx > 1.5 || fy > 1.5 {
                let x0 = (x as f32 * fx) as usize;
                let y0 = (y as f32 * fy) as usize;
                let x1 = (((x + 1) as f32 * fx) as usize).clamp(x0 + 1, w);
                let y1 = (((y + 1) as f32 * fy) as usize).clamp(y0 + 1, h);
                let mut acc = [0.0f32; 4];
                let mut n = 0.0;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let i = (yy * w + xx) * 4;
                        let a = buf[i + 3] as f32;
                        acc[0] += buf[i] as f32 * a;
                        acc[1] += buf[i + 1] as f32 * a;
                        acc[2] += buf[i + 2] as f32 * a;
                        acc[3] += a;
                        n += 1.0;
                    }
                }
                if acc[3] > 0.0 {
                    [(acc[0] / acc[3]) as u8, (acc[1] / acc[3]) as u8, (acc[2] / acc[3]) as u8, (acc[3] / n) as u8]
                } else {
                    [0, 0, 0, 0]
                }
            } else {
                sample_bilinear(buf, w, h, (x as f32 + 0.5) * fx, (y as f32 + 0.5) * fy)
            };
            let o = (y * nw + x) * 4;
            out[o..o + 4].copy_from_slice(&p);
        }
    }
    out
}
