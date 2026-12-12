//! Layer, selection, canvas and file actions.

use crate::app::*;
use crate::doc::{Document, IRect};
use crate::filters::Filter;
use crate::tools::{self, XForm};
use std::sync::Arc;

impl PaintApp {
    pub fn new_layer(&mut self) {
        let before = self.doc.snapshot();
        let n = self.doc.layers.len() + 1;
        let l = self.doc.make_layer(&format!("Layer {n}"));
        let at = self.doc.active + 1;
        self.doc.layers.insert(at, l);
        self.doc.active = at;
        self.doc.push_doc_change(before, "New layer");
    }

    pub fn duplicate_layer(&mut self) {
        let before = self.doc.snapshot();
        let mut l = self.doc.active_layer().clone();
        l.id = self.doc.fresh_id();
        l.name = format!("{} copy", l.name);
        let at = self.doc.active + 1;
        self.doc.layers.insert(at, l);
        self.doc.active = at;
        self.doc.push_doc_change(before, "Duplicate layer");
    }

    pub fn delete_layer(&mut self) {
        let before = self.doc.snapshot();
        if self.doc.layers.len() <= 1 {
            let (w, h) = (self.doc.w, self.doc.h);
            self.doc.layers[0].pixels = Arc::new(vec![0; w * h * 4]);
        } else {
            self.doc.layers.remove(self.doc.active);
            self.doc.active = self.doc.active.min(self.doc.layers.len() - 1);
        }
        self.doc.push_doc_change(before, "Delete layer");
    }

    pub fn merge_down(&mut self) {
        let i = self.doc.active;
        if i == 0 {
            self.set_status("There is no layer below to merge into.");
            return;
        }
        let before = self.doc.snapshot();
        let mut tmp = Document::new(self.doc.w, self.doc.h);
        let mut lower = self.doc.layers[i - 1].clone();
        let upper = self.doc.layers[i].clone();
        let lower_op = lower.opacity;
        lower.opacity = 1.0;
        let blend = lower.blend;
        tmp.layers = vec![lower, upper];
        tmp.bg_visible = false;
        let mut px = tmp.flatten_rgba(false, None);
        if lower_op < 1.0 {
            for p in px.chunks_mut(4) {
                p[3] = (p[3] as f32 * lower_op).round() as u8;
            }
        }
        self.doc.layers[i - 1].pixels = Arc::new(px);
        self.doc.layers[i - 1].opacity = 1.0;
        self.doc.layers[i - 1].blend = blend;
        self.doc.layers.remove(i);
        self.doc.active = i - 1;
        self.doc.push_doc_change(before, "Merge down");
    }

    pub fn flatten(&mut self) {
        let before = self.doc.snapshot();
        let px = self.doc.flatten_rgba(false, None);
        let mut l = self.doc.make_layer("Flattened");
        l.pixels = Arc::new(px);
        self.doc.layers = vec![l];
        self.doc.active = 0;
        self.doc.push_doc_change(before, "Flatten image");
    }

    pub fn move_layer(&mut self, up: bool) {
        let i = self.doc.active;
        let j = if up { i + 1 } else { i.wrapping_sub(1) };
        if j >= self.doc.layers.len() {
            return;
        }
        let before = self.doc.snapshot();
        self.doc.layers.swap(i, j);
        self.doc.active = j;
        self.doc.push_doc_change(before, "Reorder layers");
    }

    pub fn clear_selection_area(&mut self, label: &str) {
        let idx = self.doc.active;
        if self.doc.layers[idx].locked {
            return;
        }
        let before = self.doc.layers[idx].pixels.clone();
        let n = self.doc.w * self.doc.h;
        let sel = self.doc.selection.clone();
        let px = self.doc.layers[idx].px_mut();
        for i in 0..n {
            let s = sel.as_ref().map_or(1.0, |s| s[i] as f32 / 255.0);
            px[i * 4 + 3] = (px[i * 4 + 3] as f32 * (1.0 - s)).round() as u8;
        }
        let r = IRect::full(self.doc.w, self.doc.h);
        self.doc.mark_dirty(r);
        self.doc.push_pixels(idx, r, &before, label);
    }

