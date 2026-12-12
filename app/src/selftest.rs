//! Engine self-tests: run with `cargo test`.

use crate::brush::{Brush, Stroke, StrokeMode, Symmetry, SymmetrySettings};
use crate::doc::{BlendMode, Document, IRect};
use crate::filters::{self, Filter};
use crate::tools::{self, SelOp, XForm};

fn sym(mode: Symmetry) -> SymmetrySettings {
    SymmetrySettings { mode, center: [100.0, 80.0], radial_count: 6 }
}

fn stroke(doc: &mut Document, b: Brush, mode: StrokeMode, s: Symmetry) {
    let mut st = Stroke::new(doc, mode, b, [0.8, 0.1, 0.2], sym(s));
    for i in 0..60 {
        let t = i as f32 / 59.0;
        st.add_point(doc, 20.0 + t * 150.0, 40.0 + (t * 6.0).sin() * 30.0, 0.5 + t * 0.5);
    }
    st.finish(doc);
}

fn alpha_sum(doc: &Document, i: usize) -> u64 {
    doc.layers[i].pixels.chunks(4).map(|p| p[3] as u64).sum()
}

#[test]
fn every_brush_paints_and_undoes() {
    for b in Brush::library() {
        let mut d = Document::new(200, 160);
        stroke(&mut d, b.clone(), StrokeMode::Paint, Symmetry::Off);
        assert!(alpha_sum(&d, 0) > 0, "brush {} painted nothing", b.name);
        d.undo();
        assert_eq!(alpha_sum(&d, 0), 0, "undo failed for {}", b.name);
        d.redo();
        assert!(alpha_sum(&d, 0) > 0);
    }
}

#[test]
fn symmetry_eraser_smudge() {
    let lib = Brush::library();
    for s in Symmetry::ALL {
        let mut d = Document::new(200, 160);
        stroke(&mut d, lib[2].clone(), StrokeMode::Paint, s);
        let before = alpha_sum(&d, 0);
        assert!(before > 0);
        stroke(&mut d, lib[16].clone(), StrokeMode::Smudge, s);
        stroke(&mut d, lib[16].clone(), StrokeMode::Erase, s);
        assert!(alpha_sum(&d, 0) < before);
    }
}

#[test]
fn layers_composite_blend_clip() {
    let mut d = Document::new(64, 64);
    let mut l = d.make_layer("top");
    l.px_mut().iter_mut().enumerate().for_each(|(i, v)| *v = if i % 4 == 3 { 255 } else { 128 });
    for m in BlendMode::ALL {
        l.blend = m;
        l.clip = m == BlendMode::Multiply;
        d.layers.truncate(1);
        d.layers.push(l.clone());
        let px = d.flatten_rgba(true, None);
        assert_eq!(px.len(), 64 * 64 * 4);
    }
    let av = crate::doc::AnimView { current: 1, onion: 2, onion_opacity: 0.5, playing: false };
    let _ = d.flatten_rgba(true, Some(av));
}

#[test]
fn fill_select_gradient() {
    let mut d = Document::new(120, 90);
    let src = (*d.layers[0].pixels).clone();
    let region = tools::flood_region(&src, 120, 90, 5, 5, 0.1, true);
    tools::fill_with_mask(&mut d, &region, [0.0, 0.5, 1.0], 1.0, "Fill");
    assert!(alpha_sum(&d, 0) > 0);
    let m = tools::rect_mask(120, 90, [10.0, 10.0], [50.0, 40.0]);
    let s = tools::combine_selection(&d, m, SelOp::Replace);
    d.set_selection(s);
    let e = tools::ellipse_mask(120, 90, [30.0, 20.0], [90.0, 80.0]);
    let s = tools::combine_selection(&d, e, SelOp::Add);
    d.set_selection(s);
    let poly = tools::polygon_mask(120, 90, &[[5.0, 5.0], [100.0, 10.0], [60.0, 80.0]]);
    let s = tools::combine_selection(&d, poly, SelOp::Subtract);
    d.set_selection(s);
    if let Some(mut sel) = d.selection.clone() {
        tools::feather_mask(&mut sel, 120, 90, 3);
    }
    tools::gradient(&mut d, [0.0, 0.0], [120.0, 90.0], [1.0, 0.0, 0.0], Some([0.0, 0.0, 1.0]), false, 1.0);
    tools::gradient(&mut d, [60.0, 45.0], [100.0, 45.0], [1.0, 1.0, 0.0], None, true, 1.0);
    assert!(d.undo.len() >= 5);
}

#[test]
fn all_filters_run() {
    let mut d = Document::new(80, 60);
    stroke(&mut d, Brush::library()[9].clone(), StrokeMode::Paint, Symmetry::Off);
    let sel = Some(tools::rect_mask(80, 60, [0.0, 0.0], [40.0, 60.0]));
    for (name, f) in Filter::catalog() {
        let out = filters::apply_masked(&f, &d.layers[0].pixels, 80, 60, sel.as_ref(), false);
        assert_eq!(out.len(), 80 * 60 * 4, "{name}");
    }
    let _ = filters::apply(&Filter::Invert, &d.layers[0].pixels, 80, 60);
}

