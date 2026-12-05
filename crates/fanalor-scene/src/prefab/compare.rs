//! Comparing an instance part with its record: which components a sync
//! tracks, what they are in the file, and where the part differs.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use fanalor_ecs::{Entity, World};
use ron::value::RawValue;

use super::{PrefabInstance, PrefabPart};
use crate::format::{ComponentRegistry, EntityRecord, SceneError};
use crate::hierarchy::Parent;
use crate::scene_id::SceneId;

/// The components a sync rebuilds rather than copies.
pub(super) const STRUCTURE: [&str; 3] = [Parent::NAME, PrefabInstance::NAME, PrefabPart::NAME];

/// Whether a sync keeps `name` in step on an entity: not structure, and not
/// the instance root's placement — its transform of either dimension, which
/// is therefore never an override.
pub(super) fn tracked(name: &str, is_root: bool) -> bool {
    !STRUCTURE.contains(&name) && !(is_root && super::Placement::names(name))
}

/// A record's components as their types write them, structure left out and
/// components this build does not know skipped.
pub(super) fn canonical(
    registry: &ComponentRegistry,
    record: &EntityRecord,
) -> Result<BTreeMap<String, Box<RawValue>>, SceneError> {
    let mut out = BTreeMap::new();
    for (name, raw) in &record.components {
        if STRUCTURE.contains(&name.as_str()) {
            continue;
        }
        // A component this build does not know is skipped: it cannot be
        // compared, and a sync never touches what it cannot read.
        if let Some(value) = registry.normalize(name, raw) {
            out.insert(name.clone(), value?);
        }
    }
    Ok(out)
}

/// The components of `entity` that differ from `want` (a record's
/// [`canonical`] values) — changed, missing or extra — among those a sync
/// tracks. What an instance part overrides.
///
/// `to_record` takes one of the instance's own ids to its record's — what a value
/// naming another entity of the instance (a joint's bodies) is compared in.
pub(super) fn differences(
    world: &World,
    registry: &ComponentRegistry,
    entity: Entity,
    is_root: bool,
    want: &BTreeMap<String, Box<RawValue>>,
    to_record: &dyn Fn(SceneId) -> Option<SceneId>,
) -> Result<BTreeSet<String>, SceneError> {
    let mut differ = BTreeSet::new();
    for name in registry.names() {
        if !tracked(name, is_root) {
            continue;
        }
        let have = match registry.save_one(world, entity, name).transpose()? {
            Some(value) => Some(
                registry
                    .rewrite_refs(name, &value, to_record)?
                    .unwrap_or(value),
            ),
            None => None,
        };
        let same = match (want.get(name), &have) {
            (Some(want), Some(have)) => want.get_ron() == have.get_ron(),
            (None, None) => true,
            _ => false,
        };
        if !same {
            differ.insert(name.to_owned());
        }
    }
    Ok(differ)
}

/// The own ids of an instance's `members`, each to the record its part
/// names.
pub(super) fn ids_to_records(world: &World, members: &[Entity]) -> HashMap<SceneId, SceneId> {
    members
        .iter()
        .copied()
        .filter_map(|e| {
            let own = *world.get::<SceneId>(e)?;
            let record = world.get::<PrefabPart>(e)?.record;
            Some((own, record))
        })
        .collect()
}

/// The parent record a record names, if it carries one.
pub(super) fn parent_record(record: &EntityRecord) -> Option<SceneId> {
    let raw = record.components.get(Parent::NAME)?;
    raw.into_rust::<Parent>().ok().map(|parent| parent.id)
}

/// `top` and every record under it in `records`, in file order.
pub(super) fn subtree(records: &[EntityRecord], top: SceneId) -> Vec<&EntityRecord> {
    let children = children_of(records.iter());
    let inside = reachable(&children, top, &HashSet::new());
    records.iter().filter(|r| inside.contains(&r.id)).collect()
}

/// Each record's children, by its id: whatever order the file lists them.
pub(super) fn children_of<'a>(
    records: impl Iterator<Item = &'a EntityRecord>,
) -> HashMap<SceneId, Vec<SceneId>> {
    let mut children: HashMap<SceneId, Vec<SceneId>> = HashMap::new();
    for record in records {
        if let Some(parent) = parent_record(record) {
            children.entry(parent).or_default().push(record.id);
        }
    }
    children
}

/// `top` and every record under it through `children`, but for those in
/// `cut` and what is under them: each visited once, so a cycle ends, and
/// the whole is linear in the records however deep they nest.
pub(super) fn reachable(
    children: &HashMap<SceneId, Vec<SceneId>>,
    top: SceneId,
    cut: &HashSet<SceneId>,
) -> HashSet<SceneId> {
    let mut inside = HashSet::new();
    if cut.contains(&top) {
        return inside;
    }
    inside.insert(top);
    let mut stack = vec![top];
    while let Some(id) = stack.pop() {
        for &child in children.get(&id).into_iter().flatten() {
            if !cut.contains(&child) && inside.insert(child) {
                stack.push(child);
            }
        }
    }
    inside
}
