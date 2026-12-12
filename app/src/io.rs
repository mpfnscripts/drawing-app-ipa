//! Files: project format (layers kept), image import/export, animated GIF, text rendering.

use crate::doc::{BlendMode, Document, Layer};
use std::io::{Read, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"FPSPROJ1";

fn png_bytes(rgba: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba.to_vec()).ok_or("bad buffer")?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

pub fn save_project(doc: &Document, path: &Path) -> Result<(), String> {
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&(doc.w as u32).to_le_bytes());
    buf.extend_from_slice(&(doc.h as u32).to_le_bytes());
    buf.extend_from_slice(&doc.bg_color);
    buf.push(doc.bg_visible as u8);
    buf.extend_from_slice(&(doc.active as u32).to_le_bytes());
    buf.extend_from_slice(&(doc.layers.len() as u32).to_le_bytes());
    for l in &doc.layers {
        let name = l.name.as_bytes();
        buf.extend_from_slice(&(name.len() as u32).to_le_bytes());
        buf.extend_from_slice(name);
        buf.extend_from_slice(&l.opacity.to_le_bytes());
        buf.push(l.blend.to_u8());
        buf.push(l.visible as u8);
        buf.push(l.alpha_lock as u8);
        buf.push(l.locked as u8);
        buf.push(l.clip as u8);
        let png = png_bytes(&l.pixels, doc.w, doc.h)?;
        buf.extend_from_slice(&(png.len() as u32).to_le_bytes());
        buf.extend_from_slice(&png);
    }
    f.write_all(&buf).map_err(|e| e.to_string())
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.p + n > self.d.len() {
            return Err("file is truncated".into());
        }
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

pub fn load_project(path: &Path) -> Result<Document, String> {
    let mut data = Vec::new();
    std::fs::File::open(path).map_err(|e| e.to_string())?.read_to_end(&mut data).map_err(|e| e.to_string())?;
    let mut r = Reader { d: &data, p: 0 };
    if r.take(8)? != MAGIC {
        return Err("not a Free Paint Studio project".into());
    }
    let w = r.u32()? as usize;
    let h = r.u32()? as usize;
    let mut doc = Document::new(w, h);
    doc.layers.clear();
    let bg = r.take(3)?;
    doc.bg_color = [bg[0], bg[1], bg[2]];
    doc.bg_visible = r.u8()? != 0;
    let active = r.u32()? as usize;
    let n = r.u32()? as usize;
    for _ in 0..n {
        let nl = r.u32()? as usize;
        let name = String::from_utf8_lossy(r.take(nl)?).to_string();
        let mut l: Layer = doc.make_layer(&name);
        l.opacity = r.f32()?;
        l.blend = BlendMode::from_u8(r.u8()?);
        l.visible = r.u8()? != 0;
        l.alpha_lock = r.u8()? != 0;
        l.locked = r.u8()? != 0;
        l.clip = r.u8()? != 0;
        let pl = r.u32()? as usize;
        let png = r.take(pl)?;
        let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
        if img.width() as usize == w && img.height() as usize == h {
            l.pixels = std::sync::Arc::new(img.into_raw());
        }
        doc.layers.push(l);
    }
    if doc.layers.is_empty() {
        let l = doc.make_layer("Layer 1");
        doc.layers.push(l);
    }
    doc.active = active.min(doc.layers.len() - 1);
    doc.mark_all_dirty();
    Ok(doc)
}

pub fn load_image(path: &Path) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::open(path).map_err(|e| e.to_string())?.to_rgba8();
    Ok((img.width() as usize, img.height() as usize, img.into_raw()))
}

pub fn save_image(rgba: &[u8], w: usize, h: usize, path: &Path) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase();
    if ext == "jpg" || ext == "jpeg" || ext == "bmp" {
        // flatten onto white
        let mut rgb = Vec::with_capacity(w * h * 3);
        for p in rgba.chunks(4) {
            let a = p[3] as f32 / 255.0;
            for c in 0..3 {
                rgb.push((p[c] as f32 * a + 255.0 * (1.0 - a)).round() as u8);
            }
        }
        let img = image::RgbImage::from_raw(w as u32, h as u32, rgb).ok_or("bad buffer")?;
        img.save(path).map_err(|e| e.to_string())
    } else {
        let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba.to_vec()).ok_or("bad buffer")?;
        img.save(path).map_err(|e| e.to_string())
    }
}

pub fn save_gif(frames: Vec<Vec<u8>>, w: usize, h: usize, fps: f32, path: &Path) -> Result<(), String> {
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame};
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = GifEncoder::new_with_speed(file, 10);
    enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
    let ms = (1000.0 / fps.max(1.0)).round() as u32;
    for f in frames {
        let img = image::RgbaImage::from_raw(w as u32, h as u32, f).ok_or("bad buffer")?;
        enc.encode_frame(Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(ms, 1)))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Rasterize text into an alpha coverage mask positioned at (x, y) (top-left).
pub fn render_text(text: &str, size: f32, w: usize, h: usize, x: f32, y: f32) -> Vec<u8> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    let mut mask = vec![0u8; w * h];
    let font = match FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT) {
        Ok(f) => f,
        Err(_) => return mask,
    };
    let scale = PxScale::from(size);
    let sf = font.as_scaled(scale);
    let mut cy = y + sf.ascent();
    for line in text.lines() {
        let mut cx = x;
        let mut prev: Option<ab_glyph::GlyphId> = None;
        for ch in line.chars() {
            let gid = font.glyph_id(ch);
            if let Some(p) = prev {
                cx += sf.kern(p, gid);
            }
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(cx, cy));
            cx += sf.h_advance(gid);
            prev = Some(gid);
            if let Some(og) = font.outline_glyph(glyph) {
                let b = og.px_bounds();
                og.draw(|gx, gy, c| {
                    let px = b.min.x as i64 + gx as i64;
                    let py = b.min.y as i64 + gy as i64;
                    if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                        let i = py as usize * w + px as usize;
                        mask[i] = mask[i].max((c.clamp(0.0, 1.0) * 255.0) as u8);
                    }
                });
            }
        }
        cy += sf.height() + sf.line_gap();
    }
    mask
}
