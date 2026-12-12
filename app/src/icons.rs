//! Hand-drawn vector tool icons (no font glyphs needed).

use crate::app::Tool;
use egui::*;

pub fn paint_tool_icon(p: &Painter, r: Rect, tool: Tool, col: Color32) {
    let s = r.width().min(r.height());
    let c = r.center();
    let pt = |x: f32, y: f32| pos2(c.x + (x - 0.5) * s, c.y + (y - 0.5) * s);
    let st = Stroke::new((s * 0.07).max(1.4), col);
    let thin = Stroke::new((s * 0.05).max(1.0), col);
    match tool {
        Tool::Brush => {
            p.line_segment([pt(0.82, 0.16), pt(0.46, 0.52)], Stroke::new(s * 0.1, col));
            p.add(Shape::convex_polygon(vec![pt(0.46, 0.44), pt(0.56, 0.54), pt(0.4, 0.74), pt(0.2, 0.84), pt(0.28, 0.62)], col, Stroke::NONE));
        }
        Tool::Smudge => {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    pt(0.15 + t * 0.7, 0.62 + (t * 6.28).sin() * 0.1)
                })
                .collect();
            p.add(Shape::line(pts, st));
            p.circle_filled(pt(0.7, 0.3), s * 0.12, col);
            p.line_segment([pt(0.7, 0.3), pt(0.62, 0.52)], Stroke::new(s * 0.12, col));
        }
        Tool::Eraser => {
            let poly = vec![pt(0.18, 0.62), pt(0.52, 0.28), pt(0.82, 0.58), pt(0.5, 0.88)];
            p.add(Shape::closed_line(poly, st));
            p.add(Shape::convex_polygon(vec![pt(0.52, 0.28), pt(0.82, 0.58), pt(0.66, 0.74), pt(0.36, 0.44)], col, Stroke::NONE));
            p.line_segment([pt(0.15, 0.88), pt(0.85, 0.88)], thin);
        }
        Tool::Fill => {
            let poly = vec![pt(0.2, 0.42), pt(0.48, 0.16), pt(0.76, 0.44), pt(0.48, 0.72)];
            p.add(Shape::closed_line(poly, st));
            p.add(Shape::convex_polygon(vec![pt(0.2, 0.42), pt(0.76, 0.44), pt(0.48, 0.72)], col, Stroke::NONE));
            p.circle_filled(pt(0.8, 0.74), s * 0.09, col);
            p.add(Shape::convex_polygon(vec![pt(0.8, 0.56), pt(0.88, 0.72), pt(0.72, 0.72)], col, Stroke::NONE));
        }
        Tool::Eyedropper => {
            p.line_segment([pt(0.2, 0.8), pt(0.62, 0.38)], Stroke::new(s * 0.1, col));
            p.circle_filled(pt(0.72, 0.28), s * 0.15, col);
            p.line_segment([pt(0.5, 0.3), pt(0.7, 0.5)], st);
            p.circle_filled(pt(0.17, 0.83), s * 0.05, col);
        }
        Tool::SelectRect => {
            let rr = Rect::from_min_max(pt(0.15, 0.22), pt(0.85, 0.78));
            let pts = vec![rr.left_top(), rr.right_top(), rr.right_bottom(), rr.left_bottom(), rr.left_top()];
            p.extend(Shape::dashed_line(&pts, thin, s * 0.1, s * 0.07));
        }
        Tool::SelectEllipse => {
            let pts: Vec<Pos2> = (0..=40)
                .map(|i| {
                    let a = i as f32 / 40.0 * std::f32::consts::TAU;
                    pt(0.5 + a.cos() * 0.36, 0.5 + a.sin() * 0.28)
                })
                .collect();
            p.extend(Shape::dashed_line(&pts, thin, s * 0.1, s * 0.07));
        }
        Tool::SelectLasso => {
            let pts: Vec<Pos2> = (0..=40)
                .map(|i| {
                    let a = i as f32 / 40.0 * std::f32::consts::TAU;
                    let w = 1.0 + (a * 3.0).sin() * 0.12;
                    pt(0.5 + a.cos() * 0.34 * w, 0.42 + a.sin() * 0.24 * w)
                })
                .collect();
            p.extend(Shape::dashed_line(&pts, thin, s * 0.1, s * 0.07));
            p.add(Shape::line(vec![pt(0.3, 0.6), pt(0.26, 0.76), pt(0.36, 0.86)], thin));
        }
        Tool::SelectWand => {
            p.line_segment([pt(0.18, 0.84), pt(0.58, 0.44)], Stroke::new(s * 0.09, col));
            let cc = pt(0.7, 0.3);
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4 * 2.0;
                let d = vec2(a.cos(), a.sin()) * s * 0.2;
                p.line_segment([cc - d, cc + d], thin);
            }
            p.circle_filled(cc, s * 0.06, col);
            p.circle_filled(pt(0.86, 0.6), s * 0.035, col);
            p.circle_filled(pt(0.42, 0.18), s * 0.035, col);
        }
        Tool::Move => {
            p.line_segment([pt(0.5, 0.12), pt(0.5, 0.88)], st);
            p.line_segment([pt(0.12, 0.5), pt(0.88, 0.5)], st);
            let a = s * 0.12;
            for (tip, dir) in [(pt(0.5, 0.1), vec2(0.0, 1.0)), (pt(0.5, 0.9), vec2(0.0, -1.0)), (pt(0.1, 0.5), vec2(1.0, 0.0)), (pt(0.9, 0.5), vec2(-1.0, 0.0))] {
                let n = vec2(-dir.y, dir.x);
                p.add(Shape::convex_polygon(vec![tip, tip + dir * a + n * a, tip + dir * a - n * a], col, Stroke::NONE));
            }
        }
        Tool::Line => {
            p.line_segment([pt(0.2, 0.8), pt(0.8, 0.2)], st);
            p.circle_filled(pt(0.2, 0.8), s * 0.07, col);
            p.circle_filled(pt(0.8, 0.2), s * 0.07, col);
        }
        Tool::Rect => {
            p.rect_stroke(Rect::from_min_max(pt(0.18, 0.24), pt(0.82, 0.76)), 1.0, st);
        }
        Tool::Ellipse => {
            p.circle_stroke(c, s * 0.32, st);
        }
        Tool::Gradient => {
            let rr = Rect::from_min_max(pt(0.15, 0.2), pt(0.85, 0.8));
            let mut m = Mesh::default();
            m.colored_vertex(rr.left_top(), col);
            m.colored_vertex(rr.right_top(), Color32::TRANSPARENT);
            m.colored_vertex(rr.right_bottom(), Color32::TRANSPARENT);
            m.colored_vertex(rr.left_bottom(), col);
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(Shape::mesh(m));
            p.rect_stroke(rr, 1.0, thin);
        }
        Tool::Text => {
            p.text(c, Align2::CENTER_CENTER, "T", FontId::proportional(s * 0.8), col);
        }
        Tool::Pan => {
            p.text(c, Align2::CENTER_CENTER, "✋", FontId::proportional(s * 0.7), col);
        }
    }
}
