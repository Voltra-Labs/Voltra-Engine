//! What an instance overrode on a part its file no longer has: said, not
//! silently despawned with the part.

use fanalor_ecs::{Entity, World};

use super::super::PrefabPart;
use crate::scene_id::SceneId;
use crate::Name;

/// The overrides a part held when the record it was spawned from left its
/// file — a node renamed in a model, an entity deleted from a prefab — and
/// a sync despawned it. Unity reports these as orphaned overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostOverride {
    /// The record the file no longer has.
    pub record: SceneId,
    /// The part's name, when it had one.
    pub name: Option<String>,
    /// The components it overrode, by registered name.
    pub components: Vec<String>,
}

/// The overrides `entity`, a part about to be despawned, held — `None`
/// when it overrode nothing — warned about once, naming each.
pub(super) fn lost(world: &World, entity: Entity, source: &str) -> Option<LostOverride> {
    let part = world.get::<PrefabPart>(entity)?;
    if part.overridden.is_empty() {
        return None;
    }
    let lost = LostOverride {
        record: part.record,
        name: world.get::<Name>(entity).map(|n| n.0.clone()),
        components: part.overridden.iter().cloned().collect(),
    };
    log::warn!(
        "{source} no longer has {}: its overrides of {} are gone with it",
        lost.name
            .as_deref()
            .unwrap_or("a part an instance overrode"),
        lost.components.join(", ")
    );
    Some(lost)
}