#[test]
fn transforms_and_canvas_ops() {
    let mut d = Document::new(100, 70);
    stroke(&mut d, Brush::library()[2].clone(), StrokeMode::Paint, Symmetry::Off);
    let px = (*d.layers[0].pixels).clone();
    let empty = vec![0u8; px.len()];
    let x = XForm { dx: 5.0, dy: -3.0, scale_x: 1.3, scale_y: 0.8, rotate_deg: 30.0, flip_x: true, flip_y: false };
    let out = tools::apply_xform(&empty, &px, 100, 70, [50.0, 35.0], &x, true);
    assert_eq!(out.len(), px.len());
    let m = tools::xform_mask(&vec![255; 100 * 70], 100, 70, [50.0, 35.0], &x);
    assert_eq!(m.len(), 100 * 70);
    let r = tools::rotate90_buf(&px, 100, 70, 4, true);
    let back = tools::rotate90_buf(&r, 70, 100, 4, false);
    assert_eq!(back, px);
    let f = tools::flip_buf(&px, 100, 70, 4, true);
    assert_eq!(tools::flip_buf(&f, 100, 70, 4, true), px);
    let big = tools::resize_canvas_buf(&px, 100, 70, 140, 90, 20, 10, 4);
    assert_eq!(big.len(), 140 * 90 * 4);
    let small = tools::scale_buf(&px, 100, 70, 30, 21);
    assert_eq!(small.len(), 30 * 21 * 4);
    let c = crate::doc::crop(&px, 100, IRect::new(10, 10, 60, 50));
    assert_eq!(c.len(), 50 * 40 * 4);
}

#[test]
fn project_roundtrip_and_text() {
    let mut d = Document::new(64, 48);
    stroke(&mut d, Brush::library()[3].clone(), StrokeMode::Paint, Symmetry::Off);
    let mut l = d.make_layer("Second");
    l.blend = BlendMode::Screen;
    l.opacity = 0.5;
    l.clip = true;
    d.layers.push(l);
    let dir = std::env::temp_dir().join("fps_selftest");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("t.fps");
    crate::io::save_project(&d, &path).unwrap();
    let back = crate::io::load_project(&path).unwrap();
    assert_eq!(back.layers.len(), 2);
    assert_eq!(back.layers[1].blend, BlendMode::Screen);
    assert!(back.layers[1].clip);
    assert_eq!(*back.layers[0].pixels, *d.layers[0].pixels);
    let png = dir.join("t.png");
    crate::io::save_image(&d.flatten_rgba(true, None), 64, 48, &png).unwrap();
    let (w, h, _) = crate::io::load_image(&png).unwrap();
    assert_eq!((w, h), (64, 48));
    let gif = dir.join("t.gif");
    crate::io::save_gif(vec![d.flatten_rgba(true, None), d.flatten_rgba(true, None)], 64, 48, 8.0, &gif).unwrap();
    let mask = crate::io::render_text("Hi", 30.0, 64, 48, 2.0, 2.0);
    assert!(mask.iter().any(|v| *v > 0));
}

#[test]
fn brush_sheet_image() {
    let lib = Brush::library();
    let (w, h) = (900usize, 60 * lib.len() + 260);
    let mut d = Document::new(w, h);
    for (i, b) in lib.iter().enumerate() {
        let mut b = b.clone();
        b.size = b.size.min(40.0);
        let mut st = Stroke::new(&d, StrokeMode::Paint, b.clone(), [0.15, 0.2, 0.55], sym(Symmetry::Off));
        let y0 = 30.0 + i as f32 * 60.0;
        for k in 0..200 {
            let t = k as f32 / 199.0;
            st.add_point(&mut d, 220.0 + t * 640.0, y0 + (t * 9.0).sin() * 14.0, (t * 3.14).sin().max(0.1));
        }
        st.finish(&mut d);
        let m = crate::io::render_text(&b.name, 22.0, w, h, 10.0, y0 - 14.0);
        let px = d.layers[0].px_mut();
        for (j, v) in m.iter().enumerate() {
            if *v > 0 {
                crate::doc::over(&mut px[j * 4..j * 4 + 4], [0.0, 0.0, 0.0], *v as f32 / 255.0);
            }
        }
    }
    // symmetry demo + smudge
    let y = (60 * lib.len()) as f32 + 120.0;
    let mut st = Stroke::new(&d, StrokeMode::Paint, lib[2].clone(), [0.8, 0.2, 0.3], SymmetrySettings { mode: Symmetry::Radial, center: [450.0, y], radial_count: 8 });
    for k in 0..100 {
        let t = k as f32 / 99.0;
        st.add_point(&mut d, 450.0 + t * 100.0, y + (t * 6.0).sin() * 40.0, 1.0);
    }
    st.finish(&mut d);
    let f = filters::apply(&Filter::HueSatLight { hue: 40.0, sat: 0.3, light: 0.0 }, &d.layers[0].pixels, w, h);
    let _ = f;
    let out = d.flatten_rgba(true, None);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shots");
    let _ = std::fs::create_dir_all(&dir);
    crate::io::save_image(&out, w, h, &dir.join("brushes.png")).unwrap();
}
