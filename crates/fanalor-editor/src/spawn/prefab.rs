//! A prefab dropped into the scene, or a model instantiated: a copy of its
//! file, spawned through the store the game's ticks spawn from.

use fanalor_assets::AssetPath;
use fanalor_core::UiFrame;
use fanalor_ecs::Entity;
use fanalor_scene::{prefab, ComponentRegistry, Placement};

/// Spawns a copy of the prefab at `path` with its roots around `at` — a
/// 2D or a 3D transform, from the 2D view's drop or the 3D view's — and
/// answers what it made and its first root to select.
///
/// Through the store the game's ticks spawn from, so a prefab edited on disk
/// drops as it now is. A file that will not read is logged and drops nothing:
/// the drop is a gesture, and an error dialogue for it would be the only one
/// in the editor. The spawned sprites and sources are resolved on the spot —
/// they are drawn this very frame.
pub(crate) fn prefab(
    frame: &mut UiFrame<'_>,
    registry: &ComponentRegistry,
    at: impl Into<Placement>,
    path: &AssetPath,
) -> (Vec<Entity>, Option<Entity>) {
    let handle = frame.prefabs.load(path);
    let spawned = prefab::spawn(frame.world, registry, frame.prefabs.get(handle), at);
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

/// Instantiates the glTF model at `path` with its root at `at` — the world
/// origin from the asset browser's Instantiate, the landing point from a
/// drop into the 3D view (stage 146), Unity's and Godot's drop of a model
/// into the scene — and answers what it made and its root to select.
///
/// A prefab instance of the file ([`fanalor_scene::model`]): it follows
/// re-imports and its import settings, keeping what it overrides. A model
/// that will not read is logged by the store and instantiates nothing.
pub(crate) fn model(
    frame: &mut UiFrame<'_>,
    registry: &ComponentRegistry,
    at: impl Into<Placement>,
    path: &AssetPath,
) -> (Vec<Entity>, Option<Entity>) {
    let handle = frame.prefabs.load(path);
    if frame.prefabs.get(handle).is_empty() {
        log::error!("could not instantiate {}: it will not read", path.as_str());
        return (Vec::new(), None);
    }
    match prefab::spawn(frame.world, registry, frame.prefabs.get(handle), at) {
        Ok(instance) => {
            frame.resolve_assets_of(&instance.entities);
            let root = instance.root();
            (instance.entities, root)
        }
        Err(e) => {
            log::error!("could not instantiate {}: {e}", path.as_str());
            (Vec::new(), None)
        }
    }
}
