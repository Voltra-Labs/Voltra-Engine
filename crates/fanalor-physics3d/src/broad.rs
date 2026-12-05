//! Which colliders might touch: sweep-and-prune over world bounds.
//!
//! 2D's broad phase in one more dimension: sort the bounds by their low
//! end along one axis, walk forward while the next one still starts before
//! the current one ends, and test the other two axes. The axis is the one
//! the colliders are most spread along this step, so a level laid out on
//! the ground plane is swept along the ground rather than up through
//! every stack at once — the choice Bullet's and Box2D v2's SAP leave to
//! the user, made per step because it costs one pass.

use fanalor_jobs::JobPool;

use crate::colliders::Placed;

/// How many colliders a step must have before the sweep is spread over
/// threads.
pub const PARALLEL_COLLIDERS: usize = 256;

/// The pairs of one step.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Sweep {
    /// Indices into the placed colliders, `(low, high)` by entity index,
    /// sorted: a deterministic order for the solver.
    pub pairs: Vec<(usize, usize)>,
    /// How many bound pairs were compared, for the benchmark.
    pub tests: usize,
}

/// Every pair of `placed` whose bounds overlap and which can matter: at
/// least one side dynamic or a sensor (2D's rule: static and kinematic
/// geometry never collides with itself, a sensor still reports what it
/// overlaps), not two colliders of one compound, and each side on a layer
/// the other looks at ([`CollisionLayers`](fanalor_scene::CollisionLayers),
/// symmetric). With `jobs`, [`PARALLEL_COLLIDERS`] or more are swept in
/// parallel; the pairs come out the same.
pub fn sweep(placed: &[Placed], jobs: Option<&JobPool>) -> Sweep {
    let axis = widest_axis(placed);
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    // The bounds copied out, sorted, into one tight array the walk reads
    // in order: walking `placed` through an index list was a cache miss
    // per test, and a pile tests every body against a few hundred
    // (stage 148's gate).
    let mut sorted: Vec<Entry> = placed
        .iter()
        .enumerate()
        .map(|(slot, collider)| Entry {
            low: collider.aabb.mins[axis],
            high: collider.aabb.maxs[axis],
            across: [
                collider.aabb.mins[u],
                collider.aabb.maxs[u],
                collider.aabb.mins[v],
                collider.aabb.maxs[v],
            ],
            order: collider.entity.index(),
            owner: collider.owner,
            slot,
            moves: collider.dynamic || collider.sensor,
            layers: collider.layers.layers,
            mask: collider.layers.mask,
        })
        .collect();
    sorted.sort_unstable_by(|a, b| a.low.total_cmp(&b.low).then(a.order.cmp(&b.order)));

    // The walk split into runs of starting entries, one job each: every
    // run reads the whole sorted array and writes only its own pairs.
    let runs = match jobs {
        Some(jobs) if sorted.len() >= PARALLEL_COLLIDERS => jobs.threads() * 4,
        _ => 1,
    };
    let length = sorted.len().div_ceil(runs).max(1);
    let mut parts: Vec<Run> = (0..sorted.len())
        .step_by(length)
        .map(|start| Run {
            starts: start..(start + length).min(sorted.len()),
            keyed: Vec::new(),
            tests: 0,
        })
        .collect();
    match jobs {
        Some(jobs) if parts.len() > 1 => {
            jobs.for_each_chunk_mut(&mut parts, 1, |_, chunk| {
                chunk.iter_mut().for_each(|run| run.walk(&sorted));
            });
        }
        _ => parts.iter_mut().for_each(|run| run.walk(&sorted)),
    }

    let mut found = Sweep::default();
    let mut keyed = Vec::new();
    for run in parts {
        found.tests += run.tests;
        keyed.extend(run.keyed);
    }
    keyed.sort_unstable_by_key(|&(order, _)| order);
    found.pairs = keyed.into_iter().map(|(_, pair)| pair).collect();
    found
}

/// The pairs found starting from some of the sorted entries.
struct Run {
    /// Which entries this run starts from.
    starts: std::ops::Range<usize>,
    /// What it found, each pair with the entity indices it sorts by.
    keyed: Vec<((u32, u32), (usize, usize))>,
    /// How many bound pairs it compared.
    tests: usize,
}

impl Run {
    fn walk(&mut self, sorted: &[Entry]) {
        for i in self.starts.clone() {
            let a = &sorted[i];
            for b in sorted[i + 1..].iter().take_while(|b| b.low <= a.high) {
                self.tests += 1;
                if (a.moves || b.moves)
                    && a.owner != b.owner
                    && a.mask & b.layers != 0
                    && b.mask & a.layers != 0
                    && a.across[0] <= b.across[1]
                    && a.across[1] >= b.across[0]
                    && a.across[2] <= b.across[3]
                    && a.across[3] >= b.across[2]
                {
                    self.keyed.push(if a.order <= b.order {
                        ((a.order, b.order), (a.slot, b.slot))
                    } else {
                        ((b.order, a.order), (b.slot, a.slot))
                    });
                }
            }
        }
    }
}

