//! Every collider of a step, placed: its geometry, its pose, its bounds,
//! and the body it moves with.
//!
//! Building parry geometry is not free — a hull is a quickhull, a mesh a
//! BVH — and a collider changes far less often than it moves, so the
//! geometry is kept per entity and rebuilt only when the component, the
//! scale it was built under or the mesh it was read from changes. What is
//! placed each step is the pose.
//!
//! **Compounds** (docs/decisions/3d-overview.md, "Bodies, children and
//! compounds"): a collider joins the body on its entity or, failing that,
//! the nearest body above it — its [`owner`] — its pose relative to the
//! body composed from the hierarchy here, every step. A collider with no
//! body above it is static, where the hierarchy puts it.

pub mod owner;

use fanalor_assets::{AssetPath, Meshes};
use fanalor_ecs::hash::{FastMap, FastSet};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    BodyType, Collider3D, ColliderShape3D, CollisionLayers, PhysicsMaterial, RigidBody3D, Sensor,
    Transform3D,
};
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
    /// The entity it moves with: its compound's body, or itself when no
    /// body is on it or above it (static).
    pub owner: Entity,
    /// The geometry, scaled.
    pub shape: SharedShape,
    /// Where the geometry sits in the world, offset applied.
    pub pose: Pose,
    /// The owner's frame in the world: its body's translation and
    /// rotation, or the collider entity's own for a static collider.
    pub frame: Pose,
    /// Where the geometry sits in that frame: what the body's mass is
    /// summed from.
    pub local: Pose,
    /// The world bounds, grown by the contact margin.
    pub aabb: Aabb,
    /// Whether its owner is a dynamic body: only a pair with one, or with
    /// a sensor, is worth colliding.
    pub dynamic: bool,
    /// Whether it is a [`Sensor`]: detected, never solved, and weighing
    /// nothing in its body.
    pub sensor: bool,
    /// What it is on and looks at: its own [`CollisionLayers`], else its
    /// body's — set once on a compound, every collider of it follows —
    /// else every layer.
    pub layers: CollisionLayers,
    /// Its surface: its own [`PhysicsMaterial`], else its body's.
    pub material: Option<PhysicsMaterial>,
}

/// A collider's geometry, and what it was built from.
struct Built {
    collider: Collider3D,
    scale: Vec3,
    /// The revision of the mesh it was read from, if it is a mesh's: a
    /// model re-imported, or loaded since, is built again.
    revision: Option<u64>,
    shape: Result<SharedShape, ShapeError>,
}

/// The geometry of every collider, kept between steps.
#[derive(Default)]
pub struct ShapeCache {
    built: FastMap<Entity, Built>,
    /// Entities whose collider was refused, so each is said once until
    /// it changes.
    warned: FastSet<Entity>,
    /// Model meshes found not loaded, said once per mesh rather than per
    /// collider: a level is hundreds of colliders over a few meshes.
    unloaded: FastSet<AssetPath>,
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
        self.unloaded.clear();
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
    /// shape cannot be built, its transform or its body's cannot be
    /// simulated ([`usable`]), or its shape is refused in its body
    /// ([`Collider3D::problem`]: a triangle mesh in a dynamic compound).
    pub fn place(&mut self, world: &World, meshes: &Meshes, margin: f32) -> Vec<Placed> {
        let mut seen = FastSet::default();
        let mut placed = Vec::new();
        for (entity, collider) in world.query::<Collider3D>() {
            seen.insert(entity);
            let owner = owner::of(world, entity);
            let body = owner.and_then(|owner| world.get::<RigidBody3D>(owner));
            let (transform, frame) = match self.poses(world, entity, owner) {
                Ok(poses) => poses,
                Err(why) => {
                    self.warn(entity, &why);
                    continue;
                }
            };
            if let Some(problem) = collider.problem(body) {
                self.warn(entity, problem);
                continue;
            }
            let shape = match self.shape_of(entity, collider, transform.scale, meshes) {
                Ok(shape) => shape,
                Err(error) => {
                    self.refused(entity, &error);
                    continue;
                }
            };
            let pose = shape::pose(&transform, collider.offset);
            let aabb = shape.compute_aabb(&pose).loosened(margin);
            let owner = owner.unwrap_or(entity);
            let layers = world
                .get::<CollisionLayers>(entity)
                .or_else(|| world.get::<CollisionLayers>(owner))
                .copied()
                .unwrap_or_default();
            let material = world
                .get::<PhysicsMaterial>(entity)
                .or_else(|| world.get::<PhysicsMaterial>(owner))
                .copied();
            placed.push(Placed {
                entity,
                owner,
                shape,
                local: frame.inv_mul(&pose),
                pose,
                frame,
                aabb,
                dynamic: body.is_some_and(|body| body.body_type == BodyType::Dynamic),
                sensor: world.get::<Sensor>(entity).is_some(),
                layers,
                material,
            });
        }
        // A despawned collider, or one whose component was removed, takes
        // its geometry with it.
        self.built.retain(|entity, _| seen.contains(entity));
        self.warned.retain(|entity| seen.contains(entity));
        placed
    }

    /// The collider's world transform, and its owner's frame: the body's
    /// pose when it has one (a body is a root, its transform read as world
    /// space), else the collider's own.
    fn poses(
        &self,
        world: &World,
        entity: Entity,
        owner: Option<Entity>,
    ) -> Result<(Transform3D, Pose), String> {
        let transform = usable::composed_pose(world, entity).map_err(|why| why.to_string())?;
        // The body's own collider too: a body the step refuses (a parented
        // one, from a broken file) takes every collider it has with it,
        // never leaving the one on its entity behind as a static obstacle.
        let frame = match owner {
            Some(owner) => {
                let body = usable::world_pose(world, owner)
                    .map_err(|why| format!("the body it belongs to is not simulated: {why}"))?;
                Pose::from_parts(body.translation, body.rotation)
            }
            None => Pose::from_parts(transform.translation, transform.rotation),
        };
        Ok((transform, frame))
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
        let revision = match &collider.shape {
            ColliderShape3D::Mesh { mesh, .. } => meshes.revision_of(mesh),
            _ => None,
        };
        let current = self.built.get(&entity).is_some_and(|built| {
            built.scale == scale && built.revision == revision && built.collider == *collider
        });
        if !current {
            // A changed collider gets a fresh chance to be said wrong.
            self.warned.remove(&entity);
            self.built.insert(
                entity,
                Built {
                    collider: collider.clone(),
                    scale,
                    revision,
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

    /// Says once why `entity`'s shape could not be built — once per mesh
    /// for a model that is not loaded.
    fn refused(&mut self, entity: Entity, error: &ShapeError) {
        if let ShapeError::NotLoaded(path) = error {
            if self.unloaded.insert(path.clone()) {
                log::warn!("a Collider3D does not collide yet: {error}");
            }
            return;
        }
        self.warn(entity, &error.to_string());
    }

    /// Says once why `entity`'s collider is left out.
    fn warn(&mut self, entity: Entity, why: &str) {
        if self.warned.insert(entity) {
            log::warn!("{entity:?}'s Collider3D does not collide: {why}");
        }
    }
}
