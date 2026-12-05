//! The solver's working copy of every body, gathered once and scattered
//! once per step.
//!
//! As in 2D: the solver never touches a component mid-step. It works on
//! velocities and on how far each body has moved and turned since the step
//! began, and writes the world exactly once at the end. What 3D adds is the
//! inertia *tensor*, which is put in world space here, at gather, from the
//! pose the step starts at — the turn within one fixed step is small enough
//! for the sub-steps to share it, which is what Box2D's 2D scalar inertia
//! gets for free.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat3, Quat, Vec3};
use fanalor_scene::{BodyType, RigidBody3D, Transform3D};
use parry3d::math::Pose;

use crate::colliders::Placed;
use crate::mass::{self, Mass};
use crate::sleep::Sleep;
use crate::usable::{self, Unusable, Warnings};

/// One body, as the solver moves it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverBody {
    /// The entity it is.
    pub entity: Entity,
    /// How it moves. A collider with no body is static.
    pub body_type: BodyType,
    /// Metres per second, of the centre of mass.
    pub velocity: Vec3,
    /// Radians per second, world axes.
    pub angular_velocity: Vec3,
    /// How far the centre of mass has moved since the step began.
    pub delta_position: Vec3,
    /// How far it has turned since the step began.
    pub delta_rotation: Quat,
    /// Per world axis: `1 / mass`, or zero along a locked axis and for a
    /// body that cannot be pushed.
    pub inverse_mass: Vec3,
    /// The inverse inertia tensor, in world space at the step's start,
    /// locked axes removed.
    pub inverse_inertia: Mat3,
    /// One per free world axis of travel, zero per locked one.
    pub linear_mask: Vec3,
    /// One per free world axis of turning, zero per locked one.
    pub angular_mask: Vec3,
    /// Multiplier on gravity.
    pub gravity_scale: f32,
    /// Fraction of speed shed per second.
    pub linear_damping: f32,
    /// Fraction of spin shed per second.
    pub angular_damping: f32,
    /// The centre of mass in the world when the step began.
    pub centre: Vec3,
    /// The orientation when the step began.
    pub rotation: Quat,
    /// The centre of mass in the entity's space (scaled, unturned).
    pub local_centre: Vec3,
    /// Asleep ([`crate::sleep`]): neither integrated nor written back,
    /// and no contact of it is solved.
    pub asleep: bool,
}

impl SolverBody {
    /// A body nothing moves: static geometry, or a collider with no body,
    /// whose frame is `frame`.
    fn immovable(entity: Entity, frame: &Pose) -> Self {
        Self {
            entity,
            body_type: BodyType::Static,
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            delta_position: Vec3::ZERO,
            delta_rotation: Quat::IDENTITY,
            inverse_mass: Vec3::ZERO,
            inverse_inertia: Mat3::ZERO,
            linear_mask: Vec3::ZERO,
            angular_mask: Vec3::ZERO,
            gravity_scale: 0.0,
            linear_damping: 0.0,
            angular_damping: 0.0,
            centre: frame.translation,
            rotation: frame.rotation,
            local_centre: Vec3::ZERO,
            asleep: false,
        }
    }

    /// `body` at `transform`, weighed from its solid `colliders`.
    fn from_body(
        entity: Entity,
        body: &RigidBody3D,
        transform: &Transform3D,
        colliders: &[&Placed],
    ) -> Self {
        let linear_mask = free(body.lock_translation);
        let angular_mask = free(body.lock_rotation);
        let rotation = transform.rotation.normalize();
        let Mass {
            inverse_mass,
            local_centre,
            inverse_inertia_local,
        } = match body.body_type {
            BodyType::Dynamic => mass::of(body.mass, colliders),
            _ => Mass::IMMOVABLE,
        };
        let turn = Mat3::from_quat(rotation);
        let world_inverse_inertia = turn * inverse_inertia_local * turn.transpose();
        let lock = Mat3::from_diagonal(angular_mask);
        let (velocity, angular_velocity) = match body.body_type {
            BodyType::Static => (Vec3::ZERO, Vec3::ZERO),
            _ => (body.velocity, body.angular_velocity),
        };
        Self {
            entity,
            body_type: body.body_type,
            velocity: velocity * linear_mask,
            angular_velocity: angular_velocity * angular_mask,
            delta_position: Vec3::ZERO,
            delta_rotation: Quat::IDENTITY,
            inverse_mass: Vec3::splat(inverse_mass) * linear_mask,
            inverse_inertia: lock * world_inverse_inertia * lock,
            linear_mask,
            angular_mask,
            gravity_scale: body.gravity_scale,
            linear_damping: body.linear_damping,
            angular_damping: body.angular_damping,
            centre: transform.translation + rotation * local_centre,
            rotation,
            local_centre,
            asleep: false,
        }
    }

    /// Whether nothing can push it.
    pub fn is_immovable(&self) -> bool {
        self.inverse_mass == Vec3::ZERO && self.inverse_inertia == Mat3::ZERO
    }