    pub fn fill_selection(&mut self) {
        let m = vec![255u8; self.doc.w * self.doc.h];
        tools::fill_with_mask(&mut self.doc, &m, self.fg, 1.0, "Fill selection");
    }

    pub fn copy(&mut self) {
        let l = self.doc.active_layer();
        let mut px = (*l.pixels).clone();
        if let Some(s) = &self.doc.selection {
            for i in 0..self.doc.w * self.doc.h {
                px[i * 4 + 3] = (px[i * 4 + 3] as f32 * s[i] as f32 / 255.0).round() as u8;
            }
        }
        self.clipboard = Some((self.doc.w, self.doc.h, px));
        self.set_status("Copied.");
    }

    pub fn paste(&mut self) {
        let Some((cw, ch, data)) = self.clipboard.clone() else {
            self.set_status("Nothing to paste yet. Copy something first.");
            return;
        };
        let (w, h) = (self.doc.w, self.doc.h);
        let px = if cw == w && ch == h {
            data
        } else {
            tools::resize_canvas_buf(&data, cw, ch, w, h, (w as i64 - cw as i64) / 2, (h as i64 - ch as i64) / 2, 4)
        };
        let before = self.doc.snapshot();
        let mut l = self.doc.make_layer("Pasted");
        l.pixels = Arc::new(px);
        let at = self.doc.active + 1;
        self.doc.layers.insert(at, l);
        self.doc.active = at;
        self.doc.push_doc_change(before, "Paste");
    }

    pub fn select_all(&mut self) {
        self.doc.set_selection(Some(vec![255; self.doc.w * self.doc.h]));
    }
    pub fn deselect(&mut self) {
        if self.doc.selection.is_some() {
            self.doc.set_selection(None);
        }
    }
    pub fn invert_selection(&mut self) {
        let s: Vec<u8> = match &self.doc.selection {
            Some(s) => s.iter().map(|v| 255 - v).collect(),
            None => vec![255; self.doc.w * self.doc.h],
        };
        let s = if s.iter().all(|v| *v == 0) { None } else { Some(s) };
        self.doc.set_selection(s);
    }
    pub fn alpha_to_selection(&mut self) {
        let s: Vec<u8> = self.doc.active_layer().pixels.chunks(4).map(|p| p[3]).collect();
        let s = if s.iter().all(|v| *v == 0) { None } else { Some(s) };
        self.doc.set_selection(s);
    }

    pub fn canvas_op(&mut self, label: &str, f: impl Fn(&[u8], usize, usize, usize) -> Vec<u8>, new_size: (usize, usize)) {
        let before = self.doc.snapshot();
        let (w, h) = (self.doc.w, self.doc.h);
        for l in &mut self.doc.layers {
            l.pixels = Arc::new(f(&l.pixels, w, h, 4));
            l.version += 1;
        }
        self.doc.selection = self.doc.selection.as_ref().map(|s| f(s, w, h, 1));
        self.doc.selection_version += 1;
        self.doc.w = new_size.0;
        self.doc.h = new_size.1;
        self.doc.push_doc_change(before, label);
        self.after_resize();
    }

    pub fn flip_canvas(&mut self, horizontal: bool) {
        let (w, h) = (self.doc.w, self.doc.h);
        self.canvas_op(
            if horizontal { "Flip canvas horizontally" } else { "Flip canvas vertically" },
            move |b, w, h, bpp| tools::flip_buf(b, w, h, bpp, horizontal),
            (w, h),
        );
    }

    pub fn rotate_canvas(&mut self, cw: bool) {
        let (w, h) = (self.doc.w, self.doc.h);
        self.canvas_op("Rotate canvas", move |b, w, h, bpp| tools::rotate90_buf(b, w, h, bpp, cw), (h, w));
    }

    pub fn resize_canvas(&mut self, nw: usize, nh: usize, anchor: (i32, i32)) {
        let (w, h) = (self.doc.w, self.doc.h);
        let ox = match anchor.0 {
            -1 => 0,
            0 => (nw as i64 - w as i64) / 2,
            _ => nw as i64 - w as i64,
        };
        let oy = match anchor.1 {
            -1 => 0,
            0 => (nh as i64 - h as i64) / 2,
            _ => nh as i64 - h as i64,
        };
        self.canvas_op("Resize canvas", move |b, w, h, bpp| tools::resize_canvas_buf(b, w, h, nw, nh, ox, oy, bpp), (nw, nh));
    }

