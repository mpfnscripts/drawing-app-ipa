//! Application state, canvas view and input handling.

use crate::brush::{Brush, Stroke as BStroke, StrokeMode, Symmetry, SymmetrySettings};
use crate::doc::{AnimView, Document, IRect};
use crate::filters::Filter;
use crate::tools::{self, SelOp, XForm};
use egui::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Brush,
    Smudge,
    Eraser,
    Fill,
    Eyedropper,
    SelectRect,
    SelectEllipse,
    SelectLasso,
    SelectWand,
    Move,
    Line,
    Rect,
    Ellipse,
    Gradient,
    Text,
    Pan,
}

impl Tool {
    pub const ALL: [Tool; 16] = [
        Tool::Brush,
        Tool::Smudge,
        Tool::Eraser,
        Tool::Fill,
        Tool::Eyedropper,
        Tool::Gradient,
        Tool::SelectRect,
        Tool::SelectEllipse,
        Tool::SelectLasso,
        Tool::SelectWand,
        Tool::Move,
        Tool::Line,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Text,
        Tool::Pan,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Tool::Brush => "Paint brush",
            Tool::Smudge => "Smudge",
            Tool::Eraser => "Eraser",
            Tool::Fill => "Fill bucket",
            Tool::Eyedropper => "Eyedropper",
            Tool::SelectRect => "Rectangle select",
            Tool::SelectEllipse => "Ellipse select",
            Tool::SelectLasso => "Freehand (lasso) select",
            Tool::SelectWand => "Magic wand select",
            Tool::Move => "Move / transform",
            Tool::Line => "Line",
            Tool::Rect => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Gradient => "Gradient",
            Tool::Text => "Text",
            Tool::Pan => "Pan view",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Tool::Brush => "B",
            Tool::Smudge => "S",
            Tool::Eraser => "E",
            Tool::Fill => "F",
            Tool::Eyedropper => "I",
            Tool::SelectRect => "M",
            Tool::SelectEllipse => "O",
            Tool::SelectLasso => "L",
            Tool::SelectWand => "W",
            Tool::Move => "V",
            Tool::Line => "U",
            Tool::Rect => "R",
            Tool::Ellipse => "C",
            Tool::Gradient => "G",
            Tool::Text => "T",
            Tool::Pan => "H",
        }
    }
    pub fn uses_brush(self) -> bool {
        matches!(self, Tool::Brush | Tool::Smudge | Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse)
    }
}

pub struct View {
    pub zoom: f32,
    pub rot: f32,
    pub pan: Vec2,
    pub flip: bool,
    pub center: Pos2,
    pub w: f32,
    pub h: f32,
}

impl View {
    pub fn c2s(&self, c: [f32; 2]) -> Pos2 {
        let mut x = c[0] - self.w * 0.5;
        let y = c[1] - self.h * 0.5;
        if self.flip {
            x = -x;
        }
        let (s, co) = self.rot.sin_cos();
        let rx = (x * co - y * s) * self.zoom;
        let ry = (x * s + y * co) * self.zoom;
        self.center + self.pan + vec2(rx, ry)
    }
    pub fn s2c(&self, p: Pos2) -> [f32; 2] {
        let d = (p - self.center - self.pan) / self.zoom;
        let (s, co) = self.rot.sin_cos();
        let mut x = d.x * co + d.y * s;
        let y = -d.x * s + d.y * co;
        if self.flip {
            x = -x;
        }
        [x + self.w * 0.5, y + self.h * 0.5]
    }
    pub fn zoom_at(&mut self, p: Pos2, factor: f32) {
        let c = self.s2c(p);
        self.zoom = (self.zoom * factor).clamp(0.02, 64.0);
        let after = self.c2s(c);
        self.pan += p - after;
    }
    pub fn rotate_at(&mut self, p: Pos2, delta: f32) {
        let c = self.s2c(p);
        self.rot += delta;
        let after = self.c2s(c);
        self.pan += p - after;
    }
}

pub enum Drag {
    None,
    Stroke(Box<BStroke>),
    Shape { start: [f32; 2], end: [f32; 2] },
    Select { start: [f32; 2], end: [f32; 2] },
    Lasso(Vec<[f32; 2]>),
    Gradient { start: [f32; 2], end: [f32; 2] },
    Move { start: [f32; 2], offset: [f32; 2] },
    TransformMove { start: [f32; 2], base: [f32; 2] },
    Pan { last: Pos2 },
}

pub struct LiftState {
    pub orig: Arc<Vec<u8>>,
    pub base: Vec<u8>,
    pub lifted: Vec<u8>,
    pub sel_before: Option<Vec<u8>>,
    pub center: [f32; 2],
    pub layer: usize,
}

pub enum Dialog {
    None,
    NewCanvas { w: u32, h: u32 },
    ResizeCanvas { w: u32, h: u32, anchor: (i32, i32) },
    ScaleImage { w: u32, h: u32, keep: bool },
    Adjust { name: String, filter: Filter, orig: Arc<Vec<u8>>, layer: usize, preview: bool, dirty: bool },
    Transform { xform: XForm, smooth: bool, dirty: bool },
    Feather { radius: u32 },
    Shortcuts,
    About,
}

pub struct QuickShape {
    pub still_since: f64,
    pub last_pos: [f32; 2],
    pub snapped: bool,
}

pub struct PaintApp {
    pub doc: Document,
    pub tex: Option<TextureHandle>,
    pub tex_nearest: bool,
    pub comp: Vec<Color32>,
    pub checker: Option<TextureHandle>,
    pub sel_tex: Option<TextureHandle>,
    pub sel_tex_version: u64,
    pub thumbs: HashMap<u64, (u64, TextureHandle)>,
    pub brush_preview: Option<(String, TextureHandle)>,

    pub tool: Tool,
    pub space_pan: bool,
    pub brushes: Vec<Brush>,
    pub brush_idx: [usize; 3],
    pub fg: [f32; 3],
    pub bg: [f32; 3],
    pub hsv: [f32; 3],
    pub wheel_drag: u8,
    pub history: Vec<[f32; 3]>,
    pub palette: Vec<[f32; 3]>,
    pub hex: String,

    pub view: View,
    pub needs_fit: bool,
    pub drag: Drag,
    pub lift: Option<LiftState>,
    pub smooth_pos: Option<[f32; 2]>,
    pub quick: QuickShape,
    pub quickshape_on: bool,
    pub speed_pressure: bool,
    pub last_pointer: Option<(Pos2, f64)>,
    pub pressure: f32,
    pub touch_force: Option<f32>,

