//! Bodies at rest stop being simulated until something disturbs them.
//!
//! 2D's rule (`fanalor-physics2d`'s `sleep.rs`, Box2D's): a dynamic body
//! slower than a tolerance accumulates rest time; an *island* — dynamic
//! bodies joined by solid contacts ([`islands`]) — goes to sleep together
//! once every member has rested long enough, because one body asleep under
//! an awake one would be a support that no longer pushes back. A sleeping
//! body is not integrated and its contacts are not solved; the narrow
//! phase keeps their last answer, since nothing in them moved.
//!
//! It wakes, with its whole island, when anything says it is no longer at
//! rest: a velocity written by the game, a transform moved from outside the
//! step, a collider of its compound moved, added or removed, contact with
//! an awake body or a moving kinematic one, a solid contact with a collider
//! it was not touching (a wall or a kinematic body moved into it), a
//! collider it was resting on moved, gone, made a sensor or given layers,
//! or its body set differently — retyped, opted out (`can_sleep`), its
//! mass, damping, gravity scale or locks changed.
//!
//! Sleep is simulation state, kept here, not on the component: a scene file
//! does not say a crate is asleep, and a reload starts everything awake.

mod islands;
mod poses;
mod settle;
mod wake;

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, RigidBody3D, Transform3D};

pub use crate::params::SleepParams;
use poses::Parts;
pub use settle::Settle;

/// How a sleeping body was left, to tell whether it has been disturbed.
#[derive(Debug, Clone, PartialEq)]
struct Rest {
    at: Transform3D,
    /// Its body as it was, velocities zero: a change to its mass, damping,
    /// gravity scale, locks or type is a body to simulate again.
    body: RigidBody3D,
    /// Its own colliders, each where it sat in the body's frame: a part of
    /// the compound moved, resized, added or taken away wakes it.
    own: Parts,
    /// Every collider it was in solid contact with, and where it was in
    /// the world: a support that moves or goes wakes it rather than
    /// leaving it hanging. Compared by the partner's own pose, never by
    /// whether the contact is still reported. A solid contact with a
    /// collider not among them — a wall moved into it — wakes it too.
    partners: Parts,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct BodySleep {
    /// Seconds below the tolerances, while awake.
    rested: f32,
    asleep: Option<Rest>,
}

/// Every dynamic body's rest time and, for the sleeping ones, how they were
/// left.
#[derive(Debug, Clone, Default)]
pub struct Sleep {
    bodies: FastMap<Entity, BodySleep>,
}

impl Sleep {
    /// Whether `entity` is asleep.
    pub fn is_asleep(&self, entity: Entity) -> bool {
        self.bodies
            .get(&entity)
            .is_some_and(|body| body.asleep.is_some())
    }

    /// Whether any body is asleep.
    pub fn any_asleep(&self) -> bool {
        self.bodies.values().any(|body| body.asleep.is_some())
    }

    /// How many bodies are asleep.
    pub fn asleep_count(&self) -> usize {
        self.bodies.values().filter(|b| b.asleep.is_some()).count()
    }

    /// Wakes `entity` now. Its island follows on the next step, through the
    /// contacts it shares with it.
    pub fn wake(&mut self, entity: Entity) {
        if let Some(body) = self.bodies.get_mut(&entity) {
            *body = BodySleep::default();
        }
    }

    /// Forgets every body: everything starts awake.
    pub fn clear(&mut self) {
        self.bodies.clear();
    }

    /// Whether `entity` is a dynamic body that is not asleep — the only kind
    /// a solved contact needs on at least one side.
    pub fn is_awake_dynamic(&self, world: &World, entity: Entity) -> bool {
        !self.is_asleep(entity) && is_dynamic(world, entity)
    }
}

fn is_dynamic(world: &World, entity: Entity) -> bool {
    world
        .get::<RigidBody3D>(entity)
        .is_some_and(|b| b.body_type == BodyType::Dynamic)
}

fn is_moving_kinematic(world: &World, entity: Entity) -> bool {
    world.get::<RigidBody3D>(entity).is_some_and(|b| {
        b.body_type == BodyType::Kinematic
            && (b.velocity != Vec3::ZERO || b.angular_velocity != Vec3::ZERO)
    })
}
