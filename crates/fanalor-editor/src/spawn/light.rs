//! Spawning lights.

use fanalor_core::UiFrame;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Name, SceneId, Transform2D};

/// Drops the default point light at `at`; it shows once a camera is lit.
pub(crate) fn light(frame: &mut UiFrame<'_>, name: &str, at: Vec2) -> Entity {
    let entity = frame.world.spawn();
    frame.world.insert(entity, SceneId::new());
    frame.world.insert(entity, Name::new(name));
    frame
        .world
        .insert(entity, Transform2D::from_translation(at));
    frame
        .world
        .insert(entity, fanalor_scene::PointLight2D::default());
    entity
}

/// Drops a global light: a faint lift of the ambient on every layer, to be
/// narrowed to the layers it is for. Its place does not matter; it sits at
/// the origin so the hierarchy has somewhere to show it.
pub(crate) fn global_light(frame: &mut UiFrame<'_>, name: &str) -> Entity {
    let entity = frame.world.spawn();
    frame.world.insert(entity, SceneId::new());
    frame.world.insert(entity, Name::new(name));
    frame.world.insert(entity, Transform2D::default());
    frame
        .world
        .insert(entity, fanalor_scene::GlobalLight2D::default());
    entity
}
