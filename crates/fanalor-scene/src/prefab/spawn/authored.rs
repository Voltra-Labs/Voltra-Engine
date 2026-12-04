//! A whole scene spawned under the ids its file gives: the level of a
//! networked session, some of its records left out.

use std::collections::HashSet;

use fanalor_ecs::World;

use super::{spawn_copy, Ids, Instance, Prefab};
use crate::format::{ComponentRegistry, EntityRecord, SceneError};
use crate::hierarchy::Parent;
use crate::scene_id::SceneId;

/// The name a parent link is stored under in a scene file.
const PARENT: &str = Parent::NAME;

/// [`spawn_scene`], every entity keeping the id its record has: a level
/// loaded as *the* level of a networked session, whose two ends match
/// their copies of each level entity by id (stage 114's first complete
/// snapshot adopts the client's own by it). With fresh ids, a client's
/// level copy is never the server's: it is swept, and the server's comes
/// back bare or by prefab, without what the level gave it — a sprite.
///
/// A record `leave_out` picks is not spawned, with what hangs under it in
/// the file, and is answered beside the instance (in the file's order):
/// one whose id an entity outliving the change holds (a
/// [`Persistent`](crate::Persistent) one the level also holds), so no two
/// entities answer to one id; a replication client's replicated ones, for
/// the server's copies to be spawned from. Ids the old level holds for the
/// moment before it is swept are the caller's not to pick.
pub fn spawn_scene_as_authored(
    world: &mut World,
    registry: &ComponentRegistry,
    scene: &Prefab,
    leave_out: &dyn Fn(&EntityRecord) -> bool,
) -> Result<(Instance, Vec<EntityRecord>), SceneError> {
    let Some(file) = scene.file.as_ref() else {
        return Ok((Instance::default(), Vec::new()));
    };
    let skipped = left_out(&file.entities, leave_out);
    let records = file
        .entities
        .iter()
        .filter(|record| skipped.contains(&record.id))
        .cloned()
        .collect();
    let instance = spawn_copy(world, registry, scene, None, Ids::Authored, &skipped)?;
    Ok((instance, records))
}

/// The records of `records` to leave out: those `pick` picks, and every
/// one under them in the file.
fn left_out(records: &[EntityRecord], pick: &dyn Fn(&EntityRecord) -> bool) -> HashSet<SceneId> {
    let mut out: HashSet<SceneId> = records
        .iter()
        .filter(|record| pick(record))
        .map(|record| record.id)
        .collect();
    if out.is_empty() {
        return out;
    }
    let parents: Vec<(SceneId, Option<SceneId>)> = records
        .iter()
        .map(|record| {
            let parent = record
                .components
                .get(PARENT)
                .and_then(|link| link.into_rust::<Parent>().ok())
                .map(|link| link.id);
            (record.id, parent)
        })
        .collect();
    // To a fixed point: a file need not list a parent before its children.
    loop {
        let before = out.len();
        for &(id, parent) in &parents {
            if parent.is_some_and(|parent| out.contains(&parent)) {
                out.insert(id);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}