/// One collider's bounds as the sweep reads them.
struct Entry {
    /// Low end along the sweep axis.
    low: f32,
    /// High end along the sweep axis.
    high: f32,
    /// Low and high along each of the other two axes.
    across: [f32; 4],
    /// The entity's index: ties and pairs are ordered by it.
    order: u32,
    /// What it moves with: two colliders of one compound never pair.
    owner: fanalor_ecs::Entity,
    /// Its index in `placed`.
    slot: usize,
    /// Whether a pair with it is worth testing: it has a dynamic body or
    /// is a sensor.
    moves: bool,
    /// The layers it is on.
    layers: u32,
    /// The layers it looks at.
    mask: u32,
}

/// The axis the bounds' centres vary most along.
fn widest_axis(placed: &[Placed]) -> usize {
    if placed.len() < 2 {
        return 0;
    }
    let count = placed.len() as f32;
    let centres = placed.iter().map(|collider| collider.aabb.center());
    let mean = centres
        .clone()
        .fold(fanalor_render::glam::Vec3::ZERO, |sum, c| sum + c)
        / count;
    let spread = centres.fold(fanalor_render::glam::Vec3::ZERO, |sum, c| {
        let d = c - mean;
        sum + d * d
    });
    if !spread.is_finite() {
        return 0;
    }
    if spread.x >= spread.y && spread.x >= spread.z {
        0
    } else if spread.y >= spread.z {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colliders::ShapeCache;
    use fanalor_assets::Meshes;
    use fanalor_ecs::Entity;
    use fanalor_ecs::World;
    use fanalor_render::glam::Vec3;
    use fanalor_scene::{Collider3D, RigidBody3D, Transform3D};

    fn cube(world: &mut World, at: Vec3, body: Option<RigidBody3D>) -> Entity {
        let entity = world.spawn();
        world.insert(entity, Transform3D::from_translation(at));
        world.insert(entity, Collider3D::cuboid(Vec3::splat(0.5)));
        if let Some(body) = body {
            world.insert(entity, body);
        }
        entity
    }

    fn pairs(world: &World) -> Vec<(Entity, Entity)> {
        let placed = ShapeCache::default().place(world, &Meshes::new(), 0.0);
        sweep(&placed, None)
            .pairs
            .into_iter()
            .map(|(a, b)| (placed[a].entity, placed[b].entity))
            .collect()
    }

    #[test]
    fn overlapping_cubes_are_a_pair_and_distant_ones_are_not() {
        let mut world = World::new();
        let a = cube(&mut world, Vec3::ZERO, Some(RigidBody3D::new_dynamic(1.0)));
        let b = cube(
            &mut world,
            Vec3::new(0.0, 0.0, 0.9),
            Some(RigidBody3D::new_dynamic(1.0)),
        );
        cube(
            &mut world,
            Vec3::new(0.0, 0.0, 9.0),
            Some(RigidBody3D::new_dynamic(1.0)),
        );

        assert_eq!(pairs(&world), vec![(a, b)]);
    }

    #[test]
    fn bounds_apart_on_one_axis_only_are_not_a_pair() {
        let mut world = World::new();
        cube(&mut world, Vec3::ZERO, Some(RigidBody3D::new_dynamic(1.0)));
        cube(
            &mut world,
            Vec3::new(0.2, 3.0, 0.2),
            Some(RigidBody3D::new_dynamic(1.0)),
        );

        assert!(pairs(&world).is_empty());
    }

    #[test]
    fn static_geometry_never_pairs_with_itself() {
        let mut world = World::new();
        cube(&mut world, Vec3::ZERO, None);
        cube(
            &mut world,
            Vec3::new(0.5, 0.0, 0.0),
            Some(RigidBody3D::new_static()),
        );
        cube(
            &mut world,
            Vec3::new(0.0, 0.5, 0.0),
            Some(RigidBody3D::new_kinematic()),
        );

        assert!(pairs(&world).is_empty());
    }

    #[test]
    fn a_compound_never_pairs_with_itself_and_layers_and_sensors_filter() {
        use fanalor_scene::{hierarchy, CollisionLayers, SceneId, Sensor};
        let mut world = World::new();
        let body = cube(&mut world, Vec3::ZERO, Some(RigidBody3D::new_dynamic(1.0)));
        world.insert(body, SceneId::new());
        let part = cube(&mut world, Vec3::new(0.5, 0.0, 0.0), None);
        hierarchy::set_parent(&mut world, part, body).expect("a collider joins its body");
        // Two walls overlapping each other: static, so no pair...
        let wall = cube(&mut world, Vec3::new(0.0, 5.0, 0.0), None);
        let trigger = cube(&mut world, Vec3::new(0.5, 5.0, 0.0), None);
        // ...unless one is a sensor, which reports what it overlaps.
        world.insert(trigger, Sensor);
        // The body on layer 0 — its part follows it — and a ghost on layer
        // 1, looking only at layer 1, touching both.
        world.insert(body, CollisionLayers::on(0));
        let ghost = cube(
            &mut world,
            Vec3::new(-0.5, 0.0, 0.0),
            Some(RigidBody3D::new_dynamic(1.0)),
        );
        world.insert(ghost, CollisionLayers::on(1).looking_at(1));

        assert_eq!(pairs(&world), vec![(wall, trigger)]);
    }

    #[test]
    fn nothing_placed_is_no_pair() {
        assert_eq!(sweep(&[], None), Sweep::default());
    }
}