    pub sym: SymmetrySettings,
    pub show_grid: bool,
    pub grid_size: f32,

    pub fill_tol: f32,
    pub fill_contig: bool,
    pub sample_all: bool,
    pub sel_op: SelOp,
    pub wand_tol: f32,
    pub shape_fill: bool,
    pub grad_radial: bool,
    pub grad_transparent: bool,

    pub text: String,
    pub text_size: f32,
    pub text_pos: Option<[f32; 2]>,

    pub anim_on: bool,
    pub anim_fps: f32,
    pub anim_onion: usize,
    pub anim_onion_opacity: f32,
    pub anim_playing: bool,
    pub anim_clock: f64,
    pub anim_key: (bool, usize, bool, usize, u32),

    pub clipboard: Option<(usize, usize, Vec<u8>)>,
    pub status: String,
    pub status_time: f64,
    pub dialog: Dialog,
    pub show_panels: bool,
    pub renaming: Option<(usize, String)>,
    pub file_path: Option<PathBuf>,
    pub picker: Option<crate::platform::PickFor>,
    pub cursor_canvas: Option<[f32; 2]>,

    pub shot_path: Option<PathBuf>,
    pub frame: u64,
    pub shot_sent: bool,
}

pub fn rgb_to_hsv(c: [f32; 3]) -> [f32; 3] {
    let (r, g, b) = (c[0], c[1], c[2]);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    [h, s, max]
}

