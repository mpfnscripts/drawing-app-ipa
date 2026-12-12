//! Dab-based brush engine with stroke buffers (wash mode), grain, scatter,
//! taper, pressure/speed dynamics, symmetry, eraser and smudge.

use crate::doc::{Document, IRect};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrushShape {
    Round,
    Spray,
    Flat,
}

#[derive(Clone, Debug)]
pub struct Brush {
    pub name: String,
    pub category: &'static str,
    pub shape: BrushShape,
    /// Diameter in canvas pixels.
    pub size: f32,
    pub opacity: f32,
    pub flow: f32,
    pub hardness: f32,
    /// Spacing as fraction of diameter.
    pub spacing: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub scatter: f32,
    pub size_jitter: f32,
    pub roundness: f32,
    pub angle: f32,
    pub taper: f32,
    pub pressure_size: f32,
    pub pressure_opacity: f32,
    pub stabilize: f32,
    /// Smudge: how much paint is carried (0 = picks up everything, 1 = keeps color)
    pub smudge_strength: f32,
}

impl Brush {
    fn base(name: &str, category: &'static str) -> Brush {
        Brush {
            name: name.into(),
            category,
            shape: BrushShape::Round,
            size: 12.0,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.8,
            spacing: 0.08,
            grain: 0.0,
            grain_scale: 1.0,
            scatter: 0.0,
            size_jitter: 0.0,
            roundness: 1.0,
            angle: 0.0,
            taper: 0.0,
            pressure_size: 0.6,
            pressure_opacity: 0.0,
            stabilize: 0.2,
            smudge_strength: 0.6,
        }
    }

