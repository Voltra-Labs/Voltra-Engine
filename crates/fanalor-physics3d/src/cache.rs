//! The impulses each contact point needed last step, by feature.
//!
//! 2D's cache with a 3D key and a 3D friction impulse. The key is the pair
//! and the point's [`ContactPoint3D::id`](crate::ContactPoint3D::id) — its
//! sub-shapes and features — so a point keeps its history while the same
//! face rests on the same face. The friction impulse is kept as a world
//! vector rather than as two numbers along tangents: the tangents are
//! rebuilt from the normal each step, and a vector projected onto the new
//! ones survives a normal that wobbles.
//!
//! **A fallback by place.** Two faces of the same size resting exactly on
//! each other clip to corners of *both* boxes, a hair apart, and which of
//! the pair parry keeps flips with rounding: same place, new feature ids.
//! Started cold, each flip is a kick, and a ten-box stack sways under
//! them. So a point whose id is new takes the impulse of the last step's
//! point of the same pair nearest it, within [`MATCH_DISTANCE`] — the
//! matching Bullet and PhysX do by position, kept behind the feature
//! match rather than instead of it.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;

use crate::narrow::{ContactPoint3D, MAX_POINTS};

/// How near a new point must be to an old one of the same pair to take its
/// impulse when their feature ids differ, in metres: Box2D's speculative
/// distance, well under any feature's size and well over a step's drift.
pub const MATCH_DISTANCE: f32 = 0.02;

/// What one contact point carries into the next step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CachedImpulse {
    /// Along the normal.
    pub normal: f32,
    /// Friction, in the world.
    pub tangent: Vec3,
    /// Where the point was, in the world, when the step began.
    pub point: Vec3,
}

/// A contact point across steps: the pair, then the point's id.
pub type ContactKey = (Entity, Entity, [u32; 4]);

/// The last step's impulses, and the ones this step is recording.
///
/// Kept by pair, each pair's points side by side, rather than in a map by
/// point: a pair has a handful of points, so finding one by id is a short
/// scan of what the fallback by place scans anyway, and a pile's five
/// thousand points cost one map entry per pair instead of one per point
/// plus a list per pair (stage 148's gate).
#[derive(Debug, Default)]
pub struct ImpulseCache {
    current: Recorded,
    next: Recorded,
}

/// One step's impulses.
#[derive(Debug, Default)]
struct Recorded {
    /// Every point, its id beside it; a pair's points are contiguous.
    points: Vec<([u32; 4], CachedImpulse)>,
    /// Where each pair's points start and end in `points`.
    pairs: FastMap<(Entity, Entity), (usize, usize)>,
    /// The pair recorded last, which a new point may extend.
    last: Option<(Entity, Entity)>,
}

impl Recorded {
    fn clear(&mut self) {
        self.points.clear();
        self.pairs.clear();
        self.last = None;
    }

    fn of(&self, pair: (Entity, Entity)) -> &[([u32; 4], CachedImpulse)] {
        self.pairs
            .get(&pair)
            .map_or(&[], |&(start, end)| &self.points[start..end])
    }
}

