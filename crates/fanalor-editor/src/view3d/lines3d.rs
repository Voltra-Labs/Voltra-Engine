//! World-space lines drawn with egui over the 3D view's picture: each
//! clipped to the part in front of the eye, then projected.
//!
//! Clipped before the perspective divide: a line from in front of the eye
//! to behind it projects, unclipped, to a line through the far side of the
//! screen — a frustum's edges would shoot across the view as the camera
//! passes inside them.

use fanalor_core::egui::{Color32, Painter, Pos2, Rect, Stroke};
use fanalor_render::glam::{Vec2, Vec3, Vec4};
use fanalor_render::render3d::View3D;

use super::overlays::Segment3D;

/// How far in front of the eye, in clip-space `w`, a point must be to be
/// projected.
const NEAR_W: f32 = 1.0e-4;

/// The width the lines are drawn at, points.
pub const WIDTH: f32 = 1.5;

/// The part of `a`–`b` in front of the eye, projected into `rect` through
/// `view`; `None` when all of it is behind.
pub fn project(view: &View3D, rect: Rect, a: Vec3, b: Vec3) -> Option<(Pos2, Pos2)> {
    let matrix = view.view_projection();
    let (mut p, mut q) = (matrix * a.extend(1.0), matrix * b.extend(1.0));
    if !p.is_finite() || !q.is_finite() {
        return None;
    }
    match (p.w >= NEAR_W, q.w >= NEAR_W) {
        (false, false) => return None,
        (true, true) => {}
        (true, false) => q = cut(p, q),
        (false, true) => p = cut(q, p),
    }
    let place = |clip: Vec4| {
        let ndc = Vec2::new(clip.x, clip.y) / clip.w;
        Pos2::new(
            rect.left() + (ndc.x + 1.0) * 0.5 * rect.width(),
            rect.top() + (1.0 - ndc.y) * 0.5 * rect.height(),
        )
    };
    Some((place(p), place(q)))
}

/// The point between `inside` (in front) and `outside` (behind) where `w`
/// is [`NEAR_W`].
fn cut(inside: Vec4, outside: Vec4) -> Vec4 {
    let t = (inside.w - NEAR_W) / (inside.w - outside.w);
    inside.lerp(outside, t)
}

/// Draws `segments` over `rect` through `view`.
pub fn draw(painter: &Painter, view: &View3D, rect: Rect, segments: &[Segment3D]) {
    for &(a, b, [r, g, b_, alpha]) in segments {
        if let Some((from, to)) = project(view, rect, a, b) {
            let color = Color32::from_rgba_unmultiplied(r, g, b_, alpha);
            painter.line_segment([from, to], Stroke::new(WIDTH, color));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::gizmo::screen3d::tests::looking;

    use super::*;

    fn rect() -> Rect {
        Rect::from_min_size(Pos2::ZERO, fanalor_core::egui::vec2(800.0, 600.0))
    }

    #[test]
    fn a_line_in_front_lands_where_its_ends_project() {
        let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        let (a, b) = (Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.5, -1.0));
        let (p, q) = project(&screen.view, rect(), a, b).expect("in front");
        for (drawn, point) in [(p, a), (q, b)] {
            let expected = screen.project(point).expect("in front");
            assert!((drawn.x - expected.x).abs() < 1e-3 && (drawn.y - expected.y).abs() < 1e-3);
        }
    }

    #[test]
    fn a_line_through_the_eye_plane_is_cut_where_it_crosses() {
        // From in front of the eye to behind it, straight across: the drawn
        // line keeps the front end and runs off the side it goes toward —
        // never wrapping round to the far side of the screen.
        let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        let (front, behind) = (Vec3::new(0.5, 0.0, 0.0), Vec3::new(3.0, 0.0, 9.0));
        let (p, q) = project(&screen.view, rect(), front, behind).expect("half in front");
        let expected = screen.project(front).expect("in front");
        assert!((p.x - expected.x).abs() < 1e-3);
        assert!(q.x > 800.0, "off the right edge: {}", q.x);
        assert!(project(
            &screen.view,
            rect(),
            Vec3::new(0.0, 0.0, 6.0),
            Vec3::new(1.0, 0.0, 7.0)
        )
        .is_none());
    }
}
