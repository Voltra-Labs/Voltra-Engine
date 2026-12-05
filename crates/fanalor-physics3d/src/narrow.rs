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

use fanalor_ecs::Entity;
use fanalor_jobs::JobPool;
use parry3d::query::{
    ContactManifold, ContactManifoldsWorkspace, DefaultQueryDispatcher, PersistentQueryDispatcher,
};

use crate::colliders::Placed;

mod contact;

use contact::contact_of;
pub use contact::{Contact3D, ContactPoint3D, MAX_POINTS};

/// How many pairs a step must have before the narrow phase is spread over
/// threads: below it, handing chunks out costs more than it saves.
pub const PARALLEL_PAIRS: usize = 256;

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

    /// The contacts of `pairs` (indices into `placed`, sorted by entity
    /// index as [`crate::broad::sweep`] gives them), points up to `margin`
    /// apart included. A pair left out of `pairs` is forgotten. With
    /// `jobs`, a step of [`PARALLEL_PAIRS`] or more is spread over them.
    pub fn collide(
        &mut self,
        placed: &[Placed],
        pairs: &[(usize, usize)],
        margin: f32,
        jobs: Option<&JobPool>,
    ) -> Vec<Contact3D> {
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

        let mut contacts = Vec::with_capacity(states.len());
        for state in &states {
            contacts.extend_from_slice(&state.found);
        }
        self.pairs = states;
        contacts
    }
}

/// Where a pair sorts: by its entities' indices, as the broad phase sorts.
fn order(key: (Entity, Entity)) -> (u32, u32) {
    (key.0.index(), key.1.index())
}

/// Runs parry on one pair and fills its `found`.
fn collide_pair(
    state: &mut PairState,
    placed: &[Placed],
    margin: f32,
    scratch: &mut Vec<ContactPoint3D>,
) {
    state.found.clear();
    let (a, b) = (&placed[state.slots.0], &placed[state.slots.1]);
    let pos12 = a.pose.inv_mul(&b.pose);
    let found = DefaultQueryDispatcher.contact_manifolds(
        &pos12,
        &*a.shape,
        &*b.shape,
        margin,
        &mut state.manifolds,
        &mut state.workspace,
    );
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
