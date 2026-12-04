//! Dropping an asset from the browser into the 3D view: a prefab lands on
//! the surface under the pointer — the point the ID pass's depth says is
//! there — or, over empty space, where the pointer's ray meets the ground
//! plane (Unity's and Godot's drop onto the scene's colliders, then the
//! ground). The 2D view's "the drop is the placement", in 3D.

use fanalor_assets::AssetPath;
use fanalor_core::egui::{Response, Ui};
use fanalor_core::{Picked3D, UiFrame};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::{prefab, ComponentRegistry, Transform3D};

use crate::editor::Editor;
use crate::play::PlayState;

/// How far a drop over empty space may land along a ray that meets the
/// ground: past it — a ray grazing the horizon — it lands at the
/// fallback distance instead, not kilometres away.
pub const MAX_GROUND_DISTANCE: f32 = 1000.0;

/// The asset a release over `scene` carries, when it may be dropped in 3D:
/// a prefab (a scene file), while editing. The outline says a drop would
/// land; what cannot be dropped in 3D is said and refused.
pub fn released(editor: &Editor, ui: &Ui, scene: &Response) -> Option<AssetPath> {
    if editor.play.state() != PlayState::Editing {
        return None;
    }
    if scene.dnd_hover_payload::<AssetPath>().is_some() {
        crate::drag::outline(ui, scene.rect, ui.visuals().selection.bg_fill);
    }
    let path = scene.dnd_release_payload::<AssetPath>()?;
    if fanalor_assets::watch::is_scene(path.as_str()) {
        return Some((*path).clone());
    }
    log::info!(
        "{} cannot be dropped into the 3D view: a prefab (a scene file) can; images, sounds \
         and fonts place in the 2D view",
        path.as_str()
    );
    None
}

/// Where a drop answered by `picked` lands: on the surface picked, else
/// where the ray meets the ground plane (y = 0) within
/// [`MAX_GROUND_DISTANCE`], else `fallback` metres along the ray — the
/// view's pivot distance, so it lands where the view is looking.
pub fn landing(picked: &Picked3D, fallback: f32) -> Vec3 {
    if let (Some(_), Some(point)) = (picked.entity, picked.point) {
        if point.is_finite() {
            return point;
        }
    }
    let (origin, direction) = (picked.ray_origin, picked.ray_direction);
    if direction.y.abs() > 1.0e-6 {
        let t = -origin.y / direction.y;
        if t > 0.0 && t <= MAX_GROUND_DISTANCE {
            let ground = origin + direction * t;
            if ground.is_finite() {
                return Vec3::new(ground.x, 0.0, ground.z);
            }
        }
    }
    let along = origin + direction * fallback.max(0.0);
    if along.is_finite() {
        along
    } else {
        Vec3::ZERO
    }
}

/// Spawns the prefab at `path` with its root at `at`, as one undo entry
/// selecting it. Refused outside editing, as every edit is: the answer
/// may come a frame after Play was pressed.
pub fn land(editor: &mut Editor, frame: &mut UiFrame<'_>, path: &AssetPath, at: Vec3) {
    if editor.play.state() != PlayState::Editing {
        return;
    }
    crate::spawn::record_all(editor, frame, "Add prefab", |frame, registry| {
        prefab_at(frame, registry, path, at)
    });
}

/// The prefab at `path` spawned around a 3D transform at `at`: what it
/// made and its root. A 2D prefab's roots keep where the file put them.
fn prefab_at(
    frame: &mut UiFrame<'_>,
    registry: &ComponentRegistry,
    path: &AssetPath,
    at: Vec3,
) -> (Vec<Entity>, Option<Entity>) {
    let handle = frame.prefabs.load(path);
    let spawned = prefab::spawn(
        frame.world,
        registry,
        frame.prefabs.get(handle),
        Transform3D::from_translation(at),
    );
    match spawned {
        Ok(instance) => {
            frame.resolve_assets_of(&instance.entities);
            let root = instance.root();
            (instance.entities, root)
        }
        Err(e) => {
            log::error!("could not drop {}: {e}", path.as_str());
            (Vec::new(), None)
        }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;

    use super::*;

    fn picked(entity: Option<Entity>, point: Option<Vec3>, origin: Vec3, dir: Vec3) -> Picked3D {
        Picked3D {
            tag: 1,
            entity,
            point,
            ray_origin: origin,
            ray_direction: dir.normalize(),
        }
    }

    #[test]
    fn a_drop_lands_on_the_surface_then_the_ground_then_ahead() {
        let mut world = World::new();
        let cube = world.spawn();
        let eye = Vec3::new(0.0, 5.0, 10.0);
        let down = Vec3::new(0.0, -1.0, -1.0);
        // On the surface picked, to the centimetre (exactly).
        let top = Vec3::new(0.2, 1.0, 4.9);
        let on = landing(&picked(Some(cube), Some(top), eye, down), 10.0);
        assert!((on - top).length() < 0.01, "{on:?}");
        // Over empty space: the ground, 5 m down and 5 m on.
        let ground = landing(&picked(None, None, eye, down), 10.0);
        assert!(
            (ground - Vec3::new(0.0, 0.0, 5.0)).length() < 1.0e-4,
            "{ground:?}"
        );
        // Looking up, or grazing the horizon: the fallback distance ahead.
        let up = Vec3::new(0.0, 1.0, -1.0);
        let ahead = landing(&picked(None, None, eye, up), 10.0);
        assert!((ahead - (eye + up.normalize() * 10.0)).length() < 1.0e-4);
        let grazing = Vec3::new(0.0, -1.0e-4, -1.0);
        let near = landing(&picked(None, None, eye, grazing), 10.0);
        assert!((near - eye).length() < 10.01, "not 50 km out: {near:?}");
    }
}