impl ImpulseCache {
    /// What each of one contact's `points` needed last step, in order: by
    /// id first; then, for a point whose id is new, what the pair's
    /// nearest old point within [`MATCH_DISTANCE`] needed; or nothing.
    ///
    /// Each old point is given at most once: to the new point with its id,
    /// or else to the new point nearest it. Two new points on one old one
    /// would carry its impulse twice — a kick the
    /// size of the weight it held.
    pub fn warm_start(
        &self,
        pair: (Entity, Entity),
        points: &[ContactPoint3D],
    ) -> [CachedImpulse; MAX_POINTS] {
        let old = self.current.of(pair);
        let mut out = [CachedImpulse::default(); MAX_POINTS];
        let mut given: [Option<usize>; MAX_POINTS] = [None; MAX_POINTS];
        let points = &points[..points.len().min(MAX_POINTS)];
        for (slot, point) in given.iter_mut().zip(points) {
            *slot = old.iter().position(|(id, _)| *id == point.id);
        }
        // The closest unclaimed (new, old) pair first, until none is near
        // enough: a handful of points each way, so a scan per claim.
        loop {
            let closest = (0..points.len())
                .filter(|&index| given[index].is_none())
                .flat_map(|index| (0..old.len()).map(move |slot| (index, slot)))
                .filter(|(_, slot)| !given.contains(&Some(*slot)))
                .map(|(index, slot)| {
                    let distance = old[slot].1.point.distance_squared(points[index].point);
                    (distance, index, slot)
                })
                .filter(|(distance, _, _)| *distance <= MATCH_DISTANCE * MATCH_DISTANCE)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, index, slot)) = closest else {
                break;
            };
            given[index] = Some(slot);
        }
        for (impulse, slot) in out.iter_mut().zip(given) {
            if let Some(slot) = slot {
                *impulse = old[slot].1;
            }
        }
        out
    }

    /// Records what `key` needed this step, read from the next one.
    ///
    /// A pair's points are recorded one after another, as the step's
    /// constraints come from the narrow phase pair by pair. A pair that
    /// comes back after another one is a new run that replaces its first:
    /// those points start cold next step rather than being found in the
    /// wrong place.
    pub fn record(&mut self, key: ContactKey, impulse: CachedImpulse) {
        let next = &mut self.next;
        let pair = (key.0, key.1);
        let at = next.points.len();
        next.points.push((key.2, impulse));
        if next.last == Some(pair) {
            if let Some(range) = next.pairs.get_mut(&pair) {
                range.1 = at + 1;
                return;
            }
        }
        if next.pairs.insert(pair, (at, at + 1)).is_some() {
            log::debug!("{pair:?} recorded in two runs: its first run is not warm started");
        }
        next.last = Some(pair);
    }

    /// Carries the last step's impulses of every pair `resting` names into
    /// the next one untouched — a pair asleep, not solved this step, whose
    /// points must still be warm when it wakes (2D's `keep`). A pair this
    /// step recorded keeps what it recorded.
    pub fn keep(&mut self, mut resting: impl FnMut((Entity, Entity)) -> bool) {
        let mut kept: Vec<((Entity, Entity), (usize, usize))> = self
            .current
            .pairs
            .iter()
            .filter(|(pair, _)| !self.next.pairs.contains_key(*pair) && resting(**pair))
            .map(|(pair, range)| (*pair, *range))
            .collect();
        // In the order they were recorded, so the cache does not depend on
        // the map's.
        kept.sort_unstable_by_key(|(_, (start, _))| *start);
        for (pair, (start, end)) in kept {
            let at = self.next.points.len();
            self.next
                .points
                .extend_from_slice(&self.current.points[start..end]);
            self.next.pairs.insert(pair, (at, self.next.points.len()));
        }
        self.next.last = None;
    }

    /// Ends the step: what was recorded becomes what is warm started from,
    /// and every point not recorded — its pair apart, or despawned — is
    /// forgotten.
    pub fn commit(&mut self) {
        std::mem::swap(&mut self.current, &mut self.next);
        self.next.clear();
    }

    /// How many points are warm-started next step.
    pub fn len(&self) -> usize {
        self.current.points.len()
    }

    /// Whether none are.
    pub fn is_empty(&self) -> bool {
        self.current.points.is_empty()
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.current.clear();
        self.next.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_ecs::World;

    fn point(id: u32, at: Vec3) -> ContactPoint3D {
        ContactPoint3D {
            point: at,
            id: [0, 0, 1, id],
            ..Default::default()
        }
    }

    fn held(normal: f32, at: Vec3) -> CachedImpulse {
        CachedImpulse {
            normal,
            tangent: Vec3::X,
            point: at,
        }
    }

    #[test]
    fn a_point_is_read_only_after_its_step_is_committed_and_then_forgotten() {
        let mut world = World::new();
        let (a, b) = (world.spawn(), world.spawn());
        let impulse = held(3.0, Vec3::ZERO);
        let mut cache = ImpulseCache::default();

        cache.record((a, b, [0, 0, 1, 2]), impulse);
        assert_eq!(
            cache.warm_start((a, b), &[point(2, Vec3::ONE)])[0],
            CachedImpulse::default()
        );
        cache.commit();
        assert_eq!(cache.warm_start((a, b), &[point(2, Vec3::ONE)])[0], impulse);
        assert_eq!(
            cache.warm_start((a, b), &[point(3, Vec3::ONE)])[0],
            CachedImpulse::default(),
            "a new feature far from the old point starts cold"
        );
        assert_eq!(
            cache.warm_start((a, b), &[point(3, Vec3::new(0.0, 0.01, 0.0))])[0],
            impulse,
            "a new feature where the old point was takes its impulse"
        );
        cache.commit();
        assert!(cache.is_empty());
    }

    #[test]
    fn a_resting_pair_is_kept_warm_and_the_rest_forgotten() {
        let mut world = World::new();
        let (a, b, c) = (world.spawn(), world.spawn(), world.spawn());
        let mut cache = ImpulseCache::default();
        cache.record((a, b, [0, 0, 1, 1]), held(5.0, Vec3::ZERO));
        cache.record((b, c, [0, 0, 1, 1]), held(7.0, Vec3::ZERO));
        cache.commit();

        // A step that solved neither pair: (a, b) is asleep, (b, c) apart.
        cache.keep(|pair| pair == (a, b));
        cache.commit();

        assert_eq!(
            cache.warm_start((a, b), &[point(1, Vec3::ZERO)])[0].normal,
            5.0
        );
        assert_eq!(
            cache.warm_start((b, c), &[point(1, Vec3::ZERO)])[0].normal,
            0.0
        );
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn an_old_point_is_given_to_one_new_point_at_most() {
        let mut world = World::new();
        let (a, b) = (world.spawn(), world.spawn());
        let mut cache = ImpulseCache::default();
        cache.record((a, b, [0, 0, 1, 1]), held(5.0, Vec3::ZERO));
        cache.record((a, b, [0, 0, 1, 2]), held(7.0, Vec3::new(1.0, 0.0, 0.0)));
        cache.commit();

        // Two new ids both near the first old point: the nearer takes it,
        // the other starts cold.
        let near = [
            point(8, Vec3::new(0.005, 0.0, 0.0)),
            point(9, Vec3::new(0.001, 0.0, 0.0)),
        ];
        let warm = cache.warm_start((a, b), &near);
        assert_eq!((warm[0].normal, warm[1].normal), (0.0, 5.0));

        // A point keeping its id keeps its impulse, even when a new id
        // nearer that place is in the same contact.
        let kept = [point(10, Vec3::ZERO), point(1, Vec3::new(0.01, 0.0, 0.0))];
        let warm = cache.warm_start((a, b), &kept);
        assert_eq!((warm[0].normal, warm[1].normal), (0.0, 5.0));
    }
}
