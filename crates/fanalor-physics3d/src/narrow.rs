//! What actually touches: parry's contact manifolds, turned into the
//! solver's contacts.
//!
//! parry answers "where do these two shapes touch" with manifolds — a
//! normal and a few points, each point naming the *features* (face, edge,
//! vertex) it came from. Those names are what warm starting matches on
//! (docs/decisions/d025-warm-starting-and-the-pair-is-what-persists.md): a point
//! is the same point next step when it comes from the same features, not
//! when it happens to be nearby. A pair's manifolds and parry's workspace
//! (a mesh's per-triangle state) are kept for as long as the pair's
//! bounds overlap, as parry expects.
//!
//! A pair with a sensor in it is asked only whether the two overlap
//! (parry's intersection test, no margin): it is reported, never solved.
//! A pair nothing about which changed since the last step — the same two
//! poses, shapes, bodies, sensor marks and surfaces — keeps what it found then
//! without asking parry again: parry's answer would be the same, and a
//! settled pile, asleep, is all such pairs (Box2D keeps sleeping contacts
//! the same way).

use fanalor_ecs::Entity;
use fanalor_jobs::JobPool;
use fanalor_scene::PhysicsMaterial;
use parry3d::math::Pose;
use parry3d::query::{
    ContactManifold, ContactManifoldsWorkspace, DefaultQueryDispatcher, PersistentQueryDispatcher,
    QueryDispatcher,
};

use crate::colliders::Placed;

mod contact;

use contact::contact_of;
pub use contact::{Contact3D, ContactPoint3D, MAX_POINTS};

/// How many pairs a step must have before the narrow phase is spread over
/// threads: below it, handing chunks out costs more than it saves.
pub const PARALLEL_PAIRS: usize = 256;

/// What a step's narrow phase found.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Collided {
    /// Solid contacts, in the broad phase's order.
    pub contacts: Vec<Contact3D>,
    /// Pairs with a sensor in them that overlap: indices into the placed
    /// colliders, as the broad phase gave them.
    pub sensors: Vec<(usize, usize)>,
}

/// Everything a pair's result is a function of, so a pair whose inputs
/// did not change can keep its result.
#[derive(Clone, PartialEq)]
struct Inputs {
    poses: [Pose; 2],
    /// The two shapes' allocations: a rebuilt shape is a new one.
    shapes: [usize; 2],
    owners: (Entity, Entity),
    sensor: bool,
    /// The two surfaces, mixed into every contact: an edit to one must
    /// reach a resting pair's next contacts.
    materials: [Option<PhysicsMaterial>; 2],
    margin: f32,
}

impl Inputs {
    fn of(a: &Placed, b: &Placed, margin: f32) -> Self {
        let address =
            |placed: &Placed| std::sync::Arc::as_ptr(&placed.shape.0) as *const () as usize;
        Self {
            poses: [a.pose, b.pose],
            shapes: [address(a), address(b)],
            owners: (a.owner, b.owner),
            sensor: a.sensor || b.sensor,
            materials: [a.material, b.material],
            margin,
        }
    }
}

/// One pair's parry state, kept between steps.
struct PairState {
    /// The two entities, `a` the lower index.
    key: (Entity, Entity),
    /// Their slots in this step's placed colliders.
    slots: (usize, usize),
    manifolds: Vec<ContactManifold<(), ()>>,
    workspace: Option<ContactManifoldsWorkspace>,
    /// This step's contacts of the pair; the storage is reused.
    found: Vec<Contact3D>,
    /// For a sensor pair, whether the two overlap.
    overlapping: bool,
    /// What `found` and `overlapping` were worked out from.
    inputs: Option<Inputs>,
}

/// The pairs whose bounds overlapped last step, and what parry kept for
/// each.
///
/// Kept in the broad phase's order — by entity index — so a step's pairs
/// meet last step's in one merge, with no map: a pile's thousands of pairs
/// looked up and rebuilt every step were half of this phase (stage 148's
/// gate). Each pair owns its state, so the pairs are collided in parallel
/// chunks and their contacts joined in order: the same contacts, in the same
/// order, on one thread or twelve.
#[derive(Default)]
pub struct Narrow {
    pairs: Vec<PairState>,
}

impl std::fmt::Debug for Narrow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Narrow")
            .field("pairs", &self.pairs.len())
            .finish()
    }
}

