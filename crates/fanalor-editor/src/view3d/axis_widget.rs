//! The axis widget in the 3D view's corner: the world's axes as the view
//! sees them, each tip a button that looks along it (Blender's navigation
//! gizmo, Godot's view gizmo). +X red, +Y green, +Z blue; the negative
//! tips hollow. Drawn with egui over the picture, so it costs the
//! renderer nothing.

use fanalor_core::egui::{self, Align2, Color32, FontId, Pos2, Sense, Stroke, Ui};
use fanalor_render::glam::{Vec2, Vec3};

use super::camera::{AxisView, ViewportCamera3D};

/// The widget's radius, points: from its centre to a tip.
pub const RADIUS: f32 = 34.0;

/// A tip's radius, points.
pub const TIP: f32 = 8.0;

/// How far the widget's centre is from the view's corner, points.
const INSET: f32 = 14.0;

/// One tip: the view a click on it gives, where it is from the widget's
/// centre (points, y down), how near the eye it is (positive toward it),
/// and its axis's label and colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tip {
    /// Looks from this tip toward the centre.
    pub view: AxisView,
    /// From the widget's centre, points, y down.
    pub offset: Vec2,
    /// Toward the eye: a tip with more is drawn over one with less.
    pub nearness: f32,
    /// "X", "Y" or "Z" on a positive tip; none on a negative one.
    pub label: Option<&'static str>,
    /// The axis's colour.
    pub color: Color32,
}

/// The six tips as `camera` sees them, furthest first: the order they are
/// drawn in.
pub fn tips(camera: &ViewportCamera3D) -> Vec<Tip> {
    let (right, up, forward) = (camera.right(), camera.up(), camera.forward());
    let axes = [
        (
            Vec3::X,
            AxisView::Right,
            "X",
            Color32::from_rgb(230, 70, 70),
        ),
        (Vec3::Y, AxisView::Top, "Y", Color32::from_rgb(110, 205, 80)),
        (
            Vec3::Z,
            AxisView::Front,
            "Z",
            Color32::from_rgb(80, 130, 240),
        ),
    ];
    let mut out = Vec::with_capacity(6);
    for (axis, view, label, color) in axes {
        for (sign, view, label) in [(1.0, view, Some(label)), (-1.0, view.opposite(), None)] {
            let direction = axis * sign;
            out.push(Tip {
                view,
                offset: Vec2::new(direction.dot(right), -direction.dot(up)) * RADIUS,
                nearness: -direction.dot(forward),
                label,
                color,
            });
        }
    }
    out.sort_by(|a, b| a.nearness.total_cmp(&b.nearness));
    out
}

/// Draws the widget in the top-right corner of `view` (the picture's
/// rectangle) and answers the axis view a click on a tip asked for.
pub fn show(ui: &mut Ui, view: egui::Rect, camera: &ViewportCamera3D) -> Option<AxisView> {
    let center = Pos2::new(
        view.right() - INSET - RADIUS - TIP,
        view.top() + INSET + RADIUS + TIP,
    );
    let painter = ui.painter_at(view);
    painter.circle_filled(center, RADIUS + TIP + 2.0, Color32::from_black_alpha(60));
    let mut clicked = None;
    for tip in tips(camera) {
        let at = center + egui::vec2(tip.offset.x, tip.offset.y);
        let response = ui
            .interact(
                egui::Rect::from_center_size(at, egui::Vec2::splat(TIP * 2.0)),
                ui.id().with(("axis widget", tip.view.label())),
                Sense::click(),
            )
            .on_hover_text(format!("{} view", tip.view.label()));
        let color = if response.hovered() {
            Color32::WHITE
        } else {
            tip.color
        };
        match tip.label {
            Some(label) => {
                painter.line_segment([center, at], Stroke::new(2.0, tip.color));
                painter.circle_filled(at, TIP, color);
                painter.text(
                    at,
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(11.0),
                    Color32::BLACK,
                );
            }
            None => {
                painter.circle_filled(at, TIP * 0.8, color.gamma_multiply(0.35));
                painter.circle_stroke(at, TIP * 0.8, Stroke::new(1.5, color));
            }
        }
        if response.clicked() {
            clicked = Some(tip.view);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tip(tips: &[Tip], view: AxisView) -> Tip {
        *tips
            .iter()
            .find(|t| t.view == view)
            .expect("every view has a tip")
    }

    #[test]
    fn from_the_front_z_faces_the_eye_x_points_right_and_y_up() {
        let mut camera = ViewportCamera3D::default();
        camera.set_axis_view(AxisView::Front);
        let tips = tips(&camera);
        assert_eq!(tips.len(), 6);
        let z = tip(&tips, AxisView::Front);
        assert!(z.offset.length() < 1.0e-3, "end on: {:?}", z.offset);
        assert!((z.nearness - 1.0).abs() < 1.0e-5);
        assert_eq!(
            tips.last().map(|t| t.view),
            Some(AxisView::Front),
            "drawn last"
        );
        let x = tip(&tips, AxisView::Right);
        assert!((x.offset - Vec2::new(RADIUS, 0.0)).length() < 1.0e-3);
        let y = tip(&tips, AxisView::Top);
        assert!(
            (y.offset - Vec2::new(0.0, -RADIUS)).length() < 1.0e-3,
            "up is −y"
        );
        assert_eq!(tip(&tips, AxisView::Left).label, None);
    }

    #[test]
    fn a_tip_looks_from_its_side() {
        // Clicking +X shows the right view: looking down −X.
        let mut camera = ViewportCamera3D::default();
        for tip in tips(&camera) {
            camera.set_axis_view(tip.view);
            let toward_eye = -camera.forward();
            let along = match tip.view {
                AxisView::Right => Vec3::X,
                AxisView::Left => Vec3::NEG_X,
                AxisView::Top => Vec3::Y,
                AxisView::Bottom => Vec3::NEG_Y,
                AxisView::Front => Vec3::Z,
                AxisView::Back => Vec3::NEG_Z,
            };
            assert!((toward_eye - along).length() < 1.0e-5, "{:?}", tip.view);
        }
    }
}
