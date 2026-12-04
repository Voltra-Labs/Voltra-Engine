//! Every collider of a step, placed: its geometry, its pose and its bounds.
//!
//! Building parry geometry is not free — a hull is a quickhull, a mesh a
//! BVH — and a collider changes far less often than it moves, so the
//! geometry is kept per entity and rebuilt only when the component or the
//! scale it was built under changes. What is placed each step is the pose.

use fanalor_assets::Meshes;
use fanalor_ecs::hash::{FastMap, FastSet};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, Collider3D, RigidBody3D};
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::math::Pose;
use parry3d::shape::SharedShape;

use crate::shape::{self, ShapeError};
use crate::usable;

/// One collider as a step sees it.
#[derive(Clone)]
pub struct Placed {
    /// Whose collider.
    pub entity: Entity,
    /// The geometry, scaled.
    pub shape: SharedShape,
    /// Where the geometry sits in the world, offset applied.
    pub pose: Pose,
    /// The offset in the entity's space, scaled: where the shape's centre
    /// is relative to the entity's origin before it turns.
    pub offset: Vec3,
    /// The world bounds, grown by the contact margin.
    pub aabb: Aabb,
    /// Whether its entity has a dynamic body: only a pair with one is
    /// worth colliding.
    pub dynamic: bool,
}

/// A collider's geometry, and what it was built from.
struct Built {
    collider: Collider3D,
    scale: Vec3,
    shape: Result<SharedShape, ShapeError>,
}

/// The geometry of every collider, kept between steps.
#[derive(Default)]
pub struct ShapeCache {
    built: FastMap<Entity, Built>,
    /// Entities whose collider was refused, so each is said once until
    /// it changes.
    warned: FastSet<Entity>,
}

impl std::fmt::Debug for ShapeCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShapeCache")
            .field("built", &self.built.len())
            .field("warned", &self.warned.len())
            .finish()
    }
}

impl ShapeCache {
    /// Forgets every shape: a new scene builds its own.
    pub fn clear(&mut self) {
        self.built.clear();
        self.warned.clear();
    }

    /// How many colliders have geometry kept.
    pub fn len(&self) -> usize {
        self.built.len()
    }

    /// Whether no collider has geometry kept.
    pub fn is_empty(&self) -> bool {
        self.built.is_empty()
    }

    /// Every collider in `world` that can collide, placed, bounds grown by
    /// `margin`. A collider is left out — and said why, once — when its
    /// shape cannot be built, its transform cannot be simulated
    /// ([`usable::world_pose`]), or it is a mesh on a dynamic body.
    pub fn place(&mut self, world: &World, meshes: &Meshes, margin: f32) -> Vec<Placed> {
        let mut seen = FastSet::default();
        let mut placed = Vec::new();
        for (entity, collider) in world.query::<Collider3D>() {
            seen.insert(entity);
            let transform = match usable::world_pose(world, entity) {
                Ok(transform) => transform,
                Err(why) => {
                    self.warn(entity, &why.to_string());
                    continue;
                }
            };
            let transform = &transform;
            let body = world.get::<RigidBody3D>(entity);
            if let Some(problem) = collider.problem(body) {
                self.warn(entity, problem);
                continue;
            }
            let shape = match self.shape_of(entity, collider, transform.scale, meshes) {
                Ok(shape) => shape,
                Err(error) => {
                    let error = error.to_string();
                    self.warn(entity, &error);
                    continue;
                }
            };
            let offset = collider.offset * transform.scale;
            let pose = shape::pose(transform, collider.offset);
            let aabb = shape.compute_aabb(&pose).loosened(margin);
            placed.push(Placed {
                entity,
                shape,
                pose,
                offset,
                aabb,
                dynamic: body.is_some_and(|body| body.body_type == BodyType::Dynamic),
            });
        }
        // A despawned collider, or one whose component was removed, takes
        // its geometry with it.
        self.built.retain(|entity, _| seen.contains(entity));
        self.warned.retain(|entity| seen.contains(entity));
        placed
    }

    /// The geometry of `collider` under `scale`, built if it was not, or
    /// was built from something else.
    fn shape_of(
        &mut self,
        entity: Entity,
        collider: &Collider3D,
        scale: Vec3,
        meshes: &Meshes,
    ) -> Result<SharedShape, ShapeError> {
        let current = self
            .built
            .get(&entity)
            .is_some_and(|built| built.scale == scale && built.collider == *collider);
        if !current {
            // A changed collider gets a fresh chance to be said wrong.
            self.warned.remove(&entity);
            self.built.insert(
                entity,
                Built {
                    collider: collider.clone(),
                    scale,
                    shape: shape::build(&collider.shape, scale, meshes),
                },
            );
        }
        self.built
            .get(&entity)
            .expect("inserted above when missing")
            .shape
            .clone()
    }

    /// Says once why `entity`'s collider is left out.
    fn warn(&mut self, entity: Entity, why: &str) {
        if self.warned.insert(entity) {
            log::warn!("{entity:?}'s Collider3D does not collide: {why}");
        }
    }
}
