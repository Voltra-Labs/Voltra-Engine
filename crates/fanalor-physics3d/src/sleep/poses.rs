//! Where a body's colliders sat and what it rested on, as a sleeping body
//! remembers them.

use fanalor_ecs::hash::{FastMap, FastSet};
use fanalor_ecs::{Entity, World};
use fanalor_scene::{CollisionLayers, RigidBody3D};
use parry3d::math::Pose;

use crate::colliders::Placed;
use crate::usable;

/// How far a remembered collider may be from where it was and still be
/// where it was, metres: a pose composed through the hierarchy, or read
/// back after the body's last step, differs in the last bits. A tenth of a
/// millimetre, and measured from the pose at sleep, so a support crept
/// away a little at a time still wakes what is on it.
const SAME_PLACE: f32 = 1e-4;

/// The rotation's tolerance: `1 − |q₁·q₂|`, about a 0.02° turn.
const SAME_TURN: f32 = 1e-8;

/// One collider as a sleeping body remembers it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Part {
    pub(super) collider: Entity,
    pub(super) pose: Pose,
    /// Its geometry's allocation: a collider resized, or its mesh
    /// re-imported, is rebuilt as a new one.
    pub(super) shape: usize,
    /// Whether it was a sensor: a support turned into one holds nothing up.
    pub(super) sensor: bool,
    /// Its layers: a support that stops looking at the sleeper holds it
    /// up no more than a sensor does.
    pub(super) layers: CollisionLayers,
}

impl Part {
    fn of(placed: &Placed, pose: Pose) -> Self {
        Self {
            collider: placed.entity,
            pose,
            shape: std::sync::Arc::as_ptr(&placed.shape.0) as *const () as usize,
            sensor: placed.sensor,
            layers: placed.layers,
        }
    }

    /// Whether `placed`, at `pose`, is this part where it was.
    pub(super) fn still(&self, placed: &Placed, pose: &Pose) -> bool {
        self.collider == placed.entity
            && self.shape == Self::of(placed, *pose).shape
            && self.sensor == placed.sensor
            && self.layers == placed.layers
            && (self.pose.translation - pose.translation).length() <= SAME_PLACE
            && 1.0 - self.pose.rotation.dot(pose.rotation).abs() <= SAME_TURN
    }
}

/// The colliders of one compound, or those a body rested on, sorted by
/// entity.
pub(super) type Parts = Vec<Part>;

/// Each owner's solid colliders and where they sit in its frame, sorted.
pub(super) fn compounds(placed: &[Placed]) -> FastMap<Entity, Vec<&Placed>> {
    let mut out: FastMap<Entity, Vec<&Placed>> = FastMap::default();
    for collider in placed.iter().filter(|collider| !collider.sensor) {
        out.entry(collider.owner).or_default().push(collider);
    }
    for parts in out.values_mut() {
        parts.sort_unstable_by_key(|collider| collider.entity.index());
    }
    out
}

/// A compound's colliders as remembered: each in its body's frame.
pub(super) fn own(colliders: &[&Placed]) -> Parts {
    colliders
        .iter()
        .map(|placed| Part::of(placed, placed.local))
        .collect()
}

/// Whether `colliders` are the compound `parts` remembers, each where it
/// was in the body's frame.
pub(super) fn same_compound(parts: &[Part], colliders: &[&Placed]) -> bool {
    parts.len() == colliders.len()
        && parts
            .iter()
            .zip(colliders)
            .all(|(part, placed)| part.still(placed, &placed.local))
}

/// The partners' colliders as remembered: each where it is in the world
/// after the step — not where the step placed it, before it moved. A
/// partner still creeping under the tolerance moves most of a millimetre
/// in the step that puts it to sleep, and remembered where it was before
/// that it would read as moved on the next step and wake what rests on it.
pub(super) fn rested_on(world: &World, colliders: &[&Placed]) -> Parts {
    let mut parts: Parts = colliders
        .iter()
        .map(|placed| Part::of(placed, now(world, placed)))
        .collect();
    parts.sort_unstable_by_key(|part| part.collider.index());
    parts
}

/// Whether `collider` is one of `parts` (sorted by entity index).
pub(super) fn holds(parts: &[Part], collider: Entity) -> bool {
    parts
        .binary_search_by_key(&collider.index(), |part| part.collider.index())
        .is_ok_and(|at| parts[at].collider == collider)
}

/// Where `placed` is now: its body's pose after the step composed with its
/// place in the body's frame, or where it was placed when it has no body
/// (static) or its body is not simulated.
fn now(world: &World, placed: &Placed) -> Pose {
    if world.get::<RigidBody3D>(placed.owner).is_none() {
        return placed.pose;
    }
    match usable::world_pose(world, placed.owner) {
        Ok(body) => Pose::from_parts(body.translation, body.rotation) * placed.local,
        Err(_) => placed.pose,
    }
}

/// Every body each one is in solid contact with.
pub(super) fn partners_of(links: &[(Entity, Entity)]) -> FastMap<Entity, FastSet<Entity>> {
    let mut partners: FastMap<Entity, FastSet<Entity>> = FastMap::default();
    for &(a, b) in links {
        partners.entry(a).or_default().insert(b);
        partners.entry(b).or_default().insert(a);
    }
    partners
}