    pub fn scale_image(&mut self, nw: usize, nh: usize) {
        let before = self.doc.snapshot();
        let (w, h) = (self.doc.w, self.doc.h);
        for l in &mut self.doc.layers {
            l.pixels = Arc::new(tools::scale_buf(&l.pixels, w, h, nw, nh));
            l.version += 1;
        }
        self.doc.selection = None;
        self.doc.selection_version += 1;
        self.doc.w = nw;
        self.doc.h = nh;
        self.doc.push_doc_change(before, "Scale image");
        self.after_resize();
    }

    pub fn crop_to_selection(&mut self) {
        let Some(r) = self.doc.selection_bounds() else {
            self.set_status("Make a selection first, then crop to it.");
            return;
        };
        let before = self.doc.snapshot();
        let w = self.doc.w;
        for l in &mut self.doc.layers {
            l.pixels = Arc::new(crate::doc::crop(&l.pixels, w, r));
            l.version += 1;
        }
        self.doc.selection = None;
        self.doc.selection_version += 1;
        self.doc.w = r.width();
        self.doc.h = r.height();
        self.doc.push_doc_change(before, "Crop");
        self.after_resize();
    }

    pub fn quick_xform(&mut self, x: XForm, label: &str) {
        if self.doc.active_layer().locked {
            return;
        }
        self.start_lift();
        self.preview_lift(&x, true);
        if let Some(lift) = self.lift.take() {
            self.doc.push_pixels(lift.layer, IRect::full(self.doc.w, self.doc.h), &lift.orig, label);
            if let Some(sb) = &lift.sel_before {
                let m = tools::xform_mask(sb, self.doc.w, self.doc.h, lift.center, &x);
                self.doc.selection = Some(m);
                self.doc.selection_version += 1;
            }
        }
    }

    pub fn open_transform(&mut self) {
        if self.doc.active_layer().locked {
            self.set_status("This layer is locked.");
            return;
        }
        if matches!(self.dialog, Dialog::Transform { .. }) {
            return;
        }
        self.close_dialog_cancel();
        self.start_lift();
        self.dialog = Dialog::Transform { xform: XForm::default(), smooth: true, dirty: false };
        self.set_status("Free transform: drag on the canvas to move; use the panel to scale, rotate or flip.");
    }

    pub fn finish_transform(&mut self, apply: bool) {
        if let Dialog::Transform { xform, smooth, .. } = std::mem::replace(&mut self.dialog, Dialog::None) {
            if let Some(lift) = self.lift.take() {
                if apply {
                    let out = tools::apply_xform(&lift.base, &lift.lifted, self.doc.w, self.doc.h, lift.center, &xform, smooth);
                    self.doc.layers[lift.layer].pixels = Arc::new(out);
                    self.doc.push_pixels(lift.layer, IRect::full(self.doc.w, self.doc.h), &lift.orig, "Transform");
                    if let Some(sb) = &lift.sel_before {
                        let m = tools::xform_mask(sb, self.doc.w, self.doc.h, lift.center, &xform);
                        self.doc.set_selection(Some(m));
                    }
                } else {
                    self.doc.layers[lift.layer].pixels = lift.orig.clone();
                    self.doc.layers[lift.layer].version += 1;
                }
                self.doc.mark_all_dirty();
            }
        }
    }

    pub fn open_adjust(&mut self, name: &str, filter: Filter) {
        if self.doc.active_layer().locked {
            self.set_status("This layer is locked.");
            return;
        }
        self.close_dialog_cancel();
        let layer = self.doc.active;
        let orig = self.doc.layers[layer].pixels.clone();
        if !filter.has_params() {
            let out = crate::filters::apply_masked(&filter, &orig, self.doc.w, self.doc.h, self.doc.selection.as_ref(), self.doc.layers[layer].alpha_lock);
            self.doc.layers[layer].pixels = Arc::new(out);
            self.doc.push_pixels(layer, IRect::full(self.doc.w, self.doc.h), &orig, name);
            self.doc.mark_all_dirty();
            return;
        }
        self.dialog = Dialog::Adjust { name: name.into(), filter, orig, layer, preview: true, dirty: true };
    }