    pub fn library() -> Vec<Brush> {
        let mut v = Vec::new();
        let mut b = Brush::base("Pencil (HB)", "Sketching");
        b.size = 4.0;
        b.hardness = 0.95;
        b.grain = 0.65;
        b.grain_scale = 1.0;
        b.opacity = 0.85;
        b.pressure_opacity = 0.6;
        b.stabilize = 0.05;
        v.push(b);

        let mut b = Brush::base("Soft Pencil (6B)", "Sketching");
        b.size = 9.0;
        b.hardness = 0.6;
        b.grain = 0.75;
        b.grain_scale = 1.5;
        b.opacity = 0.7;
        b.flow = 0.6;
        b.pressure_opacity = 0.7;
        v.push(b);

        let mut b = Brush::base("Ink Pen", "Inking");
        b.size = 8.0;
        b.hardness = 0.98;
        b.taper = 40.0;
        b.pressure_size = 0.9;
        b.stabilize = 0.45;
        v.push(b);

        let mut b = Brush::base("Technical Pen", "Inking");
        b.size = 5.0;
        b.hardness = 1.0;
        b.pressure_size = 0.0;
        b.stabilize = 0.35;
        v.push(b);

        let mut b = Brush::base("Calligraphy", "Inking");
        b.shape = BrushShape::Flat;
        b.size = 18.0;
        b.hardness = 0.98;
        b.roundness = 0.25;
        b.angle = 45.0;
        b.spacing = 0.04;
        b.stabilize = 0.3;
        v.push(b);

        let mut b = Brush::base("Soft Airbrush", "Airbrushing");
        b.size = 90.0;
        b.hardness = 0.0;
        b.flow = 0.08;
        b.opacity = 1.0;
        b.pressure_size = 0.0;
        b.pressure_opacity = 0.8;
        b.stabilize = 0.0;
        v.push(b);

        let mut b = Brush::base("Hard Airbrush", "Airbrushing");
        b.size = 40.0;
        b.hardness = 0.85;
        b.flow = 0.2;
        b.pressure_size = 0.0;
        b.pressure_opacity = 0.8;
        b.stabilize = 0.0;
        v.push(b);

        let mut b = Brush::base("Spray Paint", "Airbrushing");
        b.shape = BrushShape::Spray;
        b.size = 70.0;
        b.flow = 0.5;
        b.spacing = 0.15;
        b.pressure_size = 0.0;
        b.stabilize = 0.0;
        v.push(b);

        let mut b = Brush::base("Marker", "Painting");
        b.size = 24.0;
        b.hardness = 0.7;
        b.opacity = 0.55;
        b.roundness = 0.6;
        b.angle = 30.0;
        b.pressure_size = 0.1;
        v.push(b);

        let mut b = Brush::base("Gouache", "Painting");
        b.size = 36.0;
        b.hardness = 0.75;
        b.grain = 0.3;
        b.grain_scale = 3.0;
        b.flow = 0.7;
        b.pressure_size = 0.5;
        b.pressure_opacity = 0.3;
        v.push(b);

        let mut b = Brush::base("Watercolor Wash", "Painting");
        b.size = 60.0;
        b.hardness = 0.25;
        b.grain = 0.45;
        b.grain_scale = 4.0;
        b.opacity = 0.4;
        b.flow = 0.35;
        b.pressure_opacity = 0.5;
        v.push(b);

        let mut b = Brush::base("Oil Bristle", "Painting");
        b.shape = BrushShape::Flat;
        b.size = 40.0;
        b.hardness = 0.6;
        b.grain = 0.5;
        b.grain_scale = 0.6;
        b.roundness = 0.45;
        b.angle = 70.0;
        b.flow = 0.8;
        v.push(b);

        let mut b = Brush::base("Chalk", "Texture");
        b.size = 26.0;
        b.hardness = 0.7;
        b.grain = 0.85;
        b.grain_scale = 2.0;
        b.scatter = 0.05;
        b.pressure_opacity = 0.5;
        v.push(b);

        let mut b = Brush::base("Charcoal", "Texture");
        b.size = 20.0;
        b.hardness = 0.5;
        b.grain = 0.9;
        b.grain_scale = 1.2;
        b.size_jitter = 0.2;
        b.opacity = 0.9;
        b.pressure_opacity = 0.7;
        v.push(b);

        let mut b = Brush::base("Stipple", "Texture");
        b.size = 30.0;
        b.hardness = 0.9;
        b.spacing = 0.6;
        b.scatter = 0.8;
        b.size_jitter = 0.7;
        b.pressure_size = 0.0;
        b.stabilize = 0.0;
        v.push(b);

        let mut b = Brush::base("Pixel Pen", "Utility");
        b.size = 1.0;
        b.hardness = 1.0;
        b.spacing = 0.05;
        b.pressure_size = 0.0;
        b.stabilize = 0.0;
        v.push(b);

        let mut b = Brush::base("Hard Round", "Utility");
        b.size = 30.0;
        b.hardness = 0.95;
        b.pressure_size = 0.3;
        v.push(b);

        let mut b = Brush::base("Soft Round", "Utility");
        b.size = 50.0;
        b.hardness = 0.15;
        b.flow = 0.5;
        b.pressure_size = 0.3;
        v.push(b);
        v
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeMode {
    Paint,
    Erase,
    Smudge,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Symmetry {
    Off,
    Vertical,
    Horizontal,
    Quadrant,
    Radial,
}

impl Symmetry {
    pub const ALL: [Symmetry; 5] =
        [Symmetry::Off, Symmetry::Vertical, Symmetry::Horizontal, Symmetry::Quadrant, Symmetry::Radial];
    pub fn name(self) -> &'static str {
        match self {
            Symmetry::Off => "Off",
            Symmetry::Vertical => "Vertical",
            Symmetry::Horizontal => "Horizontal",
            Symmetry::Quadrant => "Quadrant",
            Symmetry::Radial => "Radial",
        }
    }
}

#[derive(Clone, Copy)]
pub struct SymmetrySettings {
    pub mode: Symmetry,
    pub center: [f32; 2],
    pub radial_count: usize,
}

pub struct Stroke {
    pub layer: usize,
    pub mode: StrokeMode,
    pub brush: Brush,
    pub color: [f32; 3],
    pub sym: SymmetrySettings,
    pub backup: Arc<Vec<u8>>,
    pub mask: Vec<f32>,
    pub bbox: IRect,
    last: Option<(f32, f32, f32)>,
    carry: f32,
    pub length: f32,
    rng: u32,
    smudge: Vec<[f32; 4]>,
    pub points: Vec<(f32, f32, f32)>,
}

#[inline]
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth value noise, used as paper grain.
#[inline]
fn grain_noise(x: f32, y: f32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = x - xi;
    let fy = y - yi;
    let (xi, yi) = (xi as i32, yi as i32);
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash(xi, yi);
    let b = hash(xi + 1, yi);
    let c = hash(xi, yi + 1);
    let d = hash(xi + 1, yi + 1);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

impl Stroke {
    pub fn new(doc: &Document, mode: StrokeMode, brush: Brush, color: [f32; 3], sym: SymmetrySettings) -> Self {
        let layer = doc.active;
        Stroke {
            layer,
            mode,
            brush,
            color,
            sym,
            backup: doc.layers[layer].pixels.clone(),
            mask: vec![0.0; doc.w * doc.h],
            bbox: IRect::empty(),
            last: None,
            carry: 0.0,
            length: 0.0,
            rng: 0x9E3779B9,
            smudge: Vec::new(),
            points: Vec::new(),
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng & 0xffffff) as f32 / 16777215.0
    }

    /// Restore the layer to the state before the stroke (used by QuickShape).
    pub fn reset(&mut self, doc: &mut Document) {
        let r = self.bbox.clamp(doc.w, doc.h);
        if !r.is_empty() {
            let w = doc.w;
            for y in r.y0..r.y1 {
                let s = (y as usize * w + r.x0 as usize) * 4;
                let e = s + r.width() * 4;
                doc.layers[self.layer].px_mut()[s..e].copy_from_slice(&self.backup[s..e]);
                for m in &mut self.mask[y as usize * w + r.x0 as usize..y as usize * w + r.x1 as usize] {
                    *m = 0.0;
                }
            }
            doc.mark_dirty(r);
        }
        self.last = None;
        self.carry = 0.0;
        self.length = 0.0;
        self.smudge.clear();
    }

    /// Add a point (canvas coords) with pressure 0..1.
    pub fn add_point(&mut self, doc: &mut Document, x: f32, y: f32, p: f32) {
        self.points.push((x, y, p));
        match self.last {
            None => {
                self.dab_sym(doc, x, y, p);
                self.last = Some((x, y, p));
            }
            Some((lx, ly, lp)) => {
                let dx = x - lx;
                let dy = y - ly;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= 0.0 {
                    return;
                }
                let diam = (self.brush.size * self.size_factor(p)).max(1.0);
                let step = (diam * self.brush.spacing).max(0.5);
                let mut t = step - self.carry;
                while t <= dist {
                    let f = t / dist;
                    let px = lx + dx * f;
                    let py = ly + dy * f;
                    let pp = lp + (p - lp) * f;
                    self.length += step;
                    self.dab_sym(doc, px, py, pp);
                    t += step;
                }
                self.carry = dist - (t - step);
                self.last = Some((x, y, p));
            }
        }
    }

    fn size_factor(&self, p: f32) -> f32 {
        let mut f = 1.0 - self.brush.pressure_size * (1.0 - p);
        if self.brush.taper > 0.0 {
            f *= (0.15 + 0.85 * (self.length / self.brush.taper)).min(1.0);
        }
        f.max(0.02)
    }

    fn dab_sym(&mut self, doc: &mut Document, x: f32, y: f32, p: f32) {
        let [cx, cy] = self.sym.center;
        let mut pts: Vec<(f32, f32, f32)> = vec![(x, y, 0.0)];
        match self.sym.mode {
            Symmetry::Off => {}
            Symmetry::Vertical => pts.push((2.0 * cx - x, y, 1.0)),
            Symmetry::Horizontal => pts.push((x, 2.0 * cy - y, 1.0)),
            Symmetry::Quadrant => {
                pts.push((2.0 * cx - x, y, 1.0));
                pts.push((x, 2.0 * cy - y, 1.0));
                pts.push((2.0 * cx - x, 2.0 * cy - y, 0.0));
            }
            Symmetry::Radial => {
                let n = self.sym.radial_count.max(2);
                let (dx, dy) = (x - cx, y - cy);
                for k in 1..n {
                    let a = std::f32::consts::TAU * k as f32 / n as f32;
                    let (s, c) = a.sin_cos();
                    pts.push((cx + dx * c - dy * s, cy + dx * s + dy * c, 0.0));
                }
            }
        }
        for (i, (px, py, _)) in pts.into_iter().enumerate() {
            self.dab(doc, px, py, p, i);
        }
    }

    fn dab(&mut self, doc: &mut Document, x: f32, y: f32, p: f32, sym_index: usize) {
        let b = self.brush.clone();
        let mut diam = (b.size * self.size_factor(p)).max(0.6);
        if b.size_jitter > 0.0 {
            diam *= 1.0 - b.size_jitter * self.rand();
        }
        let (mut x, mut y) = (x, y);
        if b.scatter > 0.0 {
            let a = self.rand() * std::f32::consts::TAU;
            let r = self.rand() * b.scatter * b.size;
            x += a.cos() * r;
            y += a.sin() * r;
        }
        let opacity_p = 1.0 - b.pressure_opacity * (1.0 - p);
        match b.shape {
            BrushShape::Spray => {
                let count = ((diam * diam) / 60.0).clamp(4.0, 120.0) as usize;
                for _ in 0..count {
                    let a = self.rand() * std::f32::consts::TAU;
                    let r = self.rand().sqrt() * diam * 0.5;
                    let dsz = 0.8 + self.rand() * 1.6;
                    self.stamp(doc, x + a.cos() * r, y + a.sin() * r, dsz, 0.9, 1.0, 0.0, b.flow * opacity_p, sym_index);
                }
            }
            _ => {
                let mut angle = b.angle.to_radians();
                if sym_index == 1 {
                    angle = -angle;
                }
                self.stamp(doc, x, y, diam, b.hardness, b.roundness, angle, b.flow * opacity_p, sym_index);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stamp(
        &mut self,
        doc: &mut Document,
        x: f32,
        y: f32,
        diam: f32,
        hardness: f32,
        roundness: f32,
        angle: f32,
        flow: f32,
        sym_index: usize,
    ) {
        let r = diam * 0.5;
        let rect = IRect::around(x, y, r).clamp(doc.w, doc.h);
        if rect.is_empty() {
            return;
        }
        self.bbox = self.bbox.union(&rect);
        doc.mark_dirty(rect);
        let w = doc.w;
        let (sa, ca) = angle.sin_cos();
        let inv_round = 1.0 / roundness.max(0.05);
        let hard = hardness.clamp(0.0, 1.0);
        let grain = self.brush.grain;
        let gscale = 0.25 / self.brush.grain_scale.max(0.1);
        let opacity = self.brush.opacity;
        let alpha_lock = doc.layers[self.layer].alpha_lock;
        let rr = r.max(0.5);
        // smudge: sample color under the dab
        let mut smudge_col = [0.0f32; 4];
        if self.mode == StrokeMode::Smudge {
            let mut acc = [0.0f32; 4];
            let mut n = 0.0;
            let px = &doc.layers[self.layer].pixels;
            let step = ((rect.width().max(rect.height()) / 6).max(1)) as i32;
            let mut yy = rect.y0;
            while yy < rect.y1 {
                let mut xx = rect.x0;
                while xx < rect.x1 {
                    let i = (yy as usize * w + xx as usize) * 4;
                    let a = px[i + 3] as f32 / 255.0;
                    acc[0] += px[i] as f32 / 255.0 * a;
                    acc[1] += px[i + 1] as f32 / 255.0 * a;
                    acc[2] += px[i + 2] as f32 / 255.0 * a;
                    acc[3] += a;
                    n += 1.0;
                    xx += step;
                }
                yy += step;
            }
            if n > 0.0 {
                for v in &mut acc {
                    *v /= n;
                }
            }
            while self.smudge.len() <= sym_index {
                self.smudge.push(acc);
            }
            let keep = self.brush.smudge_strength.clamp(0.0, 0.98);
            let c = &mut self.smudge[sym_index];
            for k in 0..4 {
                c[k] = c[k] * keep + acc[k] * (1.0 - keep);
            }
            smudge_col = *c;
        }
        let selection = doc.selection.as_ref();
        let pixels = Arc::make_mut(&mut doc.layers[self.layer].pixels);
        for py in rect.y0..rect.y1 {
            for px in rect.x0..rect.x1 {
                let dx = px as f32 + 0.5 - x;
                let dy = py as f32 + 0.5 - y;
                let rx = dx * ca + dy * sa;
                let ry = (-dx * sa + dy * ca) * inv_round;
                let d = (rx * rx + ry * ry).sqrt() / rr;
                // antialiased edge for tiny brushes
                let mut cov = if d >= 1.0 {
                    if rr < 1.5 {
                        (1.0 - (d - 1.0) * rr).max(0.0)
                    } else {
                        continue;
                    }
                } else if d <= hard {
                    1.0
                } else {
                    let t = (d - hard) / (1.0 - hard).max(1e-4);
                    let s = 1.0 - t;
                    s * s * (3.0 - 2.0 * s)
                };
                // soft edge antialias
                if hard > 0.9 && rr >= 1.5 {
                    let edge = (1.0 - d) * rr;
                    cov *= edge.clamp(0.0, 1.0);
                }
                if cov <= 0.0 {
                    continue;
                }
                let idx = py as usize * w + px as usize;
                if grain > 0.0 {
                    let g = grain_noise(px as f32 * gscale * 2.0, py as f32 * gscale * 2.0) * 0.6
                        + hash(px, py) * 0.4;
                    cov *= (1.0 - grain + grain * (g * 1.8 - 0.4)).clamp(0.0, 1.0);
                }
                if let Some(s) = selection {
                    cov *= s[idx] as f32 / 255.0;
                    if cov <= 0.0 {
                        continue;
                    }
                }
                let o = idx * 4;
                match self.mode {
                    StrokeMode::Paint | StrokeMode::Erase => {
                        let m = &mut self.mask[idx];
                        *m = (*m + (1.0 - *m) * cov * flow).min(1.0);
                        let a = *m * opacity;
                        let src = &self.backup[o..o + 4];
                        let dst = &mut pixels[o..o + 4];
                        if self.mode == StrokeMode::Erase {
                            dst[0] = src[0];
                            dst[1] = src[1];
                            dst[2] = src[2];
                            dst[3] = (src[3] as f32 * (1.0 - a)).round() as u8;
                        } else {
                            dst.copy_from_slice(src);
                            if alpha_lock {
                                let keep_a = dst[3];
                                crate::doc::over(dst, self.color, a);
                                dst[3] = keep_a;
                            } else {
                                crate::doc::over(dst, self.color, a);
                            }
                        }
                    }
                    StrokeMode::Smudge => {
                        let t = (cov * flow * 0.9).min(1.0);
                        let dst = &mut pixels[o..o + 4];
                        let sa = smudge_col[3];
                        let src = if sa > 0.0 {
                            [
                                (smudge_col[0] / sa * 255.0).clamp(0.0, 255.0) as u8,
                                (smudge_col[1] / sa * 255.0).clamp(0.0, 255.0) as u8,
                                (smudge_col[2] / sa * 255.0).clamp(0.0, 255.0) as u8,
                                (sa * 255.0).clamp(0.0, 255.0) as u8,
                            ]
                        } else {
                            [0, 0, 0, 0]
                        };
                        let mut m = crate::doc::mix_px(dst, &src, t);
                        if alpha_lock {
                            m[3] = dst[3];
                        }
                        dst.copy_from_slice(&m);
                    }
                }
            }
        }
    }

    /// Finish the stroke and record undo.
    pub fn finish(self, doc: &mut Document) {
        let r = self.bbox.clamp(doc.w, doc.h);
        if r.is_empty() {
            return;
        }
        let label = match self.mode {
            StrokeMode::Paint => "Brush stroke",
            StrokeMode::Erase => "Erase",
            StrokeMode::Smudge => "Smudge",
        };
        doc.push_pixels(self.layer, r, &self.backup, label);
    }
}