    /// The velocity of the point `arm` away from the centre of mass.
    pub fn velocity_at(&self, arm: Vec3) -> Vec3 {
        self.velocity + self.angular_velocity.cross(arm)
    }
}

/// One per locked flag: zero where locked.
fn free(locks: [bool; 3]) -> Vec3 {
    Vec3::new(
        if locks[0] { 0.0 } else { 1.0 },
        if locks[1] { 0.0 } else { 1.0 },
        if locks[2] { 0.0 } else { 1.0 },
    )
}

/// Every body of a step, by entity.
#[derive(Debug, Default)]
pub struct SolverBodies {
    bodies: Vec<SolverBody>,
    index: FastMap<Entity, usize>,
}

impl SolverBodies {
    /// A body per `RigidBody3D` whose transform can be simulated
    /// ([`usable::world_pose`]), weighed from its compound — every solid
    /// collider placed with it as owner — and an immovable one per static
    /// collider. A body `sleep` holds asleep is frozen. A refused body, and
    /// a velocity that is not finite — simulated from rest — are said once
    /// through `warnings`.
    pub fn gather(
        world: &World,
        colliders: &[Placed],
        sleep: &Sleep,
        warnings: &mut Warnings,
    ) -> Self {
        // Each owner's solid colliders, one run each of one sorted list: a
        // pile of a thousand bodies is not a thousand allocations a step.
        let mut solid: Vec<&Placed> = colliders.iter().filter(|placed| !placed.sensor).collect();
        solid.sort_by_key(|placed| placed.owner.index());
        let mut compounds: FastMap<Entity, (usize, usize)> = FastMap::default();
        let mut start = 0;
        for (index, placed) in solid.iter().enumerate() {
            if solid
                .get(index + 1)
                .is_none_or(|next| next.owner != placed.owner)
            {
                compounds.insert(placed.owner, (start, index + 1));
                start = index + 1;
            }
        }
        let mut bodies = Vec::new();
        let mut index = FastMap::default();
        for (entity, body) in world.query::<RigidBody3D>() {
            let transform = match usable::world_pose(world, entity) {
                Ok(transform) => transform,
                Err(why) => {
                    warnings.say(entity, RigidBody3D::NAME, why);
                    continue;
                }
            };
            let mut body = *body;
            if body.velocity.is_finite() && body.angular_velocity.is_finite() {
                warnings.clear(entity);
            } else {
                warnings.say(entity, RigidBody3D::NAME, Unusable::Velocity);
                body.velocity = Vec3::ZERO;
                body.angular_velocity = Vec3::ZERO;
            }
            index.insert(entity, bodies.len());
            let compound = compounds
                .get(&entity)
                .map_or(&[][..], |&(start, end)| &solid[start..end]);
            bodies.push(SolverBody {
                asleep: sleep.is_asleep(entity),
                ..SolverBody::from_body(entity, &body, &transform, compound)
            });
        }
        for placed in colliders {
            if index.contains_key(&placed.owner) {
                continue;
            }
            index.insert(placed.owner, bodies.len());
            bodies.push(SolverBody::immovable(placed.owner, &placed.frame));
        }
        warnings.retain(|entity| world.get::<RigidBody3D>(entity).is_some());
        Self { bodies, index }
    }

    /// The slot of `entity`'s body, if it has one this step.
    pub fn index_of(&self, entity: Entity) -> Option<usize> {
        self.index.get(&entity).copied()
    }

    /// The body in slot `index`.
    pub fn get(&self, index: usize) -> &SolverBody {
        &self.bodies[index]
    }

    /// How many bodies there are.
    pub fn len(&self) -> usize {
        self.bodies.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    /// Every body, to integrate.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut SolverBody> {
        self.bodies.iter_mut()
    }

    /// Two distinct bodies at once, for a constraint between them.
    pub fn pair_mut(&mut self, a: usize, b: usize) -> (&mut SolverBody, &mut SolverBody) {
        assert_ne!(a, b, "a body cannot be in contact with itself");
        if a < b {
            let (left, right) = self.bodies.split_at_mut(b);
            (&mut left[a], &mut right[0])
        } else {
            let (left, right) = self.bodies.split_at_mut(a);
            (&mut right[0], &mut left[b])
        }
    }

    /// Writes every moved body's pose and velocities back to the world.
    ///
    /// The solver moved the centre of mass; the entity's origin is put
    /// where that centre now says it is, so a body whose mass sits off its
    /// origin turns about the mass, not the origin.
    pub fn scatter(self, world: &mut World) {
        for body in self.bodies {
            if body.body_type == BodyType::Static || body.asleep {
                continue;
            }
            let rotation = (body.delta_rotation * body.rotation).normalize();
            let centre = body.centre + body.delta_position;
            if let Some(component) = world.get_mut::<RigidBody3D>(body.entity) {
                component.velocity = body.velocity;
                component.angular_velocity = body.angular_velocity;
            }
            if let Some(transform) = world.get_mut::<Transform3D>(body.entity) {
                transform.translation = centre - rotation * body.local_centre;
                transform.rotation = rotation;
            }
        }
    }
}
