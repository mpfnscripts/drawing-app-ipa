//! Style, shared UI helpers and the main frame loop.

use crate::app::*;
use egui::*;

pub const ACCENT: Color32 = Color32::from_rgb(64, 150, 255);

pub fn setup_style(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = Color32::from_rgb(30, 31, 36);
    v.window_fill = Color32::from_rgb(36, 37, 43);
    v.extreme_bg_color = Color32::from_rgb(22, 22, 26);
    v.faint_bg_color = Color32::from_rgb(40, 41, 48);
    v.selection.bg_fill = Color32::from_rgb(45, 105, 200);
    v.widgets.noninteractive.bg_fill = Color32::from_rgb(36, 37, 43);
    v.widgets.inactive.bg_fill = Color32::from_rgb(48, 50, 58);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(44, 46, 54);
    v.widgets.hovered.bg_fill = Color32::from_rgb(62, 66, 78);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(58, 62, 74);
    v.widgets.active.bg_fill = Color32::from_rgb(45, 105, 200);
    v.window_rounding = Rounding::same(10.0);
    ctx.set_visuals(v);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(6.0, 5.0);
    style.spacing.button_padding = vec2(7.0, 3.0);
    style.spacing.slider_width = 130.0;
    ctx.set_style(style);
}

pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).strong().size(13.0).color(Color32::from_gray(220)));
    ui.add_space(1.0);
}

impl eframe::App for PaintApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.shortcuts(ctx);
        self.frame_logic(ctx);

        TopBottomPanel::top("menu").show(ctx, |ui| self.menu_bar(ui));
        if self.show_panels {
            TopBottomPanel::top("options")
                .frame(Frame::side_top_panel(&ctx.style()).inner_margin(Margin::symmetric(8.0, 5.0)))
                .show(ctx, |ui| self.tool_options(ui));
        }
        TopBottomPanel::bottom("status").show(ctx, |ui| self.status_bar(ui));
        if self.anim_on && self.show_panels {
            TopBottomPanel::bottom("timeline").resizable(false).show(ctx, |ui| self.timeline(ui));
        }
        if self.show_panels {
            SidePanel::left("tools").exact_width(54.0).resizable(false).show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| self.toolbar(ui));
            });
            SidePanel::right("layers").default_width(290.0).resizable(true).show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt("colorscroll")
                    .max_height(ui.available_height() * 0.55)
                    .show(ui, |ui| self.color_panel(ui));
                ui.separator();
                self.layers_panel(ui);
            });
            SidePanel::right("brushes").default_width(250.0).resizable(true).show(ctx, |ui| {
                ScrollArea::vertical().id_salt("brushscroll").show(ui, |ui| self.brush_panel(ui));
            });
        }
        CentralPanel::default().frame(Frame::none()).show(ctx, |ui| self.canvas_ui(ui));
        self.dialogs(ctx);
        self.file_picker(ctx);

        // ---- screenshot mode (--screenshot file.png)
        if let Some(path) = self.shot_path.clone() {
            self.frame += 1;
            ctx.request_repaint();
            if self.frame >= 120 && !self.shot_sent {
                self.shot_sent = true;
                ctx.send_viewport_cmd(ViewportCommand::Screenshot);
            }
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                let [w, h] = img.size;
                let mut buf = Vec::with_capacity(w * h * 4);
                for p in &img.pixels {
                    buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
                }
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Some(im) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                    if let Err(e) = im.save(&path) {
                        eprintln!("could not save screenshot: {e}");
                    }
                }
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            if self.frame > 1500 {
                eprintln!("screenshot timed out");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

impl PaintApp {
    /// In-app file list used on iPad (files live in the app's Documents folder,
    /// which you can fill from the Files app).
    fn file_picker(&mut self, ctx: &Context) {
        let Some(purpose) = self.picker else { return };
        let exts: &[&str] = match purpose {
            crate::platform::PickFor::Open => &["fps", "png", "jpg", "jpeg", "gif", "bmp"],
            crate::platform::PickFor::ImportLayer => &["png", "jpg", "jpeg", "gif", "bmp"],
        };
        let title = match purpose {
            crate::platform::PickFor::Open => "Open",
            crate::platform::PickFor::ImportLayer => "Import image as layer",
        };
        let files = crate::platform::list_documents(exts);
        let mut open = true;
        let mut chosen = None;
        Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([420.0, 480.0])
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Files app > On My iPad > Free Paint Studio. Copy images there to open them here.");
                ui.separator();
                if files.is_empty() {
                    ui.label(RichText::new("No files yet.").weak());
                }
                ScrollArea::vertical().show(ui, |ui| {
                    for f in &files {
                        let name = f.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                        if ui.add_sized([ui.available_width(), 36.0], Button::new(name)).clicked() {
                            chosen = Some(f.clone());
                        }
                    }
                });
            });
        if let Some(p) = chosen {
            self.picker = None;
            match purpose {
                crate::platform::PickFor::Open => self.open_path(p),
                crate::platform::PickFor::ImportLayer => self.import_path(p),
            }
        } else if !open {
            self.picker = None;
        }
    }
}
