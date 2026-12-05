//! The 3D view's request: what it asks a frame to draw.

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