impl Narrow {
    /// Forgets every pair.
    pub fn clear(&mut self) {
        self.pairs.clear();
    }

    /// How many pairs are kept.
    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    /// Whether no pair is kept.
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// The contacts and sensor overlaps of `pairs` (indices into `placed`,
    /// sorted by entity index as [`crate::broad::sweep`] gives them),
    /// points up to `margin` apart included. A pair left out of `pairs` is
    /// forgotten. With `jobs`, a step of [`PARALLEL_PAIRS`] or more is
    /// spread over them.
    pub fn collide(
        &mut self,
        placed: &[Placed],
        pairs: &[(usize, usize)],
        margin: f32,
        jobs: Option<&JobPool>,
    ) -> Collided {
        let mut old = std::mem::take(&mut self.pairs).into_iter().peekable();
        let mut states = Vec::with_capacity(pairs.len());
        for &(a, b) in pairs {
            let key = (placed[a].entity, placed[b].entity);
            let rank = order(key);
            // Last step's pairs that sort before this one are apart now.
            while old.next_if(|state| order(state.key) < rank).is_some() {}
            let mut state = match old.next_if(|state| state.key == key) {
                Some(state) => state,
                None => PairState {
                    key,
                    slots: (a, b),
                    manifolds: Vec::new(),
                    workspace: None,
                    found: Vec::new(),
                    overlapping: false,
                    inputs: None,
                },
            };
            state.slots = (a, b);
            states.push(state);
        }
        drop(old);

        match jobs {
            Some(jobs) if states.len() >= PARALLEL_PAIRS => {
                jobs.for_each_chunk_mut(&mut states, PARALLEL_PAIRS / 4, |_, chunk| {
                    let mut scratch = Vec::new();
                    for state in chunk {
                        collide_pair(state, placed, margin, &mut scratch);
                    }
                });
            }
            _ => {
                let mut scratch = Vec::new();
                for state in &mut states {
                    collide_pair(state, placed, margin, &mut scratch);
                }
            }
        }

        let mut collided = Collided {
            contacts: Vec::with_capacity(states.len()),
            sensors: Vec::new(),
        };
        for state in &states {
            collided.contacts.extend_from_slice(&state.found);
            if state.overlapping {
                collided.sensors.push(state.slots);
            }
        }
        self.pairs = states;
        collided
    }
}

/// Where a pair sorts: by its entities' indices, as the broad phase sorts.
fn order(key: (Entity, Entity)) -> (u32, u32) {
    (key.0.index(), key.1.index())
}

/// Runs parry on one pair and fills its `found` — or, for a sensor pair,
/// its `overlapping` — unless nothing it depends on changed.
fn collide_pair(
    state: &mut PairState,
    placed: &[Placed],
    margin: f32,
    scratch: &mut Vec<ContactPoint3D>,
) {
    let (a, b) = (&placed[state.slots.0], &placed[state.slots.1]);
    let inputs = Inputs::of(a, b, margin);
    if state.inputs.as_ref() == Some(&inputs) {
        return;
    }
    state.found.clear();
    state.overlapping = false;
    let pos12 = a.pose.inv_mul(&b.pose);
    if inputs.sensor {
        // Overlap, exactly: a pickup is taken when the player is in it,
        // not two centimetres before. Every pair parry has a contact for
        // it has an intersection test for, a mesh against a mesh aside.
        match DefaultQueryDispatcher.intersection_test(&pos12, &*a.shape, &*b.shape) {
            Ok(found) => state.overlapping = found.intersecting,
            Err(_) => log::debug!("no overlap test for {:?} and {:?}", a.entity, b.entity),
        }
        state.inputs = Some(inputs);
        return;
    }
    let found = DefaultQueryDispatcher.contact_manifolds(
        &pos12,
        &*a.shape,
        &*b.shape,
        margin,
        &mut state.manifolds,
        &mut state.workspace,
    );
    state.inputs = Some(inputs);
    if found.is_err() {
        // Two shapes parry has no manifold for — a mesh against a mesh,
        // which only static and kinematic bodies can hold, and those never
        // pair. Nothing to push apart.
        log::debug!("no contact manifold for {:?} and {:?}", a.entity, b.entity);
        return;
    }
    for manifold in &state.manifolds {
        if let Some(contact) = contact_of(a, b, manifold, scratch) {
            state.found.push(contact);
        }
    }
}