    pub fn apply_adjust(&mut self) {
        if let Dialog::Adjust { name, filter, orig, layer, .. } = std::mem::replace(&mut self.dialog, Dialog::None) {
            let out = crate::filters::apply_masked(&filter, &orig, self.doc.w, self.doc.h, self.doc.selection.as_ref(), self.doc.layers[layer].alpha_lock);
            self.doc.layers[layer].pixels = Arc::new(out);
            self.doc.push_pixels(layer, IRect::full(self.doc.w, self.doc.h), &orig, &name);
            self.doc.mark_all_dirty();
        }
    }

    pub fn close_dialog_cancel(&mut self) {
        match std::mem::replace(&mut self.dialog, Dialog::None) {
            Dialog::Adjust { orig, layer, .. } => {
                if layer < self.doc.layers.len() {
                    self.doc.layers[layer].pixels = orig;
                    self.doc.layers[layer].version += 1;
                    self.doc.mark_all_dirty();
                }
            }
            Dialog::Transform { xform, smooth, dirty } => {
                self.dialog = Dialog::Transform { xform, smooth, dirty };
                self.finish_transform(false);
            }
            _ => {}
        }
    }

    pub fn undo(&mut self) {
        if !matches!(self.dialog, Dialog::None) {
            self.close_dialog_cancel();
        }
        match self.doc.undo() {
            Some(l) => self.set_status(format!("Undid: {l}")),
            None => self.set_status("Nothing to undo."),
        }
        self.after_resize();
    }

    pub fn redo(&mut self) {
        match self.doc.redo() {
            Some(l) => self.set_status(format!("Redid: {l}")),
            None => self.set_status("Nothing to redo."),
        }
        self.after_resize();
    }

    // --------------------------------------------------------------- files
    pub fn file_new(&mut self, w: usize, h: usize) {
        let mut d = Document::new(w.clamp(16, 8192), h.clamp(16, 8192));
        d.bg_color = [(self.bg[0] * 255.0) as u8, (self.bg[1] * 255.0) as u8, (self.bg[2] * 255.0) as u8];
        self.replace_doc(d);
        self.file_path = None;
        self.set_status(format!("New canvas {w} × {h}"));
    }

    pub fn file_open(&mut self) {
        #[cfg(target_os = "ios")]
        {
            self.picker = Some(crate::platform::PickFor::Open);
        }
        #[cfg(not(target_os = "ios"))]
        if let Some(path) = crate::platform::pick_file(&["fps", "png", "jpg", "jpeg", "gif", "bmp"]) {
            self.open_path(path);
        }
    }

    pub fn open_path(&mut self, path: std::path::PathBuf) {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "fps" {
            match crate::io::load_project(&path) {
                Ok(d) => {
                    self.replace_doc(d);
                    self.file_path = Some(path.clone());
                    self.set_status(format!("Opened {}", path.display()));
                }
                Err(e) => self.set_status(format!("Could not open: {e}")),
            }
        } else {
            match crate::io::load_image(&path) {
                Ok((w, h, px)) => {
                    let mut d = Document::new(w, h);
                    d.layers[0].pixels = Arc::new(px);
                    d.layers[0].name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Image").to_string();
                    self.replace_doc(d);
                    self.file_path = None;
                    self.set_status(format!("Opened image {} ({w} × {h})", path.display()));
                }
                Err(e) => self.set_status(format!("Could not open image: {e}")),
            }
        }
    }

    pub fn import_layer(&mut self) {
        #[cfg(target_os = "ios")]
        {
            self.picker = Some(crate::platform::PickFor::ImportLayer);
        }
        #[cfg(not(target_os = "ios"))]
        if let Some(path) = crate::platform::pick_file(&["png", "jpg", "jpeg", "gif", "bmp"]) {
            self.import_path(path);
        }
    }

