//! What began and ended touching in the 3D world, from one step to the
//! next: 2D's events (`fanalor-physics2d`'s `events.rs`) over compounds.
//!
//! **A side is what a game thinks touched.** A solid collider's side is the
//! body it moves with — a crate of three boxes landing on the floor is one
//! `Began` between the crate and the floor, not three — and a static
//! collider's side is itself. A sensor's side is always the sensor's own
//! entity, even under a body: a pickup radius on the player is its own
//! thing to ask about (Godot's `Area3D` under a `RigidBody3D`), and the
//! player's own colliders never reach it.
//!
//! **A solid pair touches while it has a contact** — any point within the
//! speculative distance, Box2D v3's rule — so a body resting on the floor
//! does not flicker in and out of touching on a hair of separation. A
//! sensor pair touches while the two overlap.

use fanalor_ecs::Entity;
use fanalor_scene::Touch;

/// A pair of sides that started or stopped touching during a step.
///
/// The twin of `CollisionEvent2D`, with the same fields and the same
/// [`Touch`]. `a` is always the lower entity, so a game can compare against
/// one field or the other without worrying which side of the pair it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionEvent3D {
    /// The lower entity of the pair: a body, a static collider or a sensor.
    pub a: Entity,
    /// The higher entity of the pair.
    pub b: Entity,
    /// Whether the pair began or ended touching.
    pub touch: Touch,
    /// Whether the pair touched only through a sensor, and so was detected
    /// rather than solved.
    pub sensor: bool,
}

impl CollisionEvent3D {
    /// The other half of the pair, if `entity` is in it at all.
    pub fn other(&self, entity: Entity) -> Option<Entity> {
        if self.a == entity {
            Some(self.b)
        } else if self.b == entity {
            Some(self.a)
        } else {
            None
        }
    }
}

/// The pairs of sides touching when the last step ended, kept so the next
/// step can diff against it: what is new began, what is missing ended. A
/// despawned entity needs no special case — its pairs go missing and end.
///
/// A sorted list rather than a map: a step's pairs are sorted once and met
/// with the last step's in one merge, and the events come out in a fixed
/// order, as 2D's do.
#[derive(Debug, Default, Clone)]
pub struct Touching3D {
    /// Each pair, lower entity first, and whether it touches only through a
    /// sensor; sorted by entity index.
    pairs: Vec<((Entity, Entity), bool)>,
}

impl Touching3D {
    /// An empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces what is touching with `pairs` — each two sides and whether
    /// they touch through a sensor — and reports the change. A pair given
    /// more than once (a compound's colliders, a mesh's triangles) is one
    /// pair, solid if any of its touches is. Every [`Touch::Began`] comes
    /// before every [`Touch::Ended`], each group in entity order.
    pub fn update<I>(&mut self, pairs: I) -> Vec<CollisionEvent3D>
    where
        I: IntoIterator<Item = (Entity, Entity, bool)>,
    {
        let mut now: Vec<((Entity, Entity), bool)> = pairs
            .into_iter()
            .map(|(a, b, sensor)| (ordered(a, b), sensor))
            .collect();
        // Solid (`false`) sorts first, so the first of each run is solid if
        // any of it is.
        now.sort_unstable_by_key(|&(pair, sensor)| (rank(pair), sensor));
        now.dedup_by_key(|&mut (pair, _)| pair);

        let event = |(a, b): (Entity, Entity), touch, sensor| CollisionEvent3D {
            a,
            b,
            touch,
            sensor,
        };
        let (mut began, mut ended) = (Vec::new(), Vec::new());
        let (mut old, mut new) = (self.pairs.iter().peekable(), now.iter().peekable());
        loop {
            match (old.peek(), new.peek()) {
                (Some(&&(was, _)), Some(&&(is, _))) if was == is => {
                    old.next();
                    new.next();
                }
                (Some(&&(was, sensor)), Some(&&(is, _))) if rank(was) < rank(is) => {
                    // The stored flag: by the time a pair ends, one side may
                    // be gone.
                    ended.push(event(was, Touch::Ended, sensor));
                    old.next();
                }
                (Some(&&(was, sensor)), None) => {
                    ended.push(event(was, Touch::Ended, sensor));
                    old.next();
                }
                (_, Some(&&(is, sensor))) => {
                    began.push(event(is, Touch::Began, sensor));
                    new.next();
                }
                (None, None) => break,
            }
        }
        self.pairs = now;
        began.append(&mut ended);
        began
    }

    /// Whether these two sides are touching as of the last step, either way
    /// round.
    pub fn contains(&self, a: Entity, b: Entity) -> bool {
        // Found by index, then compared whole: a pair whose side was
        // despawned and its index reused is not this one.
        let pair = ordered(a, b);
        self.pairs
            .binary_search_by_key(&rank(pair), |&(pair, _)| rank(pair))
            .is_ok_and(|at| self.pairs[at].0 == pair)
    }

    /// How many pairs are touching.
    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    /// Whether no pair is touching.
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Forgets everything, silently: a world that is no longer the same
    /// world must not open with an `Ended` for every pair of the last one.
    pub fn clear(&mut self) {
        self.pairs.clear();
    }
}

/// Where a pair sorts: by its entities' indices. Two live entities never
/// share an index, and a pair whose entity was despawned and its index
/// reused is still told apart by the equality test, which reads the
/// generations.
fn rank((a, b): (Entity, Entity)) -> (u32, u32) {
    (a.index(), b.index())
}

/// The pair, lower entity first.
fn ordered(a: Entity, b: Entity) -> (Entity, Entity) {
    if a.index() <= b.index() {
        (a, b)
    } else {
        (b, a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_ecs::World;

    #[test]
    fn a_pair_begins_once_ends_once_and_is_solid_if_any_touch_is() {
        let mut world = World::new();
        let (a, b) = (world.spawn(), world.spawn());
        let mut touching = Touching3D::new();

        // Two colliders of one compound on the floor, one a sensor's touch.
        let began = touching.update([(b, a, true), (a, b, false), (a, b, false)]);
        let stayed = touching.update([(a, b, false)]);
        let ended = touching.update([]);

        assert_eq!(
            began,
            vec![CollisionEvent3D {
                a,
                b,
                touch: Touch::Began,
                sensor: false
            }]
        );
        assert!(stayed.is_empty());
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].touch, Touch::Ended);
        assert_eq!(ended[0].other(b), Some(a));
    }

    #[test]
    fn a_despawned_side_whose_index_was_reused_is_not_touching() {
        let mut world = World::new();
        let (a, b) = (world.spawn(), world.spawn());
        let mut touching = Touching3D::new();
        touching.update([(a, b, false)]);

        world.despawn(b);
        let reused = world.spawn();
        assert_eq!(reused.index(), b.index(), "the test needs the index reused");

        assert!(touching.contains(b, a));
        assert!(
            !touching.contains(a, reused),
            "a new entity, not the old one"
        );
    }
}
