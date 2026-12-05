//! A collider's wireframe: the edges of the geometry the step collides
//! with, for the editor to draw over the 3D view.
//!
//! Drawn from the built parry shape rather than from the component, so
//! what is drawn is what collides — a capsule no taller than it is wide is
//! the ball it collides as, a model's convex collider is the hull of its
//! mesh — and a collider that cannot be built draws nothing (the inspector
//! says why). A hull or a mesh is not free to build, so each entity's edges
//! are kept until its collider, its scale or its mesh changes, as the
//! step's own [`ShapeCache`](crate::colliders::ShapeCache) keeps shapes.

use fanalor_assets::Meshes;
use fanalor_ecs::hash::{FastMap, FastSet};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, ColliderShape3D};
use parry3d::shape::Shape;

use crate::shape;
use crate::usable;

/// How many straight pieces stand in for a circle of a ball, capsule or
/// cylinder.
pub const ROUND_SEGMENTS: u32 = 24;

/// One edge, two points.
pub type Edge3D = (Vec3, Vec3);

/// What one entity's edges were built from.
struct Kept {
    collider: Collider3D,
    scale: Vec3,
    revision: Option<u64>,
    /// In the collider's frame: scaled, not yet placed.
    edges: Vec<Edge3D>,
}

/// Every drawn collider's edges, kept between frames.
#[derive(Default)]
pub struct OutlineCache {
    kept: FastMap<Entity, Kept>,
    /// Entities asked about since the last [`OutlineCache::sweep`].
    asked: FastSet<Entity>,
}

impl std::fmt::Debug for OutlineCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutlineCache")
            .field("kept", &self.kept.len())
            .finish()
    }
}

impl OutlineCache {
    /// An empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// `entity`'s collider's edges in the world, where the hierarchy puts
    /// it: empty when it has no collider, a transform that cannot be
    /// placed, or a shape that cannot be built.
    pub fn edges(&mut self, world: &World, entity: Entity, meshes: &Meshes) -> Vec<Edge3D> {
        let Some(collider) = world.get::<Collider3D>(entity) else {
            return Vec::new();
        };
        let Ok(transform) = usable::composed_pose(world, entity) else {
            return Vec::new();
        };
        self.asked.insert(entity);
        let revision = match &collider.shape {
            ColliderShape3D::Mesh { mesh, .. } => meshes.revision_of(mesh),
            _ => None,
        };
        let current = self.kept.get(&entity).is_some_and(|kept| {
            kept.scale == transform.scale && kept.revision == revision && kept.collider == *collider
        });
        if !current {
            let edges = shape::build(&collider.shape, transform.scale, meshes)
                .map(|built| local_edges(&*built.0))
                .unwrap_or_default();
            self.kept.insert(
                entity,
                Kept {
                    collider: collider.clone(),
                    scale: transform.scale,
                    revision,
                    edges,
                },
            );
        }
        let pose = shape::pose(&transform, collider.offset);
        self.kept
            .get(&entity)
            .map(|kept| {
                kept.edges
                    .iter()
                    .map(|&(a, b)| (pose * a, pose * b))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Forgets every entity not asked about since the last sweep: a
    /// selection that moved on takes its edges with it.
    pub fn sweep(&mut self) {
        let asked = std::mem::take(&mut self.asked);
        self.kept.retain(|entity, _| asked.contains(entity));
    }

    /// How many entities' edges are kept.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    /// Whether none are.
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}

/// The edges of `shape` in its own frame. A mesh's edge shared by two
/// triangles is drawn once.
fn local_edges(shape: &dyn Shape) -> Vec<Edge3D> {
    let lines = |(points, indices): (Vec<Vec3>, Vec<[u32; 2]>)| -> Vec<Edge3D> {
        indices
            .iter()
            .map(|[a, b]| (points[*a as usize], points[*b as usize]))
            .collect()
    };
    if let Some(ball) = shape.as_ball() {
        return lines(ball.to_outline(ROUND_SEGMENTS));
    }
    if let Some(cuboid) = shape.as_cuboid() {
        return lines(cuboid.to_outline());
    }
    if let Some(capsule) = shape.as_capsule() {
        return lines(capsule.to_outline(ROUND_SEGMENTS));
    }
    if let Some(cylinder) = shape.as_cylinder() {
        return lines(cylinder.to_outline(ROUND_SEGMENTS));
    }
    if let Some(hull) = shape.as_convex_polyhedron() {
        let points = hull.points();
        return hull
            .edges()
            .iter()
            .map(|edge| {
                let [a, b] = edge.vertices;
                (points[a as usize], points[b as usize])
            })
            .collect();
    }
    if let Some(mesh) = shape.as_trimesh() {
        let points = mesh.vertices();
        let mut seen: FastSet<(u32, u32)> = FastSet::default();
        let mut out = Vec::new();
        for triangle in mesh.indices() {
            for (a, b) in [
                (triangle[0], triangle[1]),
                (triangle[1], triangle[2]),
                (triangle[2], triangle[0]),
            ] {
                if seen.insert((a.min(b), a.max(b))) {
                    out.push((points[a as usize], points[b as usize]));
                }
            }
        }
        return out;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Quat;
    use fanalor_scene::Transform3D;

    #[test]
    fn a_box_draws_twelve_edges_where_the_hierarchy_puts_it_and_is_kept() {
        let mut world = World::new();
        let entity = world.spawn();
        world.insert(
            entity,
            Transform3D::from_translation(Vec3::new(5.0, 0.0, 0.0)),
        );
        world.insert(
            entity,
            Collider3D::new(ColliderShape3D::Box {
                half_extents: Vec3::splat(0.5),
            }),
        );
        let meshes = Meshes::new();
        let mut cache = OutlineCache::new();

        let edges = cache.edges(&world, entity, &meshes);

        assert_eq!(edges.len(), 12);
        assert!(edges
            .iter()
            .all(|(a, b)| (a.x - 5.0).abs() <= 0.5 + 1e-5 && (b.x - 5.0).abs() <= 0.5 + 1e-5));
        if let Some(transform) = world.get_mut::<Transform3D>(entity) {
            transform.rotation = Quat::from_rotation_y(1.0);
        }
        assert_eq!(cache.edges(&world, entity, &meshes).len(), 12);
        assert_eq!(cache.len(), 1);
        cache.sweep();
        cache.sweep();
        assert!(cache.is_empty(), "nothing asked since: forgotten");
    }
}
