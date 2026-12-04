//! The viewport's 3D view: the 3D world through the editor's own camera,
//! a grid on the ground, a preview sun and sky where the scene has none.
//!
//! The 2D view's twin (ARCHITECTURE "The editor in 3D"): the viewport
//! shows one or the other, by [`dimension`]. Navigation is
//! [`camera::ViewportCamera3D`]'s, scoped to the view the way the 2D
//! camera's is ([`navigate`]); what the frame draws is asked of the core
//! as an [`EditorView3D`] every frame the view is up, so nothing of it —
//! the camera, the grid, the preview light — is ever in the world or in a
//! saved file. Picking, placing and gizmos in 3D are stages 146 and 147:
//! until then the view navigates and shows, and the hierarchy and the
//! inspector edit.

pub mod axis_view;
pub mod axis_widget;
pub mod bounds;
pub mod camera;
pub mod dimension;
pub mod grid;
pub mod navigate;
pub mod user_state;

use fanalor_core::egui::{Response, Ui};
use fanalor_core::{EditorView3D, UiFrame};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_render::render3d::Overlay3D;
use fanalor_scene::lighting3d::Preview3D;

use crate::editor::Editor;
use camera::ViewportCamera3D;
use navigate::NavInput;

/// The 3D view's state between frames: its camera and its toggles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport3D {
    /// Where the view looks from.
    pub camera: ViewportCamera3D,
    /// Whether the preview sun and sky light a scene with no light or
    /// environment of its own (the toolbar's sun button). On by default,
    /// as Godot's is.
    pub preview: bool,
    /// Whether lit surfaces are tinted by the shadow cascade they read
    /// (View ▸ Cascade debug view).
    pub cascade_tint: bool,
}

impl Default for Viewport3D {
    fn default() -> Self {
        Self {
            camera: ViewportCamera3D::default(),
            preview: true,
            cascade_tint: false,
        }
    }
}

impl Viewport3D {
    /// What the frame draws for `world`: this camera, the preview where
    /// the world has no light or environment of its own, the grid (`grid`
    /// with the snap `step`) and the cascade tint.
    pub fn request(&self, world: &World, step: f32, grid: bool) -> EditorView3D {
        EditorView3D {
            placement: self.camera.placement(),
            projection: self.camera.projection(),
            preview: Preview3D::for_world(world, self.preview),
            overlay: Overlay3D {
                grid: grid.then(|| grid::grid_for(&self.camera, step)),
                cascade_tint: self.cascade_tint,
            },
        }
    }
}

/// One frame of the 3D view over the picture `scene` answered for: the
/// axis widget, navigation, and the frame asked for.
pub fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>, scene: &Response) {
    // Before navigation reads the pointer: a click on a tip is the
    // widget's, not a drag of the view.
    if let Some(view) = axis_widget::show(ui, scene.rect, &editor.view3d.camera) {
        editor.view3d.camera.set_axis_view(view);
    }
    let input = NavInput::read(ui, scene);
    let target = if input.frame {
        bounds::framed(frame.world, editor.selection.iter())
    } else {
        None
    };
    let size = Vec2::new(scene.rect.width(), scene.rect.height());
    editor.view3d.camera.navigate(&input, size, target);
    let asked = editor
        .view3d
        .request(frame.world, editor.snap.step, editor.snap.show_grid);
    frame.show_view_3d(asked);
}

#[cfg(test)]
mod tests {
    use fanalor_scene::{DirectionalLight3D, SceneId};

    use super::*;

    #[test]
    fn the_request_holds_the_preview_only_where_the_scene_has_no_light() {
        let mut world = World::new();
        let view = Viewport3D::default();
        let asked = view.request(&world, 1.0, true);
        assert!(asked.preview.sun && asked.preview.sky);
        assert!(asked.overlay.grid.is_some());
        assert!(!asked.overlay.cascade_tint);
        let sun = world.spawn();
        world.insert(sun, SceneId::new());
        world.insert(sun, DirectionalLight3D::default());
        let lit = view.request(&world, 1.0, false);
        assert!(!lit.preview.sun, "off when the scene has its own light");
        assert!(lit.preview.sky);
        assert_eq!(lit.overlay.grid, None);
        let off = Viewport3D {
            preview: false,
            ..view
        };
        assert_eq!(off.request(&world, 1.0, true).preview, Preview3D::OFF);
    }

    #[test]
    fn the_preview_sun_is_never_in_the_world_or_a_saved_file() {
        let mut world = World::new();
        let mesh = world.spawn();
        world.insert(mesh, SceneId::new());
        world.insert(mesh, fanalor_scene::Transform3D::default());
        world.insert(mesh, fanalor_scene::MeshInstance3D::default());
        let asked = Viewport3D::default().request(&world, 1.0, true);
        assert!(asked.preview.sun && asked.preview.sky, "the preview is on");
        assert_eq!(world.entity_count(), 1, "nothing spawned for it");
        let dir = fanalor_testkit::Scratch::new("fanalor-preview-unsaved");
        let file = dir.join("scene.ron");
        let registry = fanalor_scene::ComponentRegistry::default();
        fanalor_scene::format::save(&world, &registry, &file).expect("saved");
        let text = std::fs::read_to_string(&file).expect("read back");
        assert!(text.contains("MeshInstance3D"), "{text}");
        for absent in ["DirectionalLight3D", "Environment3D", "Preview"] {
            assert_eq!(text.matches(absent).count(), 0, "{absent} in {text}");
        }
    }
}
