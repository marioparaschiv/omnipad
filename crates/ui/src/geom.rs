//! Small vector helpers shared by glyphs, silhouettes and instruments.

use rune::{Color, LineCap, LineJoin, Shape, StrokeStyle};

/// Points around a circle, clockwise in y-down space.
pub fn circle_pts(cx: f32, cy: f32, r: f32) -> Vec<[f32; 2]> {
    let steps = ((r * 1.6) as usize).clamp(24, 96);
    (0..steps)
        .map(|i| {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

pub fn round() -> StrokeStyle {
    StrokeStyle::new()
        .with_cap(LineCap::Round)
        .with_join(LineJoin::Round)
}

pub fn disc(s: Shape, c: [f32; 2], r: f32, color: Color) -> Shape {
    s.fill(circle_pts(c[0], c[1], r), color)
}

pub fn ring(s: Shape, c: [f32; 2], r: f32, width: f32, color: Color) -> Shape {
    s.stroke_styled(circle_pts(c[0], c[1], r), true, width, round(), color)
}

pub fn dashed_ring(
    s: Shape,
    c: [f32; 2],
    r: f32,
    width: f32,
    dash: [f32; 2],
    color: Color,
) -> Shape {
    let style = StrokeStyle::new()
        .with_cap(LineCap::Butt)
        .with_dash_array(dash);
    s.stroke_styled(circle_pts(c[0], c[1], r), true, width, style, color)
}

pub fn polyline(s: Shape, pts: Vec<[f32; 2]>, width: f32, color: Color) -> Shape {
    s.stroke_styled(pts, false, width, round(), color)
}

pub fn closed(s: Shape, pts: Vec<[f32; 2]>, width: f32, color: Color) -> Shape {
    s.stroke_styled(pts, true, width, round(), color)
}

pub fn seg(s: Shape, a: [f32; 2], b: [f32; 2], width: f32, color: Color) -> Shape {
    s.line(a, b, width, LineCap::Round, color)
}

/// An arc from angle `a0` to `a1` (radians, 0 = +x, clockwise in y-down space).
pub fn arc_pts(c: [f32; 2], r: f32, a0: f32, a1: f32) -> Vec<[f32; 2]> {
    let steps = (((a1 - a0).abs() * r / 2.0) as usize).clamp(6, 96);
    (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / steps as f32;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}
