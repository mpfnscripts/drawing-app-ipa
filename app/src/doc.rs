//! Document model: layers, blending, compositing, selection mask and undo history.

use egui::Color32;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    Add,
    Subtract,
    Difference,
    SoftLight,
    HardLight,
}

impl BlendMode {
    pub const ALL: [BlendMode; 13] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::ColorDodge,
        BlendMode::ColorBurn,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Difference,
        BlendMode::SoftLight,
        BlendMode::HardLight,
    ];
    pub fn name(self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal",
            BlendMode::Multiply => "Multiply",
            BlendMode::Screen => "Screen",
            BlendMode::Overlay => "Overlay",
            BlendMode::Darken => "Darken",
            BlendMode::Lighten => "Lighten",
            BlendMode::ColorDodge => "Color Dodge",
            BlendMode::ColorBurn => "Color Burn",
            BlendMode::Add => "Add",
            BlendMode::Subtract => "Subtract",
            BlendMode::Difference => "Difference",
            BlendMode::SoftLight => "Soft Light",
            BlendMode::HardLight => "Hard Light",
        }
    }
    pub fn to_u8(self) -> u8 {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0) as u8
    }
    pub fn from_u8(v: u8) -> Self {
        *Self::ALL.get(v as usize).unwrap_or(&BlendMode::Normal)
    }
    #[inline]
    fn apply(self, b: f32, s: f32) -> f32 {
        match self {
            BlendMode::Normal => s,
            BlendMode::Multiply => b * s,
            BlendMode::Screen => b + s - b * s,
            BlendMode::Overlay => hard_light(s, b),
            BlendMode::Darken => b.min(s),
            BlendMode::Lighten => b.max(s),
            BlendMode::ColorDodge => {
                if b <= 0.0 {
                    0.0
                } else if s >= 1.0 {
                    1.0
                } else {
                    (b / (1.0 - s)).min(1.0)
                }
            }
            BlendMode::ColorBurn => {
                if b >= 1.0 {
                    1.0
                } else if s <= 0.0 {
                    0.0
                } else {
                    1.0 - ((1.0 - b) / s).min(1.0)
                }
            }
            BlendMode::Add => (b + s).min(1.0),
            BlendMode::Subtract => (b - s).max(0.0),
            BlendMode::Difference => (b - s).abs(),
            BlendMode::SoftLight => {
                if s <= 0.5 {
                    b - (1.0 - 2.0 * s) * b * (1.0 - b)
                } else {
                    let d = if b <= 0.25 {
                        ((16.0 * b - 12.0) * b + 4.0) * b
                    } else {
                        b.sqrt()
                    };
                    b + (2.0 * s - 1.0) * (d - b)
                }
            }
            BlendMode::HardLight => hard_light(b, s),
        }
    }
}

#[inline]
fn hard_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        b * 2.0 * s
    } else {
        let s2 = 2.0 * s - 1.0;
        b + s2 - b * s2
    }
}

#[derive(Clone)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    /// Straight (non-premultiplied) RGBA, row-major.
    pub pixels: Arc<Vec<u8>>,
    pub visible: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    pub alpha_lock: bool,
    pub locked: bool,
    pub clip: bool,
    pub version: u64,
}

