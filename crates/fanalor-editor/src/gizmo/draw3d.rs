//! The 3D gizmo drawn with egui over the view's picture: what a
//! [`Layout3D`] says, in the 2D gizmo's colours, the handle under the
//! pointer lit.
//!
//! Over the picture rather than in it, as the icons and the axis widget
//! are: a handle is a screen-space target, always on top and never
//! hidden behind the mesh it moves (every engine draws its gizmo last).

use fanalor_core::egui::{Color32, Painter, Pos2, Shape, Stroke};
use fanalor_render::glam::Vec2;

use super::handle::{CENTRE_HALF, LINE_WIDTH, RING_RADIUS, TIP_HALF};
use super::handle3d::{Axis3, Handle3D};
use super::layout3d::{Layout3D, VIEW_RING_RADIUS};
use super::shape::{CENTRE_COLOR, RING_COLOR, X_COLOR, Y_COLOR};
use crate::tool::Tool;

/// The handle under the pointer, Unity's yellow.
const HOT: [f32; 4] = [1.0, 0.85, 0.2, 1.0];

/// How much of a ring's far half shows.
const BACK_ALPHA: f32 = 0.25;

/// An arrowhead's length and half-width, points.
const ARROW: (f32, f32) = (12.0, 4.5);

/// The axis's colour: x red, y green, z blue (the 2D ring's blue, the axis
/// a 2D turn is about).
fn axis_color(axis: Axis3) -> [f32; 4] {
    match axis {
        Axis3::X => X_COLOR,
        Axis3::Y => Y_COLOR,
        Axis3::Z => RING_COLOR,
    }
}

fn color(rgba: [f32; 4], alpha: f32) -> Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(
        byte(rgba[0]),
        byte(rgba[1]),
        byte(rgba[2]),
        byte(rgba[3] * alpha),
    )
}

/// Draws `layout` with `painter`, its points offset by `corner` (the view
/// rectangle's top left), `hot` lit.
pub fn draw(painter: &Painter, corner: Pos2, layout: &Layout3D, hot: Option<Handle3D>) {
    let at = |p: Vec2| Pos2::new(corner.x + p.x, corner.y + p.y);
    let pick = |handle: Handle3D, base: [f32; 4]| if hot == Some(handle) { HOT } else { base };
    let origin = at(layout.origin);

    for square in &layout.planes {
        if square.alpha <= 0.0 {
            continue;
        }
        let base = pick(Handle3D::Plane(square.normal), axis_color(square.normal));
        let points = square.corners.iter().map(|&p| at(p)).collect();
        painter.add(Shape::convex_polygon(
            points,
            color(base, 0.3 * square.alpha),
            Stroke::new(1.0, color(base, square.alpha)),
        ));
    }

    for arm in &layout.arms {
        if arm.alpha <= 0.0 {
            continue;
        }
        let base = pick(Handle3D::Axis(arm.axis), axis_color(arm.axis));
        let stroke = Stroke::new(LINE_WIDTH, color(base, arm.alpha));
        let tip = at(arm.tip);
        painter.line_segment([origin, tip], stroke);
        let direction = (arm.tip - layout.origin).normalize_or_zero();
        if layout.tool == Tool::Scale {
            // Scale's cubes, seen as squares: this arm ends here and does
            // not move anything.
            let half = fanalor_core::egui::Vec2::splat(TIP_HALF);
            painter.rect_filled(
                fanalor_core::egui::Rect::from_center_size(tip, half * 2.0),
                0.0,
                color(base, arm.alpha),
            );
        } else if direction != Vec2::ZERO {
            let (length, half) = ARROW;
            let side = direction.perp() * half;
            let back = arm.tip - direction * length;
            painter.add(Shape::convex_polygon(
                vec![tip, at(back + side), at(back - side)],
                color(base, arm.alpha),
                Stroke::NONE,
            ));
        }
    }

    match layout.tool {
        Tool::Translate | Tool::Scale => {
            let centre = if layout.tool == Tool::Translate {
                Handle3D::Screen
            } else {
                Handle3D::Uniform
            };
            let base = pick(centre, CENTRE_COLOR);
            let half = fanalor_core::egui::Vec2::splat(CENTRE_HALF);
            painter.rect_stroke(
                fanalor_core::egui::Rect::from_center_size(origin, half * 2.0),
                0.0,
                Stroke::new(LINE_WIDTH, color(base, 1.0)),
                fanalor_core::egui::StrokeKind::Middle,
            );
        }
        Tool::Rotate => {
            // The free turn's sphere, faint; the view ring outside it.
            let free = pick(Handle3D::Trackball, CENTRE_COLOR);
            painter.circle_stroke(origin, RING_RADIUS, Stroke::new(1.0, color(free, 0.3)));
            let view = pick(Handle3D::ViewRing, CENTRE_COLOR);
            painter.circle_stroke(
                origin,
                VIEW_RING_RADIUS,
                Stroke::new(LINE_WIDTH, color(view, 0.8)),
            );
            // The far halves first, so the near ones are drawn over them.
            for front in [false, true] {
                for ring in &layout.rings {
                    let base = pick(Handle3D::Ring(ring.axis), axis_color(ring.axis));
                    let alpha = if front { 1.0 } else { BACK_ALPHA };
                    let stroke = Stroke::new(LINE_WIDTH, color(base, alpha));
                    for pair in ring.points.windows(2) {
                        if (pair[0].1 && pair[1].1) == front {
                            painter.line_segment([at(pair[0].0), at(pair[1].0)], stroke);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_axes_take_the_2d_colours_and_blue_for_z() {
        assert_eq!(axis_color(Axis3::X), X_COLOR);
        assert_eq!(axis_color(Axis3::Y), Y_COLOR);
        assert_eq!(axis_color(Axis3::Z), RING_COLOR);
    }

    #[test]
    fn a_faded_colour_keeps_its_hue() {
        let [r, g, b, a] = color([1.0, 0.5, 0.0, 1.0], 0.5).to_srgba_unmultiplied();
        assert_eq!((r, b, a), (255, 0, 128));
        assert!(g.abs_diff(128) <= 1, "{g}");
    }
}
