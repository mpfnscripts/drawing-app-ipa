//! Side panels: color, brush library/settings, layers, animation timeline, status bar.

use crate::app::*;
use crate::brush::{BrushShape, Stroke as BStroke, StrokeMode, Symmetry, SymmetrySettings};
use crate::doc::{BlendMode, Document, IRect};
use crate::ui::{section, ACCENT};
use egui::*;

impl PaintApp {
    fn color_wheel(&mut self, ui: &mut Ui, size: f32) {
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
        let c = rect.center();
        let ro = size * 0.5 - 2.0;
        let ri = ro * 0.80;
        let painter = ui.painter_at(rect.expand(4.0));
        let n = 96;
        let mut mesh = Mesh::default();
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let a = t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let col = to_c32(hsv_to_rgb([t, 1.0, 1.0]));
            let dir = vec2(a.cos(), a.sin());
            mesh.colored_vertex(c + dir * ro, col);
            mesh.colored_vertex(c + dir * ri, col);
            if i > 0 {
                let b = (i * 2) as u32;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b + 1, b);
            }
        }
        painter.add(Shape::mesh(mesh));
        let half = ri * 0.68;
        let sq = Rect::from_center_size(c, vec2(half * 2.0, half * 2.0));
        let steps = 16;
        let mut m = Mesh::default();
        for yi in 0..=steps {
            for xi in 0..=steps {
                let s = xi as f32 / steps as f32;
                let v = 1.0 - yi as f32 / steps as f32;
                let col = to_c32(hsv_to_rgb([self.hsv[0], s, v]));
                m.colored_vertex(pos2(sq.min.x + s * sq.width(), sq.min.y + (1.0 - v) * sq.height()), col);
                if xi > 0 && yi > 0 {
                    let i = (yi * (steps + 1) + xi) as u32;
                    let w = (steps + 1) as u32;
                    m.add_triangle(i - w - 1, i - w, i);
                    m.add_triangle(i - w - 1, i, i - 1);
                }
            }
        }
        painter.add(Shape::mesh(m));
        if resp.drag_started() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let d = (p - c).length();
                self.wheel_drag = if d >= ri - 2.0 {
                    1
                } else if sq.expand(6.0).contains(p) {
                    2
                } else {
                    0
                };
            }
        }
        if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                match self.wheel_drag {
                    1 => {
                        let a = (p - c).angle() + std::f32::consts::FRAC_PI_2;
                        self.hsv[0] = (a / std::f32::consts::TAU).rem_euclid(1.0);
                    }
                    2 => {
                        self.hsv[1] = ((p.x - sq.min.x) / sq.width()).clamp(0.0, 1.0);
                        self.hsv[2] = (1.0 - (p.y - sq.min.y) / sq.height()).clamp(0.0, 1.0);
                    }
                    _ => {}
                }
                self.fg = hsv_to_rgb(self.hsv);
                self.hex = to_hex(self.fg);
            }
        }
        let a = self.hsv[0] * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let hp = c + vec2(a.cos(), a.sin()) * (ro + ri) * 0.5;
        painter.circle_stroke(hp, (ro - ri) * 0.5, Stroke::new(2.5, Color32::WHITE));
        painter.circle_stroke(hp, (ro - ri) * 0.5 + 1.5, Stroke::new(1.0, Color32::BLACK));
        let sp = pos2(sq.min.x + self.hsv[1] * sq.width(), sq.min.y + (1.0 - self.hsv[2]) * sq.height());
        painter.circle_filled(sp, 6.0, to_c32(self.fg));
        painter.circle_stroke(sp, 6.0, Stroke::new(2.0, Color32::WHITE));
        painter.circle_stroke(sp, 7.5, Stroke::new(1.0, Color32::BLACK));
    }

    pub fn color_panel(&mut self, ui: &mut Ui) {
        section(ui, "Color");
        ui.vertical_centered(|ui| {
            self.color_wheel(ui, 190.0);
        });
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(36.0, 22.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, to_c32(self.fg));
            ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, Color32::WHITE));
            let resp = ui.add(TextEdit::singleline(&mut self.hex).desired_width(76.0));
            if resp.changed() {
                if let Some(c) = from_hex(&self.hex) {
                    self.fg = c;
                    self.hsv = rgb_to_hsv(c);
                }
            }
            let mut c32 = to_c32(self.fg);
            if color_picker::color_edit_button_srgba(ui, &mut c32, color_picker::Alpha::Opaque).changed() {
                self.set_fg([c32.r() as f32 / 255.0, c32.g() as f32 / 255.0, c32.b() as f32 / 255.0]);
            }
        });
        let mut hsv = self.hsv;
        let mut ch = false;
        ch |= ui.add(Slider::new(&mut hsv[0], 0.0..=1.0).text("Hue").show_value(false)).changed();
        ch |= ui.add(Slider::new(&mut hsv[1], 0.0..=1.0).text("Saturation").show_value(false)).changed();
        ch |= ui.add(Slider::new(&mut hsv[2], 0.0..=1.0).text("Brightness").show_value(false)).changed();
        if ch {
            self.hsv = hsv;
            self.fg = hsv_to_rgb(hsv);
            self.hex = to_hex(self.fg);
        }
        if !self.history.is_empty() {
            ui.label(RichText::new("Recent").small().color(Color32::from_gray(160)));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                let hist = self.history.clone();
                for c in hist {
                    let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                    ui.painter().rect_filled(r, 8.0, to_c32(c));
                    if resp.clicked() {
                        self.set_fg(c);
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Palette").small().color(Color32::from_gray(160)));
            if ui
                .small_button("+ add")
                .on_hover_text("Add the current color to the palette (right-click a swatch to remove it)")
                .clicked()
            {
                self.palette.push(self.fg);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            let pal = self.palette.clone();
            let mut remove = None;
            for (i, c) in pal.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(24.0, 18.0), Sense::click());
                ui.painter().rect_filled(r, 2.0, to_c32(*c));
                if resp.clicked() {
                    self.set_fg(*c);
                }
                if resp.secondary_clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                self.palette.remove(i);
            }
        });
    }

    fn brush_preview_tex(&mut self, ctx: &Context) -> Option<TextureId> {
        let b = self.cur_brush().clone();
        let key = format!("{:?}", b);
        if let Some((k, t)) = &self.brush_preview {
            if *k == key {
                return Some(t.id());
            }
        }
        let (w, h) = (220usize, 56usize);
        let mut d = Document::new(w, h);
        let mut bb = b.clone();
        bb.size = bb.size.min(30.0);
        bb.stabilize = 0.0;
        bb.taper = bb.taper.min(40.0);
        let sym = SymmetrySettings { mode: Symmetry::Off, center: [0.0, 0.0], radial_count: 2 };
        let mut s = BStroke::new(&d, StrokeMode::Paint, bb, [0.95, 0.95, 0.97], sym);
        let n = 80;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let x = 16.0 + t * (w as f32 - 32.0);
            let y = h as f32 * 0.5 + (t * std::f32::consts::TAU).sin() * 12.0;
            let p = (t * std::f32::consts::PI).sin().max(0.2);
            s.add_point(&mut d, x, y, p);
        }
        s.finish(&mut d);
        let mut px = vec![Color32::TRANSPARENT; w * h];
        d.composite(&mut px, IRect::full(w, h), None, false);
        let tex = ctx.load_texture("brushprev", ColorImage { size: [w, h], pixels: px }, TextureOptions::LINEAR);
        let id = tex.id();
        self.brush_preview = Some((key, tex));
        Some(id)
    }

    pub fn brush_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        section(ui, "Brush library");
        let slot = self.brush_slot();
        let which = match slot {
            1 => "Smudge tool uses:",
            2 => "Eraser uses:",
            _ => "Paint brush uses:",
        };
        ui.label(RichText::new(which).small().color(Color32::from_gray(160)));
        ScrollArea::vertical().id_salt("brushlist").max_height(260.0).show(ui, |ui| {
            ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
            let mut cat = "";
            for i in 0..self.brushes.len() {
                let b = &self.brushes[i];
                if b.category != cat {
                    cat = b.category;
                    ui.label(RichText::new(cat).small().strong().color(ACCENT));
                }
                let sel = self.brush_idx[slot] == i;
                let label = format!("{}   {:.0}px", b.name, b.size);
                if ui.add(SelectableLabel::new(sel, label)).clicked() {
                    self.brush_idx[slot] = i;
                }
            }
            });
        });
        ui.separator();
        if let Some(tid) = self.brush_preview_tex(&ctx) {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
            ui.painter().rect_filled(r, 6.0, Color32::from_rgb(20, 20, 24));
            let img_r = Rect::from_center_size(r.center(), vec2(220.0f32.min(r.width()), 56.0));
            ui.painter().image(tid, img_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        section(ui, "Brush settings");
        let b = self.cur_brush_mut();
        ui.add(TextEdit::singleline(&mut b.name).desired_width(f32::INFINITY));
        ComboBox::from_id_salt("shape")
            .selected_text(match b.shape {
                BrushShape::Round => "Shape: Round",
                BrushShape::Flat => "Shape: Flat / angled",
                BrushShape::Spray => "Shape: Spray",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut b.shape, BrushShape::Round, "Round");
                ui.selectable_value(&mut b.shape, BrushShape::Flat, "Flat / angled");
                ui.selectable_value(&mut b.shape, BrushShape::Spray, "Spray");
            });
        ui.add(Slider::new(&mut b.size, 1.0..=500.0).logarithmic(true).text("Size"));
        ui.add(Slider::new(&mut b.opacity, 0.01..=1.0).text("Opacity"));
        ui.add(Slider::new(&mut b.flow, 0.01..=1.0).text("Flow"));
        ui.add(Slider::new(&mut b.hardness, 0.0..=1.0).text("Hardness"));
        ui.add(Slider::new(&mut b.spacing, 0.02..=2.0).logarithmic(true).text("Spacing"));
        ui.add(Slider::new(&mut b.stabilize, 0.0..=0.97).text("StreamLine"));
        ui.collapsing("Shape & texture", |ui| {
            ui.add(Slider::new(&mut b.roundness, 0.05..=1.0).text("Roundness"));
            ui.add(Slider::new(&mut b.angle, -90.0..=90.0).text("Angle°"));
            ui.add(Slider::new(&mut b.grain, 0.0..=1.0).text("Grain"));
            ui.add(Slider::new(&mut b.grain_scale, 0.2..=6.0).text("Grain scale"));
            ui.add(Slider::new(&mut b.scatter, 0.0..=2.0).text("Scatter"));
            ui.add(Slider::new(&mut b.size_jitter, 0.0..=1.0).text("Size jitter"));
        });
        ui.collapsing("Dynamics", |ui| {
            ui.add(Slider::new(&mut b.taper, 0.0..=300.0).text("Start taper px"));
            ui.add(Slider::new(&mut b.pressure_size, 0.0..=1.0).text("Pressure → size"));
            ui.add(Slider::new(&mut b.pressure_opacity, 0.0..=1.0).text("Pressure → opacity"));
            ui.add(Slider::new(&mut b.smudge_strength, 0.0..=0.98).text("Smudge strength"));
        });
        ui.checkbox(&mut self.speed_pressure, "Simulate pressure from speed (mouse)");
        ui.horizontal(|ui| {
            if ui.button("Reset brush").clicked() {
                let i = self.brush_idx[slot];
                let name = self.brushes[i].name.clone();
                if let Some(orig) = crate::brush::Brush::library().into_iter().find(|b| b.name == name) {
                    self.brushes[i] = orig;
                }
            }
            if ui.button("Duplicate brush").clicked() {
                let i = self.brush_idx[slot];
                let mut b = self.brushes[i].clone();
                b.name = format!("{} copy", b.name);
                self.brushes.insert(i + 1, b);
                for s in 0..3 {
                    if self.brush_idx[s] > i {
                        self.brush_idx[s] += 1;
                    }
                }
                self.brush_idx[slot] = i + 1;
            }
        });
    }

    pub fn layers_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Layers").strong().size(13.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("🗑").on_hover_text("Delete layer").clicked() {
                    self.delete_layer();
                }
                if ui.small_button("Merge").on_hover_text("Merge down (Ctrl+E)").clicked() {
                    self.merge_down();
                }
                if ui.small_button("Dup").on_hover_text("Duplicate layer (Ctrl+J)").clicked() {
                    self.duplicate_layer();
                }
                if ui.small_button("⬇").on_hover_text("Move layer down").clicked() {
                    self.move_layer(false);
                }
                if ui.small_button("⬆").on_hover_text("Move layer up").clicked() {
                    self.move_layer(true);
                }
                if ui.small_button("➕").on_hover_text("New layer (Ctrl+Shift+N)").clicked() {
                    self.new_layer();
                }
            });
        });
        let mut changed = false;
        {
            let l = self.doc.active_layer_mut();
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("blend").width(110.0).selected_text(l.blend.name()).show_ui(ui, |ui| {
                    for m in BlendMode::ALL {
                        changed |= ui.selectable_value(&mut l.blend, m, m.name()).changed();
                    }
                });
                changed |= ui
                    .add(Slider::new(&mut l.opacity, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)))
                    .changed();
            });
            ui.horizontal(|ui| {
                changed |= ui.toggle_value(&mut l.alpha_lock, "Alpha lock").on_hover_text("Only paint where the layer already has pixels").changed();
                changed |= ui.toggle_value(&mut l.clip, "Clip").on_hover_text("Clipping mask: show only inside the layer below").changed();
                changed |= ui.toggle_value(&mut l.locked, "🔒 Lock").on_hover_text("Lock layer").changed();
            });
        }
        if changed {
            self.doc.mark_all_dirty();
            self.doc.modified = true;
        }
        ui.separator();
        let n = self.doc.layers.len();
        let mut select: Option<usize> = None;
        let mut rename: Option<usize> = None;
        let mut toggle_vis: Option<usize> = None;
        let mut ctx_action: Option<(usize, u8)> = None;
        let mut finish_rename: Option<(usize, String)> = None;
        ScrollArea::vertical().id_salt("layers").auto_shrink([false, false]).show(ui, |ui| {
            for idx in (0..n).rev() {
                let tid = self.thumb(&ctx, idx);
                let active = idx == self.doc.active;
                let fill = if active { Color32::from_rgb(40, 82, 150) } else { Color32::from_rgb(40, 41, 48) };
                let frame = Frame::none().fill(fill).rounding(6.0).inner_margin(Margin::symmetric(4.0, 3.0));
                let inner = frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let l = &self.doc.layers[idx];
                        if l.clip {
                            ui.label(RichText::new("↳").color(ACCENT));
                        }
                        let (r, _) = ui.allocate_exact_size(vec2(44.0, 34.0), Sense::hover());
                        if let Some(c) = &self.checker {
                            ui.painter().image(c.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(5.0, 4.0)), Color32::WHITE);
                        }
                        if let Some(t) = tid {
                            let aspect = self.doc.w as f32 / self.doc.h as f32;
                            let ir = if aspect > r.width() / r.height() {
                                Rect::from_center_size(r.center(), vec2(r.width(), r.width() / aspect))
                            } else {
                                Rect::from_center_size(r.center(), vec2(r.height() * aspect, r.height()))
                            };
                            ui.painter().image(t, ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_gray(90)));
                        let renaming = matches!(&self.renaming, Some((i, _)) if *i == idx);
                        if renaming {
                            if let Some((i, name)) = &mut self.renaming {
                                let re = ui.add(TextEdit::singleline(name).desired_width(110.0));
                                re.request_focus();
                                if re.lost_focus() {
                                    finish_rename = Some((*i, name.clone()));
                                }
                            }
                        } else {
                            let sub = format!("{} · {:.0}%", l.blend.name(), l.opacity * 100.0);
                            let name = if self.anim_on { format!("Frame {}  {}", idx + 1, l.name) } else { l.name.clone() };
                            ui.vertical(|ui| {
                                ui.label(RichText::new(name).color(Color32::WHITE));
                                ui.label(RichText::new(sub).small().color(Color32::from_gray(170)));
                            });
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let l = &self.doc.layers[idx];
                            let eye = if l.visible { "👁" } else { "—" };
                            if ui.add(Button::new(eye).frame(false)).on_hover_text("Show / hide").clicked() {
                                toggle_vis = Some(idx);
                            }
                            if l.locked {
                                ui.label("🔒");
                            }
                            if l.alpha_lock {
                                ui.label(RichText::new("α").color(ACCENT));
                            }
                        });
                    });
                });
                let resp = inner.response.interact(Sense::click());
                if resp.clicked() {
                    select = Some(idx);
                }
                if resp.double_clicked() {
                    rename = Some(idx);
                }
                resp.context_menu(|ui| {
                    for (k, label) in [(0u8, "Rename"), (1, "Duplicate"), (2, "Merge down"), (3, "Select contents"), (4, "Clear"), (5, "Delete")] {
                        if ui.button(label).clicked() {
                            ctx_action = Some((idx, k));
                            ui.close_menu();
                        }
                    }
                });
                ui.add_space(2.0);
            }
            Frame::none().fill(Color32::from_rgb(40, 41, 48)).rounding(6.0).inner_margin(Margin::symmetric(4.0, 3.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mut c = Color32::from_rgb(self.doc.bg_color[0], self.doc.bg_color[1], self.doc.bg_color[2]);
                    if color_picker::color_edit_button_srgba(ui, &mut c, color_picker::Alpha::Opaque).changed() {
                        self.doc.bg_color = [c.r(), c.g(), c.b()];
                        self.doc.mark_all_dirty();
                    }
                    ui.label("Background color");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let eye = if self.doc.bg_visible { "👁" } else { "—" };
                        if ui.add(Button::new(eye).frame(false)).on_hover_text("Hide for a transparent background").clicked() {
                            self.doc.bg_visible = !self.doc.bg_visible;
                            self.doc.mark_all_dirty();
                        }
                    });
                });
            });
        });
        if let Some((i, name)) = finish_rename {
            if i < self.doc.layers.len() {
                self.doc.layers[i].name = name;
            }
            self.renaming = None;
        }
        if let Some(i) = toggle_vis {
            self.doc.layers[i].visible = !self.doc.layers[i].visible;
            self.doc.mark_all_dirty();
        } else if let Some(i) = select {
            self.doc.active = i;
        }
        if let Some(i) = rename {
            self.renaming = Some((i, self.doc.layers[i].name.clone()));
        }
        if let Some((i, k)) = ctx_action {
            self.doc.active = i;
            match k {
                0 => self.renaming = Some((i, self.doc.layers[i].name.clone())),
                1 => self.duplicate_layer(),
                2 => self.merge_down(),
                3 => self.alpha_to_selection(),
                4 => self.clear_selection_area("Clear layer"),
                _ => self.delete_layer(),
            }
        }
    }

    pub fn timeline(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Animation").strong());
            if ui.button(if self.anim_playing { "⏸ Pause" } else { "▶ Play" }).clicked() {
                self.anim_playing = !self.anim_playing;
            }
            ui.add(Slider::new(&mut self.anim_fps, 1.0..=30.0).text("fps"));
            ui.add(Slider::new(&mut self.anim_onion, 0..=6).text("onion frames"));
            ui.add(Slider::new(&mut self.anim_onion_opacity, 0.05..=1.0).text("onion opacity"));
            if ui.button("+ Frame").clicked() {
                self.doc.active = self.doc.layers.len() - 1;
                self.new_layer();
            }
            if ui.button("Duplicate frame").clicked() {
                self.duplicate_layer();
            }
            if ui.button("Export GIF…").clicked() {
                self.export_gif();
            }
        });
        ScrollArea::horizontal().id_salt("frames").show(ui, |ui| {
            ui.horizontal(|ui| {
                for idx in 0..self.doc.layers.len() {
                    let tid = self.thumb(&ctx, idx);
                    let active = idx == self.doc.active;
                    let (r, resp) = ui.allocate_exact_size(vec2(64.0, 56.0), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(r, 4.0, Color32::WHITE);
                    if let Some(t) = tid {
                        p.image(t, r.shrink(3.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    p.rect_stroke(r, 4.0, Stroke::new(if active { 3.0 } else { 1.0 }, if active { ACCENT } else { Color32::from_gray(90) }));
                    p.text(r.left_bottom() + vec2(4.0, -2.0), Align2::LEFT_BOTTOM, format!("{}", idx + 1), FontId::proportional(11.0), Color32::from_gray(60));
                    if resp.clicked() {
                        self.doc.active = idx;
                    }
                }
            });
        });
    }

    pub fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status).color(Color32::from_gray(200)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(format!("{:.0}%", self.view.zoom * 100.0));
                if ui.small_button("Fit").clicked() {
                    self.needs_fit = true;
                }
                let deg = self.view.rot.to_degrees().rem_euclid(360.0);
                if deg > 0.1 && deg < 359.9 && ui.small_button(format!("⟲ {deg:.0}°")).on_hover_text("Reset rotation").clicked() {
                    self.view.rot = 0.0;
                }
                if self.view.flip {
                    ui.label(RichText::new("mirrored").color(ACCENT));
                }
                if let Some(c) = self.cursor_canvas {
                    ui.label(format!("x {:.0}  y {:.0}", c[0], c[1]));
                }
                ui.label(format!("{} layers", self.doc.layers.len()));
                if self.doc.selection.is_some() {
                    ui.label(RichText::new("selection active").color(ACCENT));
                }
            });
        });
    }
}
