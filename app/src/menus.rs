//! Keyboard shortcuts, menu bar, tool options bar and toolbar.

use crate::app::*;
use crate::brush::Symmetry;
use crate::filters::Filter;
use crate::tools::{SelOp, XForm};
use crate::ui::ACCENT;
use egui::*;

impl PaintApp {
    pub fn shortcuts(&mut self, ctx: &Context) {
        use Key::*;
        let cmd = Modifiers::COMMAND;
        let cs = Modifiers::COMMAND | Modifiers::SHIFT;
        let sc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        if sc(cs, Z) || sc(cmd, Y) {
            self.redo();
        }
        if sc(cmd, Z) {
            self.undo();
        }
        if sc(cs, S) {
            self.file_save(true);
        }
        if sc(cmd, S) {
            self.file_save(false);
        }
        if sc(cmd, O) {
            self.file_open();
        }
        if sc(cs, N) {
            self.new_layer();
        }
        if sc(cmd, N) {
            self.dialog = Dialog::NewCanvas { w: self.doc.w as u32, h: self.doc.h as u32 };
        }
        if sc(cs, E) {
            self.export_image();
        }
        if sc(cmd, E) {
            self.merge_down();
        }
        if sc(cmd, J) {
            self.duplicate_layer();
        }
        if sc(cs, I) {
            self.invert_selection();
        }
        if sc(cmd, A) {
            self.select_all();
        }
        if sc(cmd, D) {
            self.deselect();
        }
        if sc(cmd, T) {
            self.open_transform();
        }
        if sc(cmd, U) {
            self.open_adjust("Hue / Saturation / Lightness", Filter::HueSatLight { hue: 0.0, sat: 0.0, light: 0.0 });
        }
        if sc(cmd, I) {
            self.open_adjust("Invert", Filter::Invert);
        }
        if sc(cmd, Num0) {
            self.needs_fit = true;
        }
        if sc(cmd, Num1) {
            self.view.zoom = 1.0;
        }
        if sc(cmd, Plus) || sc(cmd, Equals) {
            let c = self.view.center;
            self.view.zoom_at(c, 1.25);
        }
        if sc(cmd, Minus) {
            let c = self.view.center;
            self.view.zoom_at(c, 0.8);
        }
        let (copy, cut, paste) = ctx.input(|i| {
            let mut r = (false, false, false);
            for e in &i.events {
                match e {
                    Event::Copy => r.0 = true,
                    Event::Cut => r.1 = true,
                    Event::Paste(_) => r.2 = true,
                    _ => {}
                }
            }
            r
        });
        if ctx.wants_keyboard_input() {
            return;
        }
        if copy {
            self.copy();
        }
        if cut {
            self.copy();
            self.clear_selection_area("Cut");
        }
        if paste {
            self.paste();
        }
        let (space, mods) = ctx.input(|i| (i.key_down(Space), i.modifiers));
        self.space_pan = space;
        if mods.command || mods.alt {
            return;
        }
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if !mods.shift {
            for t in Tool::ALL {
                let k = match t.key() {
                    "B" => B,
                    "S" => S,
                    "E" => E,
                    "F" => F,
                    "I" => I,
                    "M" => M,
                    "O" => O,
                    "L" => L,
                    "W" => W,
                    "V" => V,
                    "U" => U,
                    "R" => R,
                    "C" => C,
                    "G" => G,
                    "T" => T,
                    _ => H,
                };
                if pressed(k) {
                    self.set_tool(t);
                }
            }
        }
        if pressed(X) {
            std::mem::swap(&mut self.fg, &mut self.bg);
            let fg = self.fg;
            self.set_fg(fg);
        }
        if pressed(D) && !mods.shift {
            self.set_fg([0.0, 0.0, 0.0]);
            self.bg = [1.0, 1.0, 1.0];
        }
        if pressed(OpenBracket) {
            let b = self.cur_brush_mut();
            b.size = (b.size / 1.15).max(1.0);
        }
        if pressed(CloseBracket) {
            let b = self.cur_brush_mut();
            b.size = (b.size * 1.15).min(1000.0);
        }
        if pressed(Delete) || pressed(Backspace) {
            self.clear_selection_area("Clear");
        }
        if pressed(Tab) {
            self.show_panels = !self.show_panels;
        }
        if pressed(Escape) {
            if matches!(self.dialog, Dialog::None) {
                self.deselect();
                self.text_pos = None;
            } else {
                self.close_dialog_cancel();
            }
        }
        if pressed(Enter) {
            if matches!(self.dialog, Dialog::Transform { .. }) {
                self.finish_transform(true);
            } else if self.tool == Tool::Text && self.text_pos.is_some() {
                self.place_text();
            }
        }
        if pressed(Num4) {
            let c = self.view.center;
            self.view.rotate_at(c, -15f32.to_radians());
        }
        if pressed(Num6) {
            let c = self.view.center;
            self.view.rotate_at(c, 15f32.to_radians());
        }
        if pressed(Num5) {
            self.view.rot = 0.0;
        }
        if pressed(Num0) {
            self.needs_fit = true;
        }
        if pressed(Num1) {
            self.view.zoom = 1.0;
        }
        if mods.shift && pressed(M) {
            self.view.flip = !self.view.flip;
        }
        if pressed(Comma) && self.anim_on {
            self.doc.active = self.doc.active.saturating_sub(1);
        }
        if pressed(Period) && self.anim_on {
            self.doc.active = (self.doc.active + 1).min(self.doc.layers.len() - 1);
        }
    }