pub fn hsv_to_rgb(hsv: [f32; 3]) -> [f32; 3] {
    let (h, s, v) = (hsv[0].rem_euclid(1.0) * 6.0, hsv[1], hsv[2]);
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match i % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

pub fn to_c32(c: [f32; 3]) -> Color32 {
    Color32::from_rgb((c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8)
}

pub fn to_hex(c: [f32; 3]) -> String {
    let c = to_c32(c);
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn from_hex(s: &str) -> Option<[f32; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0])
}

impl PaintApp {
    pub fn new(cc: &eframe::CreationContext<'_>, shot_path: Option<PathBuf>) -> Self {
        crate::ui::setup_style(&cc.egui_ctx);
        let doc = Document::new(2048, 1536);
        let palette: Vec<[f32; 3]> = [
            0x000000, 0x3b3b3b, 0x7a7a7a, 0xb8b8b8, 0xffffff, 0x5c2e1f, 0x9c5a3c, 0xd9a066, 0xf2d3ab, 0xfff1e0,
            0x8b0000, 0xe0302b, 0xff7a45, 0xffb02e, 0xffe14d, 0x1d5e2a, 0x3fa34d, 0x9be564, 0x10454f, 0x1f9e9e,
            0x0b2a6b, 0x2c5fd9, 0x5fb4ff, 0x3a1a5e, 0x7b3fc4, 0xc28cff, 0x8c1a5b, 0xe0479e, 0xff9ccf, 0x2b2135,
        ]
        .iter()
        .map(|v| [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0])
        .collect();
        let fg = [0.13, 0.13, 0.16];
        let brushes = Brush::library();
        let ink = brushes.iter().position(|b| b.name == "Ink Pen").unwrap_or(0);
        let soft = brushes.iter().position(|b| b.name == "Soft Round").unwrap_or(0);
        let hard = brushes.iter().position(|b| b.name == "Hard Round").unwrap_or(0);
        PaintApp {
            comp: vec![Color32::TRANSPARENT; doc.w * doc.h],
            view: View { zoom: 0.4, rot: 0.0, pan: Vec2::ZERO, flip: false, center: Pos2::ZERO, w: doc.w as f32, h: doc.h as f32 },
            sym: SymmetrySettings { mode: Symmetry::Off, center: [doc.w as f32 / 2.0, doc.h as f32 / 2.0], radial_count: 6 },
            doc,
            tex: None,
            tex_nearest: false,
            checker: None,
            sel_tex: None,
            sel_tex_version: 0,
            thumbs: HashMap::new(),
            brush_preview: None,
            tool: Tool::Brush,
            space_pan: false,
            brushes,
            brush_idx: [ink, soft, hard],
            fg,
            bg: [1.0, 1.0, 1.0],
            hsv: rgb_to_hsv(fg),
            wheel_drag: 0,
            history: Vec::new(),
            palette,
            hex: to_hex(fg),
            needs_fit: true,
            drag: Drag::None,
            lift: None,
            smooth_pos: None,
            quick: QuickShape { still_since: 0.0, last_pos: [0.0, 0.0], snapped: false },
            quickshape_on: true,
            speed_pressure: true,
            last_pointer: None,
            pressure: 1.0,
            touch_force: None,
            show_grid: false,
            grid_size: 64.0,
            fill_tol: 0.12,
            fill_contig: true,
            sample_all: false,
            sel_op: SelOp::Replace,
            wand_tol: 0.15,
            shape_fill: false,
            grad_radial: false,
            grad_transparent: false,
            text: "Hello".into(),
            text_size: 64.0,
            text_pos: None,
            anim_on: false,
            anim_fps: 8.0,
            anim_onion: 2,
            anim_onion_opacity: 0.4,
            anim_playing: false,
            anim_clock: 0.0,
            anim_key: (false, 0, false, 0, 0),
            clipboard: None,
            status: "Ready. Pick a brush on the right and paint on the canvas.".into(),
            status_time: 0.0,
            dialog: Dialog::None,
            show_panels: true,
            picker: None,
            renaming: None,
            file_path: None,
            cursor_canvas: None,
            shot_path,
            frame: 0,
            shot_sent: false,
        }
    }

    pub fn set_status(&mut self, s: impl Into<String>) {
        self.status = s.into();
    }

    pub fn brush_slot(&self) -> usize {
        match self.tool {
            Tool::Smudge => 1,
            Tool::Eraser => 2,
            _ => 0,
        }
    }
    pub fn cur_brush(&self) -> &Brush {
        &self.brushes[self.brush_idx[self.brush_slot()]]
    }
    pub fn cur_brush_mut(&mut self) -> &mut Brush {
        let i = self.brush_idx[self.brush_slot()];
        &mut self.brushes[i]
    }

    pub fn set_fg(&mut self, c: [f32; 3]) {
        self.fg = c;
        self.hsv = rgb_to_hsv(c);
        self.hex = to_hex(c);
    }

    pub fn push_history(&mut self) {
        let c = self.fg;
        self.history.retain(|h| (h[0] - c[0]).abs() + (h[1] - c[1]).abs() + (h[2] - c[2]).abs() > 0.01);
        self.history.insert(0, c);
        self.history.truncate(14);
    }

    pub fn anim_view(&self) -> Option<AnimView> {
        if self.anim_on {
            Some(AnimView {
                current: self.doc.active,
                onion: self.anim_onion,
                onion_opacity: self.anim_onion_opacity,
                playing: self.anim_playing,
            })
        } else {
            None
        }
    }

    pub fn replace_doc(&mut self, doc: Document) {
        self.doc = doc;
        self.comp = vec![Color32::TRANSPARENT; self.doc.w * self.doc.h];
        self.tex = None;
        self.thumbs.clear();
        self.sel_tex_version = 0;
        self.drag = Drag::None;
        self.lift = None;
        self.dialog = Dialog::None;
        self.sym.center = [self.doc.w as f32 / 2.0, self.doc.h as f32 / 2.0];
        self.needs_fit = true;
        self.doc.mark_all_dirty();
    }

    pub fn after_resize(&mut self) {
        if self.comp.len() != self.doc.w * self.doc.h {
            self.comp = vec![Color32::TRANSPARENT; self.doc.w * self.doc.h];
            self.tex = None;
            self.sym.center = [self.doc.w as f32 / 2.0, self.doc.h as f32 / 2.0];
            self.needs_fit = true;
        }
        self.doc.mark_all_dirty();
        self.sel_tex_version = 0;
    }

    // ------------------------------------------------------------ textures
    fn update_textures(&mut self, ctx: &Context) {
        let key = (
            self.anim_on,
            self.doc.active,
            self.anim_playing,
            self.anim_onion,
            (self.anim_onion_opacity * 1000.0) as u32,
        );
        if key != self.anim_key {
            if self.anim_on || self.anim_key.0 {
                self.doc.mark_all_dirty();
            }
            self.anim_key = key;
        }
        let want_nearest = self.view.zoom >= 2.0;
        if want_nearest != self.tex_nearest {
            self.tex_nearest = want_nearest;
            self.tex = None;
        }
        let opts = if self.tex_nearest { TextureOptions::NEAREST } else { TextureOptions::LINEAR };
        let (w, h) = (self.doc.w, self.doc.h);
        if self.tex.is_none() {
            let av = self.anim_view();
            self.doc.composite(&mut self.comp, IRect::full(w, h), av, true);
            let img = ColorImage { size: [w, h], pixels: self.comp.clone() };
            self.tex = Some(ctx.load_texture("canvas", img, opts));
            self.doc.dirty = IRect::empty();
        } else if !self.doc.dirty.is_empty() {
            let r = self.doc.dirty.clamp(w, h);
            self.doc.dirty = IRect::empty();
            if !r.is_empty() {
                let av = self.anim_view();
                self.doc.composite(&mut self.comp, r, av, true);
                let mut px = Vec::with_capacity(r.width() * r.height());
                for y in r.y0..r.y1 {
                    let s = y as usize * w + r.x0 as usize;
                    px.extend_from_slice(&self.comp[s..s + r.width()]);
                }
                let img = ColorImage { size: [r.width(), r.height()], pixels: px };
                if let Some(t) = &mut self.tex {
                    t.set_partial([r.x0 as usize, r.y0 as usize], img, opts);
                }
            }
        }
        if self.checker.is_none() {
            let a = Color32::from_gray(205);
            let b = Color32::from_gray(245);
            let img = ColorImage { size: [2, 2], pixels: vec![a, b, b, a] };
            let o = TextureOptions {
                magnification: TextureFilter::Nearest,
                minification: TextureFilter::Nearest,
                wrap_mode: TextureWrapMode::Repeat,
                mipmap_mode: None,
            };
            self.checker = Some(ctx.load_texture("checker", img, o));
        }
        if self.sel_tex_version != self.doc.selection_version {
            self.sel_tex_version = self.doc.selection_version;
            self.sel_tex = self.doc.selection.as_ref().map(|s| {
                let mut px = vec![Color32::TRANSPARENT; w * h];
                for y in 0..h {
                    for x in 0..w {
                        let i = y * w + x;
                        let v = s[i];
                        if v < 128 {
                            if ((x + y) / 6) % 2 == 0 {
                                px[i] = Color32::from_rgba_premultiplied(10, 20, 45, 70);
                            } else {
                                px[i] = Color32::from_rgba_premultiplied(0, 0, 0, 25);
                            }
                        } else {
                            let edge = (x > 0 && s[i - 1] < 128)
                                || (x + 1 < w && s[i + 1] < 128)
                                || (y > 0 && s[i - w] < 128)
                                || (y + 1 < h && s[i + w] < 128)
                                || x == 0
                                || y == 0
                                || x + 1 == w
                                || y + 1 == h;
                            if edge {
                                px[i] = if ((x + y) / 4) % 2 == 0 { Color32::BLACK } else { Color32::WHITE };
                            }
                        }
                    }
                }
                ctx.load_texture("selection", ColorImage { size: [w, h], pixels: px }, TextureOptions::NEAREST)
            });
        }
    }

    pub fn thumb(&mut self, ctx: &Context, idx: usize) -> Option<TextureId> {
        let l = &self.doc.layers[idx];
        let id = l.id;
        let ver = l.version;
        let stroke_busy = matches!(self.drag, Drag::Stroke(_) | Drag::Move { .. });
        if let Some((v, t)) = self.thumbs.get(&id) {
            if *v == ver || stroke_busy {
                return Some(t.id());
            }
        }
        let (w, h) = (self.doc.w, self.doc.h);
        let scale = (48.0 / w.max(h) as f32).min(1.0);
        let tw = ((w as f32 * scale) as usize).max(1);
        let th = ((h as f32 * scale) as usize).max(1);
        let mut px = vec![Color32::TRANSPARENT; tw * th];
        let src = &l.pixels;
        for ty in 0..th {
            for tx in 0..tw {
                let x0 = (tx as f32 / scale) as usize;
                let y0 = (ty as f32 / scale) as usize;
                let x1 = (((tx + 1) as f32 / scale) as usize).min(w).max(x0 + 1);
                let y1 = (((ty + 1) as f32 / scale) as usize).min(h).max(y0 + 1);
                let step = ((x1 - x0) / 4).max(1);
                let mut acc = [0u32; 4];
                let mut n = 0u32;
                let mut y = y0;
                while y < y1 {
                    let mut x = x0;
                    while x < x1 {
                        let i = (y * w + x) * 4;
                        let a = src[i + 3] as u32;
                        acc[0] += src[i] as u32 * a / 255;
                        acc[1] += src[i + 1] as u32 * a / 255;
                        acc[2] += src[i + 2] as u32 * a / 255;
                        acc[3] += a;
                        n += 1;
                        x += step;
                    }
                    y += step;
                }
                if n > 0 {
                    px[ty * tw + tx] = Color32::from_rgba_premultiplied(
                        (acc[0] / n) as u8,
                        (acc[1] / n) as u8,
                        (acc[2] / n) as u8,
                        (acc[3] / n) as u8,
                    );
                }
            }
        }
        let img = ColorImage { size: [tw, th], pixels: px };
        let tex = ctx.load_texture(format!("thumb{id}"), img, TextureOptions::LINEAR);
        let tid = tex.id();
        self.thumbs.insert(id, (ver, tex));
        Some(tid)
    }

    pub fn fit_view(&mut self, rect: Rect) {
        let z = ((rect.width() - 40.0) / self.doc.w as f32).min((rect.height() - 40.0) / self.doc.h as f32);
        self.view.zoom = z.max(0.02);
        self.view.pan = Vec2::ZERO;
        self.view.rot = 0.0;
    }

    // ------------------------------------------------------------- canvas
    pub fn canvas_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.view.center = rect.center();
        self.view.w = self.doc.w as f32;
        self.view.h = self.doc.h as f32;
        if self.needs_fit && rect.width() > 50.0 {
            self.fit_view(rect);
            self.needs_fit = false;
        }
        self.update_textures(&ctx);
        self.handle_canvas_input(ui, &resp, rect);
        // textures may have changed during input
        self.update_textures(&ctx);
        self.paint_canvas(ui, rect, &resp);
    }

    fn quad(&self, tex: TextureId, uv_scale: Option<f32>, tint: Color32) -> Shape {
        let (w, h) = (self.doc.w as f32, self.doc.h as f32);
        let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        let mut mesh = Mesh::with_texture(tex);
        for c in corners {
            let uv = match uv_scale {
                None => pos2(c[0] / w, c[1] / h),
                Some(s) => pos2(c[0] / s, c[1] / s),
            };
            mesh.vertices.push(epaint::Vertex { pos: self.view.c2s(c), uv, color: tint });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        Shape::mesh(mesh)
    }

    fn paint_canvas(&mut self, ui: &mut Ui, rect: Rect, resp: &Response) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(38, 38, 44));
        let (w, h) = (self.doc.w as f32, self.doc.h as f32);
        let corners: Vec<Pos2> = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].iter().map(|c| self.view.c2s(*c)).collect();
        // drop shadow
        let shadow: Vec<Pos2> = corners.iter().map(|p| *p + vec2(4.0, 6.0)).collect();
        painter.add(Shape::convex_polygon(shadow, Color32::from_black_alpha(90), Stroke::NONE));
        if !self.doc.bg_visible {
            if let Some(c) = &self.checker {
                let scale = (16.0 / self.view.zoom).max(1.0);
                painter.add(self.quad(c.id(), Some(scale), Color32::WHITE));
            }
        }
        if let Some(t) = &self.tex {
            painter.add(self.quad(t.id(), None, Color32::WHITE));
        }
        if let Some(t) = &self.sel_tex {
            painter.add(self.quad(t.id(), None, Color32::WHITE));
        }
        painter.add(Shape::closed_line(corners.clone(), Stroke::new(1.0, Color32::from_gray(20))));

        // grid
        if self.show_grid {
            let gs = self.grid_size.max(4.0);
            let col = Color32::from_rgba_unmultiplied(40, 120, 255, 70);
            let mut x = gs;
            while x < w {
                painter.line_segment([self.view.c2s([x, 0.0]), self.view.c2s([x, h])], Stroke::new(1.0, col));
                x += gs;
            }
            let mut y = gs;
            while y < h {
                painter.line_segment([self.view.c2s([0.0, y]), self.view.c2s([w, y])], Stroke::new(1.0, col));
                y += gs;
            }
        }
        // symmetry guides
        let guide = Stroke::new(1.5, Color32::from_rgb(60, 170, 255));
        let [cx, cy] = self.sym.center;
        match self.sym.mode {
            Symmetry::Off => {}
            Symmetry::Vertical => {
                painter.line_segment([self.view.c2s([cx, 0.0]), self.view.c2s([cx, h])], guide);
            }
            Symmetry::Horizontal => {
                painter.line_segment([self.view.c2s([0.0, cy]), self.view.c2s([w, cy])], guide);
            }
            Symmetry::Quadrant => {
                painter.line_segment([self.view.c2s([cx, 0.0]), self.view.c2s([cx, h])], guide);
                painter.line_segment([self.view.c2s([0.0, cy]), self.view.c2s([w, cy])], guide);
            }
            Symmetry::Radial => {
                let n = self.sym.radial_count.max(2);
                let len = w.max(h);
                for k in 0..n {
                    let a = std::f32::consts::TAU * k as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
                    painter.line_segment(
                        [self.view.c2s([cx, cy]), self.view.c2s([cx + a.cos() * len, cy + a.sin() * len])],
                        guide,
                    );
                }
            }
        }
        if self.sym.mode != Symmetry::Off {
            painter.circle_filled(self.view.c2s([cx, cy]), 5.0, Color32::from_rgb(60, 170, 255));
        }

        // in-progress previews
        let ov = Stroke::new(1.5, Color32::from_rgb(40, 140, 255));
        match &self.drag {
            Drag::Shape { start, end } => {
                let (a, b) = (*start, *end);
                let pts: Vec<Pos2> = match self.tool {
                    Tool::Line => vec![self.view.c2s(a), self.view.c2s(b)],
                    Tool::Rect => [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]], [a[0], a[1]]]
                        .iter()
                        .map(|p| self.view.c2s(*p))
                        .collect(),
                    _ => ellipse_points(a, b, 96).iter().map(|p| self.view.c2s(*p)).collect(),
                };
                let col = to_c32(self.fg);
                let width = (self.cur_brush().size * self.view.zoom).max(1.0);
                painter.add(Shape::line(pts, Stroke::new(width, col)));
            }
            Drag::Select { start, end } => {
                let (a, b) = (*start, *end);
                let pts: Vec<Pos2> = if self.tool == Tool::SelectEllipse {
                    ellipse_points(a, b, 96).iter().map(|p| self.view.c2s(*p)).collect()
                } else {
                    [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]], [a[0], a[1]]]
                        .iter()
                        .map(|p| self.view.c2s(*p))
                        .collect()
                };
                painter.add(Shape::dashed_line(&pts, Stroke::new(1.5, Color32::WHITE), 6.0, 4.0));
                painter.add(Shape::line(pts, Stroke::new(0.6, Color32::BLACK)));
            }
            Drag::Lasso(pts) => {
                let p: Vec<Pos2> = pts.iter().map(|c| self.view.c2s(*c)).collect();
                painter.add(Shape::line(p.clone(), Stroke::new(2.0, Color32::BLACK)));
                painter.add(Shape::line(p, Stroke::new(1.0, Color32::WHITE)));
            }
            Drag::Gradient { start, end } => {
                let (a, b) = (self.view.c2s(*start), self.view.c2s(*end));
                painter.line_segment([a, b], ov);
                painter.circle_filled(a, 6.0, to_c32(self.fg));
                painter.circle_stroke(a, 6.0, Stroke::new(1.0, Color32::WHITE));
                painter.circle_filled(b, 6.0, if self.grad_transparent { Color32::TRANSPARENT } else { to_c32(self.bg) });
                painter.circle_stroke(b, 6.0, Stroke::new(1.0, Color32::WHITE));
            }
            _ => {}
        }
        // transform box
        if let (Dialog::Transform { xform, .. }, Some(lift)) = (&self.dialog, &self.lift) {
            if let Some(r) = self.doc.selection_bounds_cached(&lift.sel_before) {
                let c = lift.center;
                let (s, co) = xform.rotate_deg.to_radians().sin_cos();
                let pts: Vec<Pos2> = [[r.x0, r.y0], [r.x1, r.y0], [r.x1, r.y1], [r.x0, r.y1]]
                    .iter()
                    .map(|p| {
                        let x = (p[0] as f32 - c[0]) * xform.scale_x;
                        let y = (p[1] as f32 - c[1]) * xform.scale_y;
                        self.view.c2s([c[0] + x * co - y * s + xform.dx, c[1] + x * s + y * co + xform.dy])
                    })
                    .collect();
                painter.add(Shape::closed_line(pts.clone(), ov));
                for p in pts {
                    painter.rect_filled(Rect::from_center_size(p, vec2(9.0, 9.0)), 1.0, Color32::WHITE);
                    painter.rect_stroke(Rect::from_center_size(p, vec2(9.0, 9.0)), 1.0, ov);
                }
            }
        }
        // text preview
        if self.tool == Tool::Text {
            if let Some(p) = self.text_pos {
                let sp = self.view.c2s(p);
                let fid = FontId::proportional((self.text_size * self.view.zoom).max(4.0));
                let galley = painter.layout(self.text.clone(), fid, to_c32(self.fg), f32::INFINITY);
                let r = Rect::from_min_size(sp, galley.size());
                painter.galley(sp, galley, to_c32(self.fg));
                painter.add(Shape::dashed_line(
                    &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()],
                    ov,
                    5.0,
                    3.0,
                ));
            }
        }
        // brush cursor
        if let Some(hp) = resp.hover_pos() {
            if self.tool.uses_brush() && !self.space_pan {
                let r = (self.cur_brush().size * self.view.zoom * 0.5).max(1.0);
                painter.circle_stroke(hp, r, Stroke::new(1.0, Color32::from_black_alpha(160)));
                painter.circle_stroke(hp, r + 1.0, Stroke::new(1.0, Color32::from_white_alpha(160)));
                if r > 6.0 {
                    painter.circle_filled(hp, 1.0, Color32::from_white_alpha(200));
                }
            }
        }
    }

    fn pointer_events(ui: &Ui, rect: Rect) -> Vec<Pos2> {
        ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::PointerMoved(p) => Some(*p),
                    _ => None,
                })
                .filter(|_| true)
                .collect::<Vec<_>>()
        })
        .into_iter()
        .map(|p| p.clamp(rect.min - vec2(2000.0, 2000.0), rect.max + vec2(2000.0, 2000.0)))
        .collect()
    }

    fn handle_canvas_input(&mut self, ui: &mut Ui, resp: &Response, rect: Rect) {
        let now = ui.input(|i| i.time);
        // touch force (pen / Apple Pencil style pressure)
        ui.input(|i| {
            for e in &i.events {
                if let Event::Touch { force: Some(f), .. } = e {
                    self.touch_force = Some(*f);
                }
            }
        });
        let hover = resp.hover_pos();
        self.cursor_canvas = hover.map(|p| self.view.s2c(p));

        // ---- view navigation: wheel zoom, shift-wheel rotate, pinch
        if resp.hovered() {
            let (scroll, zoom_d, multi, shift, ctrl) =
                ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.multi_touch(), i.modifiers.shift, i.modifiers.command));
            if let Some(mt) = multi {
                if !matches!(self.drag, Drag::Stroke(_)) {
                    let c = hover.unwrap_or(mt.start_pos);
                    self.view.pan += mt.translation_delta;
                    self.view.zoom_at(c, mt.zoom_delta);
                    self.view.rotate_at(c, mt.rotation_delta);
                }
            } else if let Some(p) = hover {
                if zoom_d != 1.0 {
                    self.view.zoom_at(p, zoom_d);
                } else if scroll.y != 0.0 || scroll.x != 0.0 {
                    if shift {
                        let d = if scroll.y != 0.0 { scroll.y } else { scroll.x };
                        self.view.rotate_at(p, d * 0.004);
                    } else if ctrl {
                        self.view.pan += scroll;
                    } else {
                        self.view.zoom_at(p, (scroll.y * 0.0025).exp());
                    }
                }
            }
        }

        let (primary_down, middle_down, alt, shift, pressed, released) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.middle_down(),
                i.modifiers.alt,
                i.modifiers.shift,
                i.pointer.any_pressed(),
                i.pointer.any_released(),
            )
        });
        let _ = released;
        let pan_mode = self.space_pan || self.tool == Tool::Pan || middle_down;

        // start interactions
        if pressed && resp.hovered() && matches!(self.drag, Drag::None) {
            if let Some(p) = hover {
                let c = self.view.s2c(p);
                if pan_mode {
                    self.drag = Drag::Pan { last: p };
                } else if primary_down {
                    self.begin_tool(c, p, now, alt, shift);
                }
            }
        }

        // continue
        let latest = ui.input(|i| i.pointer.latest_pos());
        match &mut self.drag {
            Drag::Pan { last } => {
                if let Some(p) = latest {
                    self.view.pan += p - *last;
                    *last = p;
                }
                if !primary_down && !middle_down {
                    self.drag = Drag::None;
                }
            }
            Drag::None => {}
            _ => {
                if primary_down {
                    let moves = Self::pointer_events(ui, rect);
                    let pts: Vec<Pos2> = if moves.is_empty() { latest.into_iter().collect() } else { moves };
                    for p in pts {
                        self.continue_tool(p, now, shift);
                    }
                    self.check_quickshape(now);
                } else {
                    self.end_tool();
                }
            }
        }
        if !matches!(self.drag, Drag::None) {
            ui.ctx().request_repaint();
        }
    }

    fn begin_tool(&mut self, c: [f32; 2], p: Pos2, now: f64, alt: bool, shift: bool) {
        let in_canvas = c[0] >= 0.0 && c[1] >= 0.0 && c[0] < self.doc.w as f32 && c[1] < self.doc.h as f32;
        self.last_pointer = Some((p, now));
        self.pressure = 1.0;
        if let Dialog::Transform { xform, .. } = &self.dialog {
            self.drag = Drag::TransformMove { start: c, base: [xform.dx, xform.dy] };
            return;
        }
        if alt && self.tool.uses_brush() {
            self.pick_color(c);
            return;
        }
        let layer_locked = self.doc.active_layer().locked;
        let paints = !matches!(self.tool, Tool::Eyedropper | Tool::SelectRect | Tool::SelectEllipse | Tool::SelectLasso | Tool::SelectWand | Tool::Pan);
        if paints && layer_locked {
            self.set_status("This layer is locked. Unlock it in the Layers panel to draw on it.");
            return;
        }
        if paints && !self.doc.active_layer().visible {
            self.set_status("This layer is hidden. Show it to draw on it.");
            return;
        }
        match self.tool {
            Tool::Brush | Tool::Eraser | Tool::Smudge => {
                let mode = match self.tool {
                    Tool::Eraser => StrokeMode::Erase,
                    Tool::Smudge => StrokeMode::Smudge,
                    _ => StrokeMode::Paint,
                };
                let brush = self.cur_brush().clone();
                let mut s = BStroke::new(&self.doc, mode, brush, self.fg, self.sym);
                let pr = self.touch_force.unwrap_or(if self.speed_pressure { 0.7 } else { 1.0 });
                s.add_point(&mut self.doc, c[0], c[1], pr);
                self.smooth_pos = Some(c);
                self.quick = QuickShape { still_since: now, last_pos: c, snapped: false };
                self.drag = Drag::Stroke(Box::new(s));
            }
            Tool::Line | Tool::Rect | Tool::Ellipse => self.drag = Drag::Shape { start: c, end: c },
            Tool::SelectRect | Tool::SelectEllipse => self.drag = Drag::Select { start: c, end: c },
            Tool::SelectLasso => self.drag = Drag::Lasso(vec![c]),
            Tool::Gradient => self.drag = Drag::Gradient { start: c, end: c },
            Tool::Fill => {
                if in_canvas {
                    self.do_fill(c);
                }
            }
            Tool::Eyedropper => self.pick_color(c),
            Tool::SelectWand => {
                if in_canvas {
                    self.do_wand(c, shift);
                }
            }
            Tool::Text => {
                self.text_pos = Some(c);
                self.set_status("Type your text in the tool options bar above, then press Place text.");
            }
            Tool::Move => {
                self.start_lift();
                self.drag = Drag::Move { start: c, offset: [0.0, 0.0] };
            }
            Tool::Pan => {}
        }
    }

    fn continue_tool(&mut self, p: Pos2, now: f64, shift: bool) {
        let c = self.view.s2c(p);
        match &mut self.drag {
            Drag::Stroke(s) => {
                // pressure: real pen force if present, otherwise simulated from speed
                let mut pr = 1.0;
                if let Some(f) = self.touch_force {
                    pr = f.clamp(0.05, 1.0);
                } else if self.speed_pressure {
                    if let Some((lp, lt)) = self.last_pointer {
                        let dt = (now - lt).max(1.0 / 240.0) as f32;
                        let speed = (p - lp).length() / dt;
                        let target = (1.0 - speed / 3500.0).clamp(0.35, 1.0);
                        self.pressure += (target - self.pressure) * 0.25;
                    }
                    pr = self.pressure;
                }
                self.last_pointer = Some((p, now));
                let stab = s.brush.stabilize.clamp(0.0, 0.97);
                let sp = self.smooth_pos.unwrap_or(c);
                let k = 1.0 - stab * 0.92;
                let np = [sp[0] + (c[0] - sp[0]) * k, sp[1] + (c[1] - sp[1]) * k];
                self.smooth_pos = Some(np);
                let moved = ((c[0] - self.quick.last_pos[0]).powi(2) + (c[1] - self.quick.last_pos[1]).powi(2)).sqrt();
                if moved > 3.0 / self.view.zoom {
                    self.quick.still_since = now;
                    self.quick.last_pos = c;
                }
                if self.quick.snapped {
                    // QuickShape: keep the line straight and let its end follow the pointer
                    let start = s.points.first().map(|p| [p.0, p.1]).unwrap_or(c);
                    s.reset(&mut self.doc);
                    s.points.clear();
                    draw_line_stroke(s, &mut self.doc, start, c);
                } else {
                    s.add_point(&mut self.doc, np[0], np[1], pr);
                }
            }
            Drag::Shape { start, end } => {
                let mut e = c;
                if shift {
                    let dx = e[0] - start[0];
                    let dy = e[1] - start[1];
                    if self.tool == Tool::Line {
                        let a = dy.atan2(dx);
                        let snap = (a / (std::f32::consts::PI / 12.0)).round() * (std::f32::consts::PI / 12.0);
                        let len = (dx * dx + dy * dy).sqrt();
                        e = [start[0] + snap.cos() * len, start[1] + snap.sin() * len];
                    } else {
                        let m = dx.abs().max(dy.abs());
                        e = [start[0] + m * dx.signum(), start[1] + m * dy.signum()];
                    }
                }
                *end = e;
            }
            Drag::Select { start, end } => {
                let mut e = c;
                if shift {
                    let dx = e[0] - start[0];
                    let dy = e[1] - start[1];
                    let m = dx.abs().max(dy.abs());
                    e = [start[0] + m * dx.signum(), start[1] + m * dy.signum()];
                }
                *end = e;
            }
            Drag::Lasso(pts) => {
                if let Some(l) = pts.last() {
                    if (l[0] - c[0]).abs() + (l[1] - c[1]).abs() > 1.0 {
                        pts.push(c);
                    }
                }
            }
            Drag::Gradient { end, .. } => *end = c,
            Drag::Move { start, offset } => {
                let off = [(c[0] - start[0]).round(), (c[1] - start[1]).round()];
                if off != *offset {
                    *offset = off;
                    let off = *offset;
                    self.preview_lift(&XForm { dx: off[0], dy: off[1], ..Default::default() }, false);
                }
            }
            Drag::TransformMove { start, base } => {
                let (s0, b0) = (*start, *base);
                if let Dialog::Transform { xform, dirty, .. } = &mut self.dialog {
                    xform.dx = (b0[0] + c[0] - s0[0]).round();
                    xform.dy = (b0[1] + c[1] - s0[1]).round();
                    *dirty = true;
                }
            }
            _ => {}
        }
    }

    fn check_quickshape(&mut self, now: f64) {
        if !self.quickshape_on {
            return;
        }
        if let Drag::Stroke(s) = &mut self.drag {
            if !self.quick.snapped && s.mode == StrokeMode::Paint && s.length > 40.0 && now - self.quick.still_since > 0.6 {
                let start = s.points.first().map(|p| [p.0, p.1]).unwrap_or([0.0, 0.0]);
                let end = self.quick.last_pos;
                s.reset(&mut self.doc);
                s.points.clear();
                draw_line_stroke(s, &mut self.doc, start, end);
                self.quick.snapped = true;
                self.status = "QuickShape: snapped to a straight line (keep holding to adjust the end).".into();
            }
        }
    }

    fn end_tool(&mut self) {
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        match drag {
            Drag::Stroke(mut s) => {
                // catch the stabilized position up with the pointer
                if !self.quick.snapped {
                    if let (Some(sp), Some(c)) = (self.smooth_pos, self.cursor_canvas) {
                        if s.brush.stabilize > 0.0 {
                            let steps = 6;
                            for i in 1..=steps {
                                let t = i as f32 / steps as f32;
                                let p = s.points.last().map(|p| p.2).unwrap_or(1.0);
                                s.add_point(&mut self.doc, sp[0] + (c[0] - sp[0]) * t, sp[1] + (c[1] - sp[1]) * t, p);
                            }
                        }
                    }
                }
                let painted = s.mode == StrokeMode::Paint;
                s.finish(&mut self.doc);
                if painted {
                    self.push_history();
                }
            }
            Drag::Shape { start, end } => {
                if (start[0] - end[0]).abs() + (start[1] - end[1]).abs() < 1.0 {
                    return;
                }
                if self.shape_fill && self.tool != Tool::Line {
                    let m = if self.tool == Tool::Rect {
                        tools::rect_mask(self.doc.w, self.doc.h, start, end)
                    } else {
                        tools::ellipse_mask(self.doc.w, self.doc.h, start, end)
                    };
                    tools::fill_with_mask(&mut self.doc, &m, self.fg, 1.0, "Filled shape");
                }
                let brush = self.brushes[self.brush_idx[0]].clone();
                let mut s = BStroke::new(&self.doc, StrokeMode::Paint, brush, self.fg, self.sym);
                s.brush.taper = 0.0;
                let pts: Vec<[f32; 2]> = match self.tool {
                    Tool::Line => vec![start, end],
                    Tool::Rect => vec![[start[0], start[1]], [end[0], start[1]], [end[0], end[1]], [start[0], end[1]], [start[0], start[1]]],
                    _ => ellipse_points(start, end, 160),
                };
                for win in pts.windows(2) {
                    draw_segment(&mut s, &mut self.doc, win[0], win[1]);
                }
                s.finish(&mut self.doc);
                self.push_history();
            }
            Drag::Select { start, end } => {
                let (w, h) = (self.doc.w, self.doc.h);
                if (start[0] - end[0]).abs() < 1.0 && (start[1] - end[1]).abs() < 1.0 {
                    if self.sel_op == SelOp::Replace {
                        self.doc.set_selection(None);
                    }
                    return;
                }
                let m = if self.tool == Tool::SelectEllipse {
                    tools::ellipse_mask(w, h, start, end)
                } else {
                    tools::rect_mask(w, h, start, end)
                };
                let s = tools::combine_selection(&self.doc, m, self.sel_op);
                self.doc.set_selection(s);
            }
            Drag::Lasso(pts) => {
                if pts.len() > 2 {
                    let m = tools::polygon_mask(self.doc.w, self.doc.h, &pts);
                    let s = tools::combine_selection(&self.doc, m, self.sel_op);
                    self.doc.set_selection(s);
                }
            }
            Drag::Gradient { start, end } => {
                if (start[0] - end[0]).abs() + (start[1] - end[1]).abs() > 2.0 {
                    let c1 = if self.grad_transparent { None } else { Some(self.bg) };
                    tools::gradient(&mut self.doc, start, end, self.fg, c1, self.grad_radial, 1.0);
                }
            }
            Drag::Move { offset, .. } => {
                if let Some(lift) = self.lift.take() {
                    if offset != [0.0, 0.0] {
                        let idx = lift.layer;
                        self.doc.push_pixels(idx, IRect::full(self.doc.w, self.doc.h), &lift.orig, "Move");
                        if let Some(sb) = &lift.sel_before {
                            let x = XForm { dx: offset[0], dy: offset[1], ..Default::default() };
                            let m = tools::xform_mask(sb, self.doc.w, self.doc.h, lift.center, &x);
                            self.doc.set_selection(Some(m));
                        }
                    } else {
                        let idx = lift.layer;
                        self.doc.layers[idx].pixels = lift.orig.clone();
                        self.doc.mark_all_dirty();
                    }
                }
            }
            _ => {}
        }
    }

    pub fn pick_color(&mut self, c: [f32; 2]) {
        let (x, y) = (c[0].floor() as i64, c[1].floor() as i64);
        if x < 0 || y < 0 || x >= self.doc.w as i64 || y >= self.doc.h as i64 {
            return;
        }
        let p = self.comp[y as usize * self.doc.w + x as usize];
        let a = p.a();
        if a == 0 {
            return;
        }
        let un = |v: u8| (v as f32 / a as f32).min(1.0);
        self.set_fg([un(p.r()), un(p.g()), un(p.b())]);
        self.set_status(format!("Picked color {}", self.hex));
    }

    fn do_fill(&mut self, c: [f32; 2]) {
        let (w, h) = (self.doc.w, self.doc.h);
        let src: Vec<u8> = if self.sample_all { self.doc.flatten_rgba(false, None) } else { (*self.doc.active_layer().pixels).clone() };
        let region = tools::flood_region(&src, w, h, c[0] as usize, c[1] as usize, self.fill_tol, self.fill_contig);
        tools::fill_with_mask(&mut self.doc, &region, self.fg, 1.0, "Fill");
        self.push_history();
    }

    fn do_wand(&mut self, c: [f32; 2], shift: bool) {
        let (w, h) = (self.doc.w, self.doc.h);
        let src: Vec<u8> = if self.sample_all { self.doc.flatten_rgba(false, None) } else { (*self.doc.active_layer().pixels).clone() };
        let mut region = tools::flood_region(&src, w, h, c[0] as usize, c[1] as usize, self.wand_tol, self.fill_contig);
        for v in &mut region {
            if *v > 0 {
                *v = 255;
            }
        }
        let op = if shift { SelOp::Add } else { self.sel_op };
        let s = tools::combine_selection(&self.doc, region, op);
        self.doc.set_selection(s);
    }

    /// Lift the selected (or whole) content of the active layer for moving/transforming.
    pub fn start_lift(&mut self) {
        let idx = self.doc.active;
        let orig = self.doc.layers[idx].pixels.clone();
        let (w, h) = (self.doc.w, self.doc.h);
        let mut base = vec![0u8; w * h * 4];
        let mut lifted = (*orig).clone();
        let center;
        if let Some(sel) = &self.doc.selection {
            base = (*orig).clone();
            for i in 0..w * h {
                let s = sel[i] as f32 / 255.0;
                lifted[i * 4 + 3] = (orig[i * 4 + 3] as f32 * s).round() as u8;
                base[i * 4 + 3] = (orig[i * 4 + 3] as f32 * (1.0 - s)).round() as u8;
            }
            let r = self.doc.selection_bounds().unwrap_or(IRect::full(w, h));
            center = [(r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0];
        } else {
            // center of the content
            let mut r = IRect::empty();
            for y in 0..h {
                for x in 0..w {
                    if orig[(y * w + x) * 4 + 3] > 0 {
                        r = r.union(&IRect::new(x as i32, y as i32, x as i32 + 1, y as i32 + 1));
                    }
                }
            }
            if r.is_empty() {
                r = IRect::full(w, h);
            }
            center = [(r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0];
        }
        self.lift = Some(LiftState { orig, base, lifted, sel_before: self.doc.selection.clone(), center, layer: idx });
    }

    pub fn preview_lift(&mut self, x: &XForm, smooth: bool) {
        if let Some(l) = &self.lift {
            let out = tools::apply_xform(&l.base, &l.lifted, self.doc.w, self.doc.h, l.center, x, smooth);
            self.doc.layers[l.layer].pixels = Arc::new(out);
            self.doc.layers[l.layer].version += 1;
            self.doc.mark_all_dirty();
        }
    }

    // ------------------------------------------------------------ frame
    pub fn frame_logic(&mut self, ctx: &Context) {
        // animation playback
        if self.anim_on && self.anim_playing && !self.doc.layers.is_empty() {
            let t = ctx.input(|i| i.time);
            if t - self.anim_clock >= 1.0 / self.anim_fps as f64 {
                self.anim_clock = t;
                self.doc.active = (self.doc.active + 1) % self.doc.layers.len();
            }
            ctx.request_repaint();
        }
        // live previews for dialogs
        let mut preview: Option<(XForm, bool)> = None;
        match &mut self.dialog {
            Dialog::Adjust { filter, orig, layer, preview: pv, dirty, .. } => {
                if *dirty {
                    *dirty = false;
                    let (w, h) = (self.doc.w, self.doc.h);
                    let l = *layer;
                    if *pv {
                        let out = crate::filters::apply_masked(filter, orig, w, h, self.doc.selection.as_ref(), self.doc.layers[l].alpha_lock);
                        self.doc.layers[l].pixels = Arc::new(out);
                    } else {
                        self.doc.layers[l].pixels = orig.clone();
                    }
                    self.doc.layers[l].version += 1;
                    self.doc.mark_all_dirty();
                }
            }
            Dialog::Transform { xform, dirty, smooth } => {
                if *dirty {
                    *dirty = false;
                    preview = Some((*xform, *smooth));
                }
            }
            _ => {}
        }
        if let Some((x, s)) = preview {
            self.preview_lift(&x, s);
        }
    }
}

impl Document {
    pub fn selection_bounds_cached(&self, sel: &Option<Vec<u8>>) -> Option<IRect> {
        match sel {
            None => Some(IRect::full(self.w, self.h)),
            Some(_) => {
                // compute from the stored mask
                let s = sel.as_ref()?;
                let mut r = IRect::empty();
                let step = 2;
                let mut y = 0;
                while y < self.h {
                    let mut x = 0;
                    while x < self.w {
                        if s[y * self.w + x] > 0 {
                            r = r.union(&IRect::new(x as i32, y as i32, x as i32 + step as i32, y as i32 + step as i32));
                        }
                        x += step;
                    }
                    y += step;
                }
                if r.is_empty() {
                    None
                } else {
                    Some(r)
                }
            }
        }
    }
}

pub fn ellipse_points(a: [f32; 2], b: [f32; 2], n: usize) -> Vec<[f32; 2]> {
    let cx = (a[0] + b[0]) * 0.5;
    let cy = (a[1] + b[1]) * 0.5;
    let rx = (a[0] - b[0]).abs() * 0.5;
    let ry = (a[1] - b[1]).abs() * 0.5;
    (0..=n)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / n as f32;
            [cx + rx * t.cos(), cy + ry * t.sin()]
        })
        .collect()
}

pub fn draw_segment(s: &mut BStroke, doc: &mut Document, a: [f32; 2], b: [f32; 2]) {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let n = (len / 2.0).ceil().max(1.0) as usize;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        s.add_point(doc, a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, 1.0);
    }
}

pub fn draw_line_stroke(s: &mut BStroke, doc: &mut Document, a: [f32; 2], b: [f32; 2]) {
    let taper = s.brush.taper;
    s.brush.taper = 0.0;
    draw_segment(s, doc, a, b);
    s.brush.taper = taper;
}
