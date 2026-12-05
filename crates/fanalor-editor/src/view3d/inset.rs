//! A selected `Camera3D`'s picture in a corner of the 3D view (Unity's
//! camera preview): asked of the core with the view
//! ([`EditorView3D::inset`](fanalor_core::EditorView3D::inset)), drawn by
//! egui over the view's bottom right once it has come back.

use fanalor_core::egui::{self, Color32, Rect, Stroke, Ui};
use fanalor_core::CameraInset3D;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Camera3D, Transform3D};

use crate::selection::Selection;

/// The inset's share of the view, across and down.
pub const SHARE: f32 = 0.25;

/// The gap between the inset and the view's edges, points.
pub const MARGIN: f32 = 8.0;

/// The camera picture to ask for: the live primary's, when it is a 3D
/// camera, `SHARE` of the view's `pixels` across and down — the view's
/// shape, which is the game's in the editor.
pub fn asked(world: &World, selection: &Selection, pixels: Vec2) -> Option<CameraInset3D> {
    let camera = selection.live_primary(world)?;
    world.get::<Camera3D>(camera)?;
    world.get::<Transform3D>(camera)?;
    let side = |n: f32| (n * SHARE).round().max(1.0) as u32;
    Some(CameraInset3D {
        camera,
        size: (side(pixels.x), side(pixels.y)),
    })
}

/// Where the inset goes in a view drawn at `view`: its bottom right.
pub fn placed(view: Rect) -> Rect {
    let size = view.size() * SHARE;
    Rect::from_min_size(
        view.right_bottom() - size - egui::vec2(MARGIN, MARGIN),
        size,
    )
}

/// Draws the picture `shown` over `view`, when it shows `camera` (the one
/// asked for): a picture of another camera, drawn before the selection
/// changed, is not shown under this one's name.
pub fn draw(
    ui: &Ui,
    view: Rect,
    shown: Option<(egui::TextureId, (u32, u32), Entity)>,
    camera: Entity,
) {
    let Some((id, _, drawn)) = shown else {
        return;
    };
    if drawn != camera {
        return;
    }
    let at = placed(view);
    let painter = ui.painter_at(view);
    painter.image(
        id,
        at,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.rect_stroke(
        at,
        0.0,
        Stroke::new(1.0, Color32::from_white_alpha(180)),
        egui::StrokeKind::Outside,
    );
}

#[cfg(test)]
mod tests {
    use fanalor_scene::SceneId;

    use super::*;

    #[test]
    fn a_selected_3d_camera_asks_for_a_quarter_of_the_view() {
        let mut world = World::new();
        let camera = world.spawn();
        world.insert(camera, SceneId::new());
        world.insert(camera, Transform3D::default());
        world.insert(camera, Camera3D::default());
        let cube = world.spawn();
        world.insert(cube, Transform3D::default());
        let mut selection = Selection::default();
        assert_eq!(asked(&world, &selection, Vec2::new(1280.0, 720.0)), None);
        selection.add(cube);
        assert_eq!(asked(&world, &selection, Vec2::new(1280.0, 720.0)), None);
        selection.add(camera);
        let inset = asked(&world, &selection, Vec2::new(1280.0, 720.0)).expect("a camera");
        assert_eq!(inset.camera, camera);
        assert_eq!(inset.size, (320, 180));
        world.despawn(camera);
        assert_eq!(asked(&world, &selection, Vec2::new(1280.0, 720.0)), None);
    }

    #[test]
    fn the_inset_sits_in_the_bottom_right_corner() {
        let view = Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(800.0, 600.0));
        let at = placed(view);
        assert_eq!(at.size(), egui::vec2(200.0, 150.0));
        assert_eq!(
            at.right_bottom(),
            egui::pos2(900.0 - MARGIN, 650.0 - MARGIN)
        );
    }
}