    pub fn menu_bar(&mut self, ui: &mut Ui) {
        menu::bar(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            crate::icons::paint_tool_icon(ui.painter(), r, Tool::Brush, ACCENT);
            ui.label(RichText::new("Free Paint Studio").strong().color(ACCENT));
            ui.separator();
            ui.menu_button("File", |ui| {
                if ui.button("New canvas…          Ctrl+N").clicked() {
                    self.dialog = Dialog::NewCanvas { w: self.doc.w as u32, h: self.doc.h as u32 };
                    ui.close_menu();
                }
                if ui.button("Open…                Ctrl+O").clicked() {
                    ui.close_menu();
                    self.file_open();
                }
                if ui.button("Import image as layer…").clicked() {
                    ui.close_menu();
                    self.import_layer();
                }
                ui.separator();
                if ui.button("Save project         Ctrl+S").clicked() {
                    ui.close_menu();
                    self.file_save(false);
                }
                if ui.button("Save project as…     Ctrl+Shift+S").clicked() {
                    ui.close_menu();
                    self.file_save(true);
                }
                ui.separator();
                if ui.button("Export PNG / JPG…    Ctrl+Shift+E").clicked() {
                    ui.close_menu();
                    self.export_image();
                }
                if ui.button("Export animated GIF…").clicked() {
                    ui.close_menu();
                    self.export_gif();
                }
                #[cfg(not(target_os = "ios"))]
                {
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.add_enabled(!self.doc.undo.is_empty(), Button::new("Undo   Ctrl+Z")).clicked() {
                    self.undo();
                    ui.close_menu();
                }
                if ui.add_enabled(!self.doc.redo.is_empty(), Button::new("Redo   Ctrl+Shift+Z")).clicked() {
                    self.redo();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Cut    Ctrl+X").clicked() {
                    self.copy();
                    self.clear_selection_area("Cut");
                    ui.close_menu();
                }
                if ui.button("Copy   Ctrl+C").clicked() {
                    self.copy();
                    ui.close_menu();
                }
                if ui.button("Paste  Ctrl+V").clicked() {
                    self.paste();
                    ui.close_menu();
                }
                if ui.button("Clear  Delete").clicked() {
                    self.clear_selection_area("Clear");
                    ui.close_menu();
                }
                if ui.button("Fill with color").clicked() {
                    self.fill_selection();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Free transform…  Ctrl+T").clicked() {
                    self.open_transform();
                    ui.close_menu();
                }
                if ui.button("Flip layer horizontally").clicked() {
                    self.quick_xform(XForm { flip_x: true, ..Default::default() }, "Flip layer");
                    ui.close_menu();
                }
                if ui.button("Flip layer vertically").clicked() {
                    self.quick_xform(XForm { flip_y: true, ..Default::default() }, "Flip layer");
                    ui.close_menu();
                }
                if ui.button("Rotate layer 90°").clicked() {
                    self.quick_xform(XForm { rotate_deg: 90.0, ..Default::default() }, "Rotate layer");
                    ui.close_menu();
                }
            });
            ui.menu_button("Canvas", |ui| {
                if ui.button("Resize canvas…").clicked() {
                    self.dialog = Dialog::ResizeCanvas { w: self.doc.w as u32, h: self.doc.h as u32, anchor: (0, 0) };
                    ui.close_menu();
                }
                if ui.button("Scale image…").clicked() {
                    self.dialog = Dialog::ScaleImage { w: self.doc.w as u32, h: self.doc.h as u32, keep: true };
                    ui.close_menu();
                }
                if ui.button("Crop to selection").clicked() {
                    self.crop_to_selection();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Flip canvas horizontally").clicked() {
                    self.flip_canvas(true);
                    ui.close_menu();
                }
                if ui.button("Flip canvas vertically").clicked() {
                    self.flip_canvas(false);
                    ui.close_menu();
                }
                if ui.button("Rotate canvas 90° clockwise").clicked() {
                    self.rotate_canvas(true);
                    ui.close_menu();
                }
                if ui.button("Rotate canvas 90° counter-clockwise").clicked() {
                    self.rotate_canvas(false);
                    ui.close_menu();
                }
            });
            ui.menu_button("Layer", |ui| {
                if ui.button("New layer        Ctrl+Shift+N").clicked() {
                    self.new_layer();
                    ui.close_menu();
                }
                if ui.button("Duplicate layer  Ctrl+J").clicked() {
                    self.duplicate_layer();
                    ui.close_menu();
                }
                if ui.button("Delete layer").clicked() {
                    self.delete_layer();
                    ui.close_menu();
                }
                if ui.button("Merge down       Ctrl+E").clicked() {
                    self.merge_down();
                    ui.close_menu();
                }
                if ui.button("Flatten image").clicked() {
                    self.flatten();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Move layer up").clicked() {
                    self.move_layer(true);
                    ui.close_menu();
                }
                if ui.button("Move layer down").clicked() {
                    self.move_layer(false);
                    ui.close_menu();
                }
                ui.separator();
                let mut ch = false;
                {
                    let l = self.doc.active_layer_mut();
                    ch |= ui.checkbox(&mut l.clip, "Clipping mask (clip to layer below)").changed();
                    ch |= ui.checkbox(&mut l.alpha_lock, "Alpha lock (paint only where pixels exist)").changed();
                    ch |= ui.checkbox(&mut l.locked, "Lock layer").changed();
                }
                if ch {
                    self.doc.mark_all_dirty();
                }
                if ui.button("Select layer contents").clicked() {
                    self.alpha_to_selection();
                    ui.close_menu();
                }
            });
            ui.menu_button("Select", |ui| {
                if ui.button("Select all   Ctrl+A").clicked() {
                    self.select_all();
                    ui.close_menu();
                }
                if ui.button("Deselect     Ctrl+D").clicked() {
                    self.deselect();
                    ui.close_menu();
                }
                if ui.button("Invert       Ctrl+Shift+I").clicked() {
                    self.invert_selection();
                    ui.close_menu();
                }
                if ui.button("Feather…").clicked() {
                    self.dialog = Dialog::Feather { radius: 8 };
                    ui.close_menu();
                }
                if ui.button("Select layer contents").clicked() {
                    self.alpha_to_selection();
                    ui.close_menu();
                }
            });
            ui.menu_button("Adjustments", |ui| {
                for (name, f) in Filter::catalog() {
                    let label = if f.has_params() { format!("{name}…") } else { name.to_string() };
                    if ui.button(label).clicked() {
                        self.open_adjust(name, f);
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("View", |ui| {
                if ui.button("Fit to window        0").clicked() {
                    self.needs_fit = true;
                    ui.close_menu();
                }
                if ui.button("Actual pixels 100%   1").clicked() {
                    self.view.zoom = 1.0;
                    ui.close_menu();
                }
                if ui.button("Rotate view left     4").clicked() {
                    let c = self.view.center;
                    self.view.rotate_at(c, -15f32.to_radians());
                }
                if ui.button("Rotate view right    6").clicked() {
                    let c = self.view.center;
                    self.view.rotate_at(c, 15f32.to_radians());
                }
                if ui.button("Reset rotation       5").clicked() {
                    self.view.rot = 0.0;
                    ui.close_menu();
                }
                ui.checkbox(&mut self.view.flip, "Mirror view (Shift+M)");
                ui.separator();
                ui.checkbox(&mut self.show_grid, "Show grid");
                ui.add(Slider::new(&mut self.grid_size, 8.0..=512.0).text("grid size"));
                ui.separator();
                ui.label("Drawing guide (symmetry)");
                self.symmetry_ui(ui, "symview");
                ui.separator();
                ui.checkbox(&mut self.show_panels, "Show panels (Tab)");
            });
            ui.menu_button("Animation", |ui| {
                if ui.checkbox(&mut self.anim_on, "Animation assist (each layer is a frame)").changed() {
                    self.doc.mark_all_dirty();
                }
                if ui.button(if self.anim_playing { "Pause" } else { "Play" }).clicked() {
                    self.anim_on = true;
                    self.anim_playing = !self.anim_playing;
                }
                ui.add(Slider::new(&mut self.anim_fps, 1.0..=30.0).text("frames per second"));
                ui.add(Slider::new(&mut self.anim_onion, 0..=6).text("onion skin frames"));
                ui.add(Slider::new(&mut self.anim_onion_opacity, 0.05..=1.0).text("onion opacity"));
                if ui.button("Export animated GIF…").clicked() {
                    ui.close_menu();
                    self.export_gif();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Keyboard shortcuts").clicked() {
                    self.dialog = Dialog::Shortcuts;
                    ui.close_menu();
                }
                if ui.button("About").clicked() {
                    self.dialog = Dialog::About;
                    ui.close_menu();
                }
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!self.doc.redo.is_empty(), Button::new("⟳ Redo")).on_hover_text("Redo (Ctrl+Shift+Z)").clicked() {
                    self.redo();
                }
                if ui.add_enabled(!self.doc.undo.is_empty(), Button::new("⟲ Undo")).on_hover_text("Undo (Ctrl+Z)").clicked() {
                    self.undo();
                }
                ui.separator();
                let title = match &self.file_path {
                    Some(p) => p.file_name().and_then(|s| s.to_str()).unwrap_or("painting").to_string(),
                    None => "Untitled".to_string(),
                };
                let star = if self.doc.modified { " •" } else { "" };
                ui.label(RichText::new(format!("{title}{star}  —  {} × {}", self.doc.w, self.doc.h)).color(Color32::from_gray(170)));
            });
        });
    }

    pub fn symmetry_ui(&mut self, ui: &mut Ui, id: &str) {
        ComboBox::from_id_salt(id).selected_text(format!("Symmetry: {}", self.sym.mode.name())).show_ui(ui, |ui| {
            for m in Symmetry::ALL {
                ui.selectable_value(&mut self.sym.mode, m, m.name());
            }
        });
        if self.sym.mode == Symmetry::Radial {
            ui.add(Slider::new(&mut self.sym.radial_count, 2..=24).text("spokes"));
        }
        if self.sym.mode != Symmetry::Off && ui.small_button("Center guide").clicked() {
            self.sym.center = [self.doc.w as f32 / 2.0, self.doc.h as f32 / 2.0];
        }
    }

    pub fn tool_options(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            crate::icons::paint_tool_icon(ui.painter(), r, self.tool, Color32::WHITE);
            ui.label(RichText::new(self.tool.name()).strong());
            ui.separator();
            match self.tool {
                Tool::Brush | Tool::Eraser | Tool::Smudge | Tool::Line | Tool::Rect | Tool::Ellipse => {
                    let name = self.cur_brush().name.clone();
                    ui.label(RichText::new(name).color(ACCENT));
                    let tool = self.tool;
                    let b = self.cur_brush_mut();
                    ui.add(Slider::new(&mut b.size, 1.0..=500.0).logarithmic(true).text("size"));
                    ui.add(Slider::new(&mut b.opacity, 0.01..=1.0).text("opacity"));
                    if matches!(tool, Tool::Brush | Tool::Eraser | Tool::Smudge) {
                        ui.add(Slider::new(&mut b.stabilize, 0.0..=0.97).text("streamline"));
                    }
                    if tool == Tool::Smudge {
                        ui.add(Slider::new(&mut b.smudge_strength, 0.0..=0.98).text("strength"));
                    }
                    if matches!(tool, Tool::Rect | Tool::Ellipse) {
                        ui.checkbox(&mut self.shape_fill, "Filled");
                    }
                    if tool == Tool::Brush {
                        ui.checkbox(&mut self.quickshape_on, "QuickShape")
                            .on_hover_text("Hold still at the end of a stroke to turn it into a straight line");
                    }
                    self.symmetry_ui(ui, "symopt");
                }
                Tool::Fill => {
                    ui.add(Slider::new(&mut self.fill_tol, 0.0..=1.0).text("threshold"));
                    ui.checkbox(&mut self.fill_contig, "Contiguous");
                    ui.checkbox(&mut self.sample_all, "Sample all layers");
                }
                Tool::Eyedropper => {
                    ui.label("Click the canvas to pick a color (or hold Alt with a brush).");
                }
                Tool::SelectRect | Tool::SelectEllipse | Tool::SelectLasso | Tool::SelectWand => {
                    for (op, n) in [(SelOp::Replace, "Replace"), (SelOp::Add, "Add"), (SelOp::Subtract, "Subtract"), (SelOp::Intersect, "Intersect")] {
                        ui.selectable_value(&mut self.sel_op, op, n);
                    }
                    if self.tool == Tool::SelectWand {
                        ui.add(Slider::new(&mut self.wand_tol, 0.0..=1.0).text("threshold"));
                        ui.checkbox(&mut self.fill_contig, "Contiguous");
                        ui.checkbox(&mut self.sample_all, "Sample all layers");
                    }
                    ui.separator();
                    if ui.button("All").clicked() {
                        self.select_all();
                    }
                    if ui.button("None").clicked() {
                        self.deselect();
                    }
                    if ui.button("Invert").clicked() {
                        self.invert_selection();
                    }
                    if ui.button("Feather…").clicked() {
                        self.dialog = Dialog::Feather { radius: 8 };
                    }
                }
                Tool::Move => {
                    ui.label("Drag to move the layer (or the selection).");
                    if ui.button("Free transform…").clicked() {
                        self.open_transform();
                    }
                    if ui.button("Flip ↔").clicked() {
                        self.quick_xform(XForm { flip_x: true, ..Default::default() }, "Flip layer");
                    }
                    if ui.button("Flip ↕").clicked() {
                        self.quick_xform(XForm { flip_y: true, ..Default::default() }, "Flip layer");
                    }
                    if ui.button("Rotate 90°").clicked() {
                        self.quick_xform(XForm { rotate_deg: 90.0, ..Default::default() }, "Rotate layer");
                    }
                }
                Tool::Gradient => {
                    ui.checkbox(&mut self.grad_radial, "Radial");
                    ui.checkbox(&mut self.grad_transparent, "Fade to transparent");
                    ui.label("Drag across the canvas: main color → second color.");
                }
                Tool::Text => {
                    ui.add(TextEdit::singleline(&mut self.text).desired_width(200.0).hint_text("Your text"));
                    ui.add(Slider::new(&mut self.text_size, 8.0..=400.0).logarithmic(true).text("size"));
                    if ui.add_enabled(self.text_pos.is_some(), Button::new("Place text")).clicked() {
                        self.place_text();
                    }
                    if self.text_pos.is_none() {
                        ui.label("Click the canvas to position the text.");
                    }
                }
                Tool::Pan => {
                    ui.label("Drag to move around. Scroll to zoom, Shift+scroll to rotate.");
                    if ui.button("Fit").clicked() {
                        self.needs_fit = true;
                    }
                }
            }
        });
    }

    pub fn toolbar(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            for (i, t) in Tool::ALL.iter().enumerate() {
                if i == 6 || i == 10 || i == 11 || i == 14 {
                    ui.separator();
                }
                let sel = self.tool == *t;
                let (r, resp) = ui.allocate_exact_size(vec2(40.0, 32.0), Sense::click());
                let bg = if sel {
                    Color32::from_rgb(45, 105, 200)
                } else if resp.hovered() {
                    Color32::from_rgb(58, 62, 74)
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(r, 6.0, bg);
                let col = if sel { Color32::WHITE } else { Color32::from_gray(205) };
                crate::icons::paint_tool_icon(ui.painter(), Rect::from_center_size(r.center(), vec2(24.0, 24.0)), *t, col);
                if resp.on_hover_text(format!("{} ({})", t.name(), t.key())).clicked() {
                    self.set_tool(*t);
                }
            }
            ui.add_space(8.0);
            let b = self.cur_brush_mut();
            ui.label(RichText::new("Size").small());
            ui.add(Slider::new(&mut b.size, 1.0..=500.0).logarithmic(true).vertical().show_value(false));
            ui.label(RichText::new(format!("{:.0}", b.size)).small());
            ui.add_space(4.0);
            ui.label(RichText::new("Opac.").small());
            ui.add(Slider::new(&mut b.opacity, 0.01..=1.0).vertical().show_value(false));
            ui.label(RichText::new(format!("{:.0}%", b.opacity * 100.0)).small());
            ui.add_space(8.0);
            let (r, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
            let p = ui.painter();
            let bgr = Rect::from_min_size(r.min + vec2(14.0, 14.0), vec2(24.0, 24.0));
            let fgr = Rect::from_min_size(r.min + vec2(2.0, 2.0), vec2(24.0, 24.0));
            p.rect_filled(bgr, 4.0, to_c32(self.bg));
            p.rect_stroke(bgr, 4.0, Stroke::new(1.0, Color32::from_gray(140)));
            p.rect_filled(fgr, 4.0, to_c32(self.fg));
            p.rect_stroke(fgr, 4.0, Stroke::new(1.5, Color32::WHITE));
            if resp.on_hover_text("Main / second color. Click to swap (X)").clicked() {
                std::mem::swap(&mut self.fg, &mut self.bg);
                let fg = self.fg;
                self.set_fg(fg);
            }
        });
    }
}