impl Layer {
    pub fn px_mut(&mut self) -> &mut Vec<u8> {
        Arc::make_mut(&mut self.pixels)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        IRect { x0, y0, x1, y1 }
    }
    pub fn empty() -> Self {
        IRect { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN }
    }
    pub fn full(w: usize, h: usize) -> Self {
        IRect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }
    }
    pub fn around(x: f32, y: f32, r: f32) -> Self {
        IRect {
            x0: (x - r).floor() as i32 - 1,
            y0: (y - r).floor() as i32 - 1,
            x1: (x + r).ceil() as i32 + 2,
            y1: (y + r).ceil() as i32 + 2,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn union(&self, o: &IRect) -> IRect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        IRect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
    pub fn clamp(&self, w: usize, h: usize) -> IRect {
        IRect {
            x0: self.x0.clamp(0, w as i32),
            y0: self.y0.clamp(0, h as i32),
            x1: self.x1.clamp(0, w as i32),
            y1: self.y1.clamp(0, h as i32),
        }
    }
    pub fn width(&self) -> usize {
        (self.x1 - self.x0).max(0) as usize
    }
    pub fn height(&self) -> usize {
        (self.y1 - self.y0).max(0) as usize
    }
}

#[derive(Clone)]
pub struct DocSnap {
    pub w: usize,
    pub h: usize,
    pub layers: Vec<Layer>,
    pub active: usize,
    pub selection: Option<Vec<u8>>,
    pub bg_color: [u8; 3],
    pub bg_visible: bool,
}

pub enum Undo {
    Pixels { layer_id: u64, rect: IRect, before: Vec<u8>, after: Vec<u8>, label: String },
    Doc { before: Box<DocSnap>, after: Box<DocSnap>, label: String },
    Selection { before: Option<Vec<u8>>, after: Option<Vec<u8>> },
}

impl Undo {
    fn bytes(&self) -> usize {
        match self {
            Undo::Pixels { before, after, .. } => before.len() + after.len(),
            Undo::Doc { before, after, .. } => before.w * before.h * 4 + after.w * after.h * 4,
            Undo::Selection { before, after } => {
                before.as_ref().map_or(0, |v| v.len()) + after.as_ref().map_or(0, |v| v.len())
            }
        }
    }
    pub fn label(&self) -> &str {
        match self {
            Undo::Pixels { label, .. } => label,
            Undo::Doc { label, .. } => label,
            Undo::Selection { .. } => "Selection",
        }
    }
}

#[derive(Clone, Copy)]
pub struct AnimView {
    pub current: usize,
    pub onion: usize,
    pub onion_opacity: f32,
    pub playing: bool,
}

pub struct Document {
    pub w: usize,
    pub h: usize,
    pub layers: Vec<Layer>,
    pub active: usize,
    pub bg_color: [u8; 3],
    pub bg_visible: bool,
    pub selection: Option<Vec<u8>>,
    pub selection_version: u64,
    pub undo: Vec<Undo>,
    pub redo: Vec<Undo>,
    pub dirty: IRect,
    pub structure_version: u64,
    pub modified: bool,
    next_id: u64,
}

const UNDO_BUDGET: usize = 1_200_000_000;
const UNDO_MAX: usize = 80;

impl Document {
    pub fn new(w: usize, h: usize) -> Self {
        let mut d = Document {
            w,
            h,
            layers: Vec::new(),
            active: 0,
            bg_color: [255, 255, 255],
            bg_visible: true,
            selection: None,
            selection_version: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: IRect::full(w, h),
            structure_version: 1,
            modified: false,
            next_id: 1,
        };
        let l = d.make_layer("Layer 1");
        d.layers.push(l);
        d
    }

    pub fn make_layer(&mut self, name: &str) -> Layer {
        let id = self.next_id;
        self.next_id += 1;
        Layer {
            id,
            name: name.to_string(),
            pixels: Arc::new(vec![0; self.w * self.h * 4]),
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            alpha_lock: false,
            locked: false,
            clip: false,
            version: 1,
        }
    }

    pub fn fresh_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn ensure_ids(&mut self) {
        let max = self.layers.iter().map(|l| l.id).max().unwrap_or(0);
        if self.next_id <= max {
            self.next_id = max + 1;
        }
    }

    pub fn mark_all_dirty(&mut self) {
        self.dirty = IRect::full(self.w, self.h);
        self.structure_version += 1;
    }

    pub fn mark_dirty(&mut self, r: IRect) {
        self.dirty = self.dirty.union(&r.clamp(self.w, self.h));
    }

    pub fn active_layer(&self) -> &Layer {
        &self.layers[self.active]
    }
    pub fn active_layer_mut(&mut self) -> &mut Layer {
        &mut self.layers[self.active]
    }

    pub fn layer_index(&self, id: u64) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    // ---------------------------------------------------------------- undo
    pub fn snapshot(&self) -> DocSnap {
        DocSnap {
            w: self.w,
            h: self.h,
            layers: self.layers.clone(),
            active: self.active,
            selection: self.selection.clone(),
            bg_color: self.bg_color,
            bg_visible: self.bg_visible,
        }
    }

    fn restore(&mut self, s: &DocSnap) {
        self.w = s.w;
        self.h = s.h;
        self.layers = s.layers.clone();
        self.active = s.active.min(self.layers.len().saturating_sub(1));
        self.selection = s.selection.clone();
        self.bg_color = s.bg_color;
        self.bg_visible = s.bg_visible;
        for l in &mut self.layers {
            l.version += 1;
        }
        self.selection_version += 1;
        self.mark_all_dirty();
    }

    fn push_undo(&mut self, u: Undo) {
        self.undo.push(u);
        self.redo.clear();
        self.modified = true;
        let mut total: usize = self.undo.iter().map(|u| u.bytes()).sum();
        while (self.undo.len() > UNDO_MAX || total > UNDO_BUDGET) && self.undo.len() > 1 {
            total -= self.undo[0].bytes();
            self.undo.remove(0);
        }
    }

    pub fn push_doc_change(&mut self, before: DocSnap, label: &str) {
        let after = self.snapshot();
        self.push_undo(Undo::Doc { before: Box::new(before), after: Box::new(after), label: label.into() });
        self.mark_all_dirty();
    }

    /// Record a pixel change of layer `idx`. `before` is the full layer buffer before the change.
    pub fn push_pixels(&mut self, idx: usize, rect: IRect, before: &[u8], label: &str) {
        let rect = rect.clamp(self.w, self.h);
        if rect.is_empty() {
            return;
        }
        let b = crop(before, self.w, rect);
        let a = crop(&self.layers[idx].pixels, self.w, rect);
        let id = self.layers[idx].id;
        self.layers[idx].version += 1;
        self.push_undo(Undo::Pixels { layer_id: id, rect, before: b, after: a, label: label.into() });
    }

    pub fn set_selection(&mut self, sel: Option<Vec<u8>>) {
        let before = self.selection.take();
        self.selection = sel;
        self.selection_version += 1;
        self.push_undo(Undo::Selection { before, after: self.selection.clone() });
    }

    pub fn undo(&mut self) -> Option<String> {
        let u = self.undo.pop()?;
        let label = u.label().to_string();
        match &u {
            Undo::Pixels { layer_id, rect, before, .. } => {
                if let Some(i) = self.layer_index(*layer_id) {
                    let w = self.w;
                    paste(self.layers[i].px_mut(), w, *rect, before);
                    self.layers[i].version += 1;
                    self.mark_dirty(*rect);
                }
            }
            Undo::Doc { before, .. } => {
                let b = before.clone();
                self.restore(&b);
            }
            Undo::Selection { before, .. } => {
                self.selection = before.clone();
                self.selection_version += 1;
            }
        }
        self.redo.push(u);
        self.modified = true;
        Some(label)
    }

    pub fn redo(&mut self) -> Option<String> {
        let u = self.redo.pop()?;
        let label = u.label().to_string();
        match &u {
            Undo::Pixels { layer_id, rect, after, .. } => {
                if let Some(i) = self.layer_index(*layer_id) {
                    let w = self.w;
                    paste(self.layers[i].px_mut(), w, *rect, after);
                    self.layers[i].version += 1;
                    self.mark_dirty(*rect);
                }
            }
            Undo::Doc { after, .. } => {
                let a = after.clone();
                self.restore(&a);
            }
            Undo::Selection { after, .. } => {
                self.selection = after.clone();
                self.selection_version += 1;
            }
        }
        self.undo.push(u);
        self.modified = true;
        Some(label)
    }

    // ---------------------------------------------------------- compositing
    /// Composite the document into `out` (premultiplied Color32) inside rect `r`.
    pub fn composite(&self, out: &mut [Color32], r: IRect, anim: Option<AnimView>, with_bg: bool) {
        let r = r.clamp(self.w, self.h);
        if r.is_empty() {
            return;
        }
        // Per-layer effective opacity and tint.
        let n = self.layers.len();
        let mut ops: Vec<f32> = vec![0.0; n];
        let mut tints: Vec<Option<[f32; 3]>> = vec![None; n];
        for (i, l) in self.layers.iter().enumerate() {
            let base = if l.visible { l.opacity } else { 0.0 };
            match anim {
                None => ops[i] = base,
                Some(a) => {
                    if i == a.current {
                        ops[i] = base;
                    } else if !a.playing && a.onion > 0 {
                        let d = (i as i64 - a.current as i64).unsigned_abs() as usize;
                        if d <= a.onion {
                            let fall = 1.0 - (d as f32 - 1.0) / a.onion as f32;
                            ops[i] = base * a.onion_opacity * fall.max(0.15);
                            tints[i] = Some(if i < a.current { [0.9, 0.2, 0.25] } else { [0.2, 0.75, 0.3] });
                        }
                    }
                }
            }
        }
        let bg = [
            self.bg_color[0] as f32 / 255.0,
            self.bg_color[1] as f32 / 255.0,
            self.bg_color[2] as f32 / 255.0,
        ];
        let show_bg = with_bg && self.bg_visible;
        for y in r.y0..r.y1 {
            let row = y as usize * self.w;
            for x in r.x0..r.x1 {
                let idx = row + x as usize;
                let (mut cr, mut cg, mut cb, mut ca) =
                    if show_bg { (bg[0], bg[1], bg[2], 1.0f32) } else { (0.0, 0.0, 0.0, 0.0f32) };
                let mut base_alpha = 1.0f32;
                for i in 0..n {
                    let l = &self.layers[i];
                    let p = &l.pixels[idx * 4..idx * 4 + 4];
                    let la = p[3] as f32 / 255.0;
                    if !l.clip {
                        base_alpha = if ops[i] > 0.0 { la } else { 0.0 };
                    }
                    let mut sa = la * ops[i];
                    if l.clip {
                        sa *= base_alpha;
                    }
                    if sa <= 0.0 {
                        continue;
                    }
                    let (mut sr, mut sg, mut sb) =
                        (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
                    if let Some(t) = tints[i] {
                        sr = sr * 0.4 + t[0] * 0.6;
                        sg = sg * 0.4 + t[1] * 0.6;
                        sb = sb * 0.4 + t[2] * 0.6;
                    }
                    let (mr, mg, mb) = if l.blend == BlendMode::Normal || ca <= 0.0 {
                        (sr, sg, sb)
                    } else {
                        let m = l.blend;
                        (
                            (1.0 - ca) * sr + ca * m.apply(cr, sr),
                            (1.0 - ca) * sg + ca * m.apply(cg, sg),
                            (1.0 - ca) * sb + ca * m.apply(cb, sb),
                        )
                    };
                    let ao = sa + ca * (1.0 - sa);
                    if ao > 0.0 {
                        let k = ca * (1.0 - sa);
                        cr = (sa * mr + k * cr) / ao;
                        cg = (sa * mg + k * cg) / ao;
                        cb = (sa * mb + k * cb) / ao;
                    }
                    ca = ao;
                }
                let a = (ca * 255.0 + 0.5) as u8;
                out[idx] = Color32::from_rgba_premultiplied(
                    (cr * ca * 255.0 + 0.5) as u8,
                    (cg * ca * 255.0 + 0.5) as u8,
                    (cb * ca * 255.0 + 0.5) as u8,
                    a,
                );
            }
        }
    }

    /// Flatten to straight RGBA bytes (used for export).
    pub fn flatten_rgba(&self, with_bg: bool, anim: Option<AnimView>) -> Vec<u8> {
        let mut buf = vec![Color32::TRANSPARENT; self.w * self.h];
        self.composite(&mut buf, IRect::full(self.w, self.h), anim, with_bg);
        let mut out = Vec::with_capacity(self.w * self.h * 4);
        for c in buf {
            let a = c.a();
            if a == 0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let un = |v: u8| ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
                out.extend_from_slice(&[un(c.r()), un(c.g()), un(c.b()), a]);
            }
        }
        out
    }

    pub fn sel_at(&self, idx: usize) -> f32 {
        match &self.selection {
            Some(s) => s[idx] as f32 / 255.0,
            None => 1.0,
        }
    }

    pub fn selection_bounds(&self) -> Option<IRect> {
        let s = self.selection.as_ref()?;
        let mut r = IRect::empty();
        for y in 0..self.h {
            for x in 0..self.w {
                if s[y * self.w + x] > 0 {
                    r.x0 = r.x0.min(x as i32);
                    r.y0 = r.y0.min(y as i32);
                    r.x1 = r.x1.max(x as i32 + 1);
                    r.y1 = r.y1.max(y as i32 + 1);
                }
            }
        }
        if r.is_empty() {
            None
        } else {
            Some(r)
        }
    }
}

pub fn crop(buf: &[u8], w: usize, r: IRect) -> Vec<u8> {
    let mut out = Vec::with_capacity(r.width() * r.height() * 4);
    for y in r.y0..r.y1 {
        let s = (y as usize * w + r.x0 as usize) * 4;
        out.extend_from_slice(&buf[s..s + r.width() * 4]);
    }
    out
}

pub fn paste(buf: &mut [u8], w: usize, r: IRect, data: &[u8]) {
    let rw = r.width() * 4;
    for (i, y) in (r.y0..r.y1).enumerate() {
        let s = (y as usize * w + r.x0 as usize) * 4;
        buf[s..s + rw].copy_from_slice(&data[i * rw..(i + 1) * rw]);
    }
}

/// Straight-alpha "over": paint (r,g,b) with alpha `a` (0..1) onto dst pixel.
#[inline]
pub fn over(dst: &mut [u8], c: [f32; 3], a: f32) {
    let da = dst[3] as f32 / 255.0;
    let oa = a + da * (1.0 - a);
    if oa <= 0.0 {
        dst.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    let k = da * (1.0 - a);
    for ch in 0..3 {
        let v = (c[ch] * a + dst[ch] as f32 / 255.0 * k) / oa;
        dst[ch] = (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
    dst[3] = (oa * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
}

/// Mix two straight-alpha pixels (premultiplied interpolation), t in 0..1.
#[inline]
pub fn mix_px(a: &[u8], b: &[u8], t: f32) -> [u8; 4] {
    let aa = a[3] as f32 / 255.0;
    let ba = b[3] as f32 / 255.0;
    let oa = aa * (1.0 - t) + ba * t;
    if oa <= 0.0 {
        return [a[0], a[1], a[2], 0];
    }
    let mut out = [0u8; 4];
    for ch in 0..3 {
        let v = (a[ch] as f32 * aa * (1.0 - t) + b[ch] as f32 * ba * t) / oa;
        out[ch] = v.round().clamp(0.0, 255.0) as u8;
    }
    out[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
    out
}
