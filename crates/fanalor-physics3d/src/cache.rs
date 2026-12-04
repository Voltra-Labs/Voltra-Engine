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
    /// What `key` needed last step; failing that, what the pair's nearest
    /// point to `point` needed, if one is within [`MATCH_DISTANCE`]; or
    /// nothing for a new point.
    pub fn warm_start(&self, key: ContactKey, point: Vec3) -> CachedImpulse {
        let old = self.current.of((key.0, key.1));
        if let Some((_, impulse)) = old.iter().find(|(id, _)| *id == key.2) {
            return *impulse;
        }
        old.iter()
            .map(|(_, impulse)| (impulse.point.distance_squared(point), impulse))
            .filter(|(distance, _)| *distance <= MATCH_DISTANCE * MATCH_DISTANCE)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, impulse)| *impulse)
            .unwrap_or_default()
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

    #[test]
    fn a_point_is_read_only_after_its_step_is_committed_and_then_forgotten() {
        let mut world = World::new();
        let (a, b) = (world.spawn(), world.spawn());
        let key = (a, b, [0, 0, 1, 2]);
        let impulse = CachedImpulse {
            normal: 3.0,
            tangent: Vec3::X,
            point: Vec3::ZERO,
        };
        let mut cache = ImpulseCache::default();

        cache.record(key, impulse);
        assert_eq!(cache.warm_start(key, Vec3::ONE), CachedImpulse::default());
        cache.commit();
        assert_eq!(cache.warm_start(key, Vec3::ONE), impulse);
        assert_eq!(
            cache.warm_start((a, b, [0, 0, 1, 3]), Vec3::ONE),
            CachedImpulse::default(),
            "a new feature far from the old point starts cold"
        );
        assert_eq!(
            cache.warm_start((a, b, [0, 0, 1, 3]), Vec3::new(0.0, 0.01, 0.0)),
            impulse,
            "a new feature where the old point was takes its impulse"
        );
        cache.commit();
        assert!(cache.is_empty());
    }
}