    pub fn import_path(&mut self, path: std::path::PathBuf) {
        match crate::io::load_image(&path) {
            Ok((iw, ih, px)) => {
                let (w, h) = (self.doc.w, self.doc.h);
                let s = (w as f32 / iw as f32).min(h as f32 / ih as f32).min(1.0);
                let (nw, nh) = (((iw as f32 * s) as usize).max(1), ((ih as f32 * s) as usize).max(1));
                let scaled = if s < 1.0 { tools::scale_buf(&px, iw, ih, nw, nh) } else { px };
                let placed = tools::resize_canvas_buf(&scaled, nw, nh, w, h, (w as i64 - nw as i64) / 2, (h as i64 - nh as i64) / 2, 4);
                let before = self.doc.snapshot();
                let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported").to_string();
                let mut l = self.doc.make_layer(&name);
                l.pixels = Arc::new(placed);
                let at = self.doc.active + 1;
                self.doc.layers.insert(at, l);
                self.doc.active = at;
                self.doc.push_doc_change(before, "Import image");
            }
            Err(e) => self.set_status(format!("Could not import: {e}")),
        }
    }

    pub fn file_save(&mut self, save_as: bool) {
        let path = if save_as || self.file_path.is_none() {
            match crate::platform::save_path("Paint project", &["fps"], "painting.fps") {
                Some(p) => p,
                None => return,
            }
        } else {
            self.file_path.clone().unwrap()
        };
        match crate::io::save_project(&self.doc, &path) {
            Ok(()) => {
                self.doc.modified = false;
                self.set_status(format!("Saved {}", path.display()));
                self.file_path = Some(path);
            }
            Err(e) => self.set_status(format!("Could not save: {e}")),
        }
    }

    pub fn export_image(&mut self) {
        let Some(path) = crate::platform::save_path("Images", &["png", "jpg", "bmp"], "painting.png") else {
            return;
        };
        let px = self.doc.flatten_rgba(true, None);
        match crate::io::save_image(&px, self.doc.w, self.doc.h, &path) {
            Ok(()) => self.set_status(format!("Exported {}", path.display())),
            Err(e) => self.set_status(format!("Could not export: {e}")),
        }
    }

    pub fn export_gif(&mut self) {
        let Some(path) = crate::platform::save_path("Animated GIF", &["gif"], "animation.gif") else {
            return;
        };
        let mut frames = Vec::new();
        let (w, h) = (self.doc.w, self.doc.h);
        let s = (1024.0 / w.max(h) as f32).min(1.0);
        let (nw, nh) = (((w as f32 * s) as usize).max(1), ((h as f32 * s) as usize).max(1));
        for i in 0..self.doc.layers.len() {
            let av = crate::doc::AnimView { current: i, onion: 0, onion_opacity: 0.0, playing: true };
            let px = self.doc.flatten_rgba(true, Some(av));
            frames.push(if s < 1.0 { tools::scale_buf(&px, w, h, nw, nh) } else { px });
        }
        match crate::io::save_gif(frames, nw, nh, self.anim_fps, &path) {
            Ok(()) => self.set_status(format!("Exported animation {}", path.display())),
            Err(e) => self.set_status(format!("Could not export GIF: {e}")),
        }
    }

    pub fn place_text(&mut self) {
        let Some(p) = self.text_pos else {
            self.set_status("Click on the canvas where the text should go.");
            return;
        };
        if self.text.trim().is_empty() {
            return;
        }
        let mask = crate::io::render_text(&self.text, self.text_size, self.doc.w, self.doc.h, p[0], p[1]);
        let before = self.doc.snapshot();
        let name: String = format!("Text: {}", self.text.lines().next().unwrap_or("").chars().take(16).collect::<String>());
        let mut l = self.doc.make_layer(&name);
        let c = to_c32(self.fg);
        {
            let px = l.px_mut();
            for (i, m) in mask.iter().enumerate() {
                if *m > 0 {
                    px[i * 4] = c.r();
                    px[i * 4 + 1] = c.g();
                    px[i * 4 + 2] = c.b();
                    px[i * 4 + 3] = *m;
                }
            }
        }
        let at = self.doc.active + 1;
        self.doc.layers.insert(at, l);
        self.doc.active = at;
        self.doc.push_doc_change(before, "Add text");
        self.text_pos = None;
        self.push_history();
    }

    pub fn set_tool(&mut self, t: Tool) {
        if matches!(self.dialog, Dialog::Transform { .. }) && t != Tool::Move {
            self.finish_transform(true);
        }
        self.tool = t;
    }
}
