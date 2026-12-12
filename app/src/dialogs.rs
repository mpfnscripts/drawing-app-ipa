//! Pop-up windows: new canvas, resize, scale, feather, adjustments, transform, help.

use crate::app::*;
use crate::filters::Filter;
use crate::tools::{self, XForm};
use crate::ui::ACCENT;
use egui::*;

impl PaintApp {
    pub fn dialogs(&mut self, ctx: &Context) {
        let mut close = false;
        let mut action: Option<Box<dyn FnOnce(&mut PaintApp)>> = None;
        let (dw, dh) = (self.doc.w as f32, self.doc.h as f32);
        match &mut self.dialog {
            Dialog::None => {}
            Dialog::NewCanvas { w, h } => {
                Window::new("New canvas").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label("Presets");
                    ui.horizontal_wrapped(|ui| {
                        for (n, pw, ph) in [
                            ("Screen 1920×1080", 1920, 1080),
                            ("Square 2048", 2048, 2048),
                            ("4K 3840×2160", 3840, 2160),
                            ("A4 300dpi", 2480, 3508),
                            ("Tablet 2732×2048", 2732, 2048),
                            ("Pixel art 128", 128, 128),
                        ] {
                            if ui.button(n).clicked() {
                                *w = pw;
                                *h = ph;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add(DragValue::new(w).range(16..=8192).prefix("Width "));
                        ui.add(DragValue::new(h).range(16..=8192).prefix("Height "));
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() {
                            let (w, h) = (*w as usize, *h as usize);
                            action = Some(Box::new(move |a| a.file_new(w, h)));
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::ResizeCanvas { w, h, anchor } => {
                Window::new("Resize canvas").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(DragValue::new(w).range(16..=8192).prefix("Width "));
                        ui.add(DragValue::new(h).range(16..=8192).prefix("Height "));
                    });
                    ui.label("Anchor");
                    Grid::new("anchor").show(ui, |ui| {
                        for y in -1..=1 {
                            for x in -1..=1 {
                                let sel = *anchor == (x, y);
                                if ui.selectable_label(sel, if sel { "●" } else { "○" }).clicked() {
                                    *anchor = (x, y);
                                }
                            }
                            ui.end_row();
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Resize").clicked() {
                            let (w, h, a) = (*w as usize, *h as usize, *anchor);
                            action = Some(Box::new(move |s| s.resize_canvas(w, h, a)));
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::ScaleImage { w, h, keep } => {
                Window::new("Scale image").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.add(DragValue::new(w).range(16..=8192).prefix("Width ")).changed() && *keep {
                            *h = ((*w as f32) * dh / dw).round() as u32;
                        }
                        if ui.add(DragValue::new(h).range(16..=8192).prefix("Height ")).changed() && *keep {
                            *w = ((*h as f32) * dw / dh).round() as u32;
                        }
                    });
                    ui.checkbox(keep, "Keep proportions");
                    ui.horizontal(|ui| {
                        if ui.button("Scale").clicked() {
                            let (w, h) = (*w as usize, *h as usize);
                            action = Some(Box::new(move |s| s.scale_image(w, h)));
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::Feather { radius } => {
                Window::new("Feather selection").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.add(Slider::new(radius, 1..=200).text("radius px"));
                    ui.horizontal(|ui| {
                        if ui.button("Feather").clicked() {
                            let r = *radius as usize;
                            action = Some(Box::new(move |s| {
                                if let Some(mut m) = s.doc.selection.clone() {
                                    tools::feather_mask(&mut m, s.doc.w, s.doc.h, (r / 2).max(1));
                                    s.doc.set_selection(Some(m));
                                } else {
                                    s.set_status("Make a selection first.");
                                }
                            }));
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::Adjust { name, filter, preview, dirty, .. } => {
                let title = name.clone();
                let mut apply = false;
                let mut cancel = false;
                Window::new(title).collapsible(false).resizable(false).anchor(Align2::RIGHT_TOP, [-560.0, 90.0]).show(ctx, |ui| {
                    let mut ch = false;
                    match filter {
                        Filter::HueSatLight { hue, sat, light } => {
                            ch |= ui.add(Slider::new(hue, -180.0..=180.0).text("Hue")).changed();
                            ch |= ui.add(Slider::new(sat, -1.0..=1.0).text("Saturation")).changed();
                            ch |= ui.add(Slider::new(light, -1.0..=1.0).text("Lightness")).changed();
                        }
                        Filter::BrightnessContrast { brightness, contrast } => {
                            ch |= ui.add(Slider::new(brightness, -1.0..=1.0).text("Brightness")).changed();
                            ch |= ui.add(Slider::new(contrast, -1.0..=1.0).text("Contrast")).changed();
                        }
                        Filter::ColorBalance { r, g, b } => {
                            ch |= ui.add(Slider::new(r, -1.0..=1.0).text("Cyan ↔ Red")).changed();
                            ch |= ui.add(Slider::new(g, -1.0..=1.0).text("Magenta ↔ Green")).changed();
                            ch |= ui.add(Slider::new(b, -1.0..=1.0).text("Yellow ↔ Blue")).changed();
                        }
                        Filter::Levels { black, white, gamma } => {
                            ch |= ui.add(Slider::new(black, 0.0..=0.95).text("Black point")).changed();
                            ch |= ui.add(Slider::new(white, 0.05..=1.0).text("White point")).changed();
                            ch |= ui.add(Slider::new(gamma, 0.1..=4.0).logarithmic(true).text("Gamma")).changed();
                        }
                        Filter::Curves { shadows, midtones, highlights } => {
                            ch |= ui.add(Slider::new(shadows, -0.5..=0.5).text("Shadows")).changed();
                            ch |= ui.add(Slider::new(midtones, -0.5..=0.5).text("Midtones")).changed();
                            ch |= ui.add(Slider::new(highlights, -0.5..=0.5).text("Highlights")).changed();
                        }
                        Filter::GradientMap { dark, light } => {
                            ui.horizontal(|ui| {
                                ui.label("Shadows");
                                ch |= ui.color_edit_button_rgb(dark).changed();
                                ui.label("Highlights");
                                ch |= ui.color_edit_button_rgb(light).changed();
                            });
                        }
                        Filter::GaussianBlur { radius } => {
                            ch |= ui.add(Slider::new(radius, 1.0..=100.0).text("Radius")).changed();
                        }
                        Filter::MotionBlur { angle, distance } => {
                            ch |= ui.add(Slider::new(angle, -180.0..=180.0).text("Angle")).changed();
                            ch |= ui.add(Slider::new(distance, 1.0..=150.0).text("Distance")).changed();
                        }
                        Filter::Sharpen { amount, radius } => {
                            ch |= ui.add(Slider::new(amount, 0.0..=3.0).text("Amount")).changed();
                            ch |= ui.add(Slider::new(radius, 1.0..=20.0).text("Radius")).changed();
                        }
                        Filter::Noise { amount, mono } => {
                            ch |= ui.add(Slider::new(amount, 0.0..=1.0).text("Amount")).changed();
                            ch |= ui.checkbox(mono, "Monochrome").changed();
                        }
                        Filter::Pixelate { size } => {
                            ch |= ui.add(Slider::new(size, 2.0..=128.0).text("Cell size")).changed();
                        }
                        Filter::Posterize { levels } => {
                            ch |= ui.add(Slider::new(levels, 2.0..=32.0).text("Levels")).changed();
                        }
                        Filter::Threshold { level } => {
                            ch |= ui.add(Slider::new(level, 0.0..=1.0).text("Level")).changed();
                        }
                        Filter::Bloom { radius, strength, threshold } => {
                            ch |= ui.add(Slider::new(radius, 1.0..=80.0).text("Radius")).changed();
                            ch |= ui.add(Slider::new(strength, 0.0..=2.0).text("Strength")).changed();
                            ch |= ui.add(Slider::new(threshold, 0.0..=1.0).text("Threshold")).changed();
                        }
                        Filter::ChromaticAberration { amount } => {
                            ch |= ui.add(Slider::new(amount, 0.0..=40.0).text("Amount")).changed();
                        }
                        Filter::Invert | Filter::Desaturate | Filter::Sepia => {}
                    }
                    ch |= ui.checkbox(preview, "Preview").changed();
                    if ch {
                        *dirty = true;
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Apply").clicked() {
                            apply = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
                if apply {
                    action = Some(Box::new(|s: &mut PaintApp| s.apply_adjust()));
                }
                if cancel {
                    action = Some(Box::new(|s: &mut PaintApp| s.close_dialog_cancel()));
                }
            }
            Dialog::Transform { xform, smooth, dirty } => {
                let mut apply = false;
                let mut cancel = false;
                Window::new("Free transform").collapsible(false).resizable(false).anchor(Align2::RIGHT_TOP, [-560.0, 90.0]).show(ctx, |ui| {
                    let mut ch = false;
                    ui.label("Drag on the canvas to move.");
                    ui.horizontal(|ui| {
                        ch |= ui.add(DragValue::new(&mut xform.dx).prefix("X ")).changed();
                        ch |= ui.add(DragValue::new(&mut xform.dy).prefix("Y ")).changed();
                    });
                    let mut s = xform.scale_x;
                    if ui.add(Slider::new(&mut s, 0.05..=8.0).logarithmic(true).text("Scale")).changed() {
                        let k = s / xform.scale_x.max(1e-4);
                        xform.scale_x = s;
                        xform.scale_y *= k;
                        ch = true;
                    }
                    ch |= ui.add(Slider::new(&mut xform.scale_x, 0.05..=8.0).logarithmic(true).text("Width")).changed();
                    ch |= ui.add(Slider::new(&mut xform.scale_y, 0.05..=8.0).logarithmic(true).text("Height")).changed();
                    ch |= ui.add(Slider::new(&mut xform.rotate_deg, -180.0..=180.0).text("Rotate°")).changed();
                    ui.horizontal(|ui| {
                        ch |= ui.toggle_value(&mut xform.flip_x, "Flip ↔").changed();
                        ch |= ui.toggle_value(&mut xform.flip_y, "Flip ↕").changed();
                        ch |= ui.checkbox(smooth, "Smooth").changed();
                    });
                    if ui.button("Reset").clicked() {
                        *xform = XForm::default();
                        ch = true;
                    }
                    if ch {
                        *dirty = true;
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Apply (Enter)").clicked() {
                            apply = true;
                        }
                        if ui.button("Cancel (Esc)").clicked() {
                            cancel = true;
                        }
                    });
                });
                if apply {
                    action = Some(Box::new(|s: &mut PaintApp| s.finish_transform(true)));
                }
                if cancel {
                    action = Some(Box::new(|s: &mut PaintApp| s.finish_transform(false)));
                }
            }
            Dialog::Shortcuts => {
                Window::new("Keyboard shortcuts").collapsible(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    Grid::new("keys").striped(true).show(ui, |ui| {
                        for (k, d) in [
                            ("B / S / E", "Brush / Smudge / Eraser"),
                            ("F / G / I", "Fill / Gradient / Eyedropper"),
                            ("M / O / L / W", "Rect / Ellipse / Lasso / Wand select"),
                            ("V / T / H", "Move / Text / Pan"),
                            ("U / R / C", "Line / Rectangle / Ellipse"),
                            ("[  ]", "Smaller / bigger brush"),
                            ("X / D", "Swap colors / reset to black & white"),
                            ("Alt + click", "Pick color while painting"),
                            ("Space + drag, middle drag", "Pan"),
                            ("Scroll / Ctrl+scroll", "Zoom / scroll"),
                            ("Shift + scroll, 4 / 6 / 5", "Rotate view / reset"),
                            ("0 / 1", "Fit / 100%"),
                            ("Shift+M", "Mirror view"),
                            ("Ctrl+Z / Ctrl+Shift+Z", "Undo / Redo"),
                            ("Ctrl+A / D / Shift+I", "Select all / deselect / invert"),
                            ("Ctrl+C / X / V", "Copy / cut / paste as new layer"),
                            ("Ctrl+T", "Free transform"),
                            ("Ctrl+J / Ctrl+E", "Duplicate layer / merge down"),
                            ("Ctrl+Shift+N", "New layer"),
                            ("Ctrl+U / Ctrl+I", "Hue-saturation / invert"),
                            ("Delete", "Clear layer or selection"),
                            ("Tab", "Hide / show panels"),
                            (", / .", "Previous / next frame (animation)"),
                            ("Hold still at stroke end", "QuickShape straight line"),
                        ] {
                            ui.label(RichText::new(k).monospace().color(ACCENT));
                            ui.label(d);
                            ui.end_row();
                        }
                    });
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            }
            Dialog::About => {
                Window::new("About").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.heading("Free Paint Studio");
                    ui.label("A free painting and drawing app: brushes, layers, blend modes,\nselections, adjustments, symmetry, animation and more.");
                    ui.label(RichText::new("Made with Rust + egui.").small());
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            }
        }
        if close {
            self.dialog = Dialog::None;
        }
        if let Some(a) = action {
            a(self);
        }
    }
}
