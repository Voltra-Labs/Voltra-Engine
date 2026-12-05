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
//! an awake body or a moving kinematic one, a collider it was resting on
//! moved or gone, or its body changing type or opting out (`can_sleep`).
//!
//! Sleep is simulation state, kept here, not on the component: a scene file
//! does not say a crate is asleep, and a reload starts everything awake.

mod islands;
mod poses;

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, RigidBody3D, Transform3D};

use crate::colliders::Placed;
pub use crate::params::SleepParams;
use islands::Islands;
use poses::{compounds, own, partners_of, rested_on, same_compound, Parts};

/// How a sleeping body was left, to tell whether it has been disturbed.
#[derive(Debug, Clone, PartialEq)]
struct Rest {
    at: Transform3D,
    /// Its own colliders, each where it sat in the body's frame: a part of
    /// the compound moved, resized, added or taken away wakes it.
    own: Parts,
    /// Every collider it was in solid contact with, and where it was in
    /// the world: a support that moves or goes wakes it rather than
    /// leaving it hanging. Compared by the partner's own pose, never by
    /// whether the contact is still reported.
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

    /// Wakes every sleeping body whose own state says it was disturbed —
    /// moved, given a velocity, retyped, opted out, a part of its compound
    /// changed, or a collider it rested on moved or gone. Run after the
    /// colliders are placed and before the collide, against `placed`.
    pub fn wake_disturbed(&mut self, world: &World, placed: &[Placed]) {
        self.bodies
            .retain(|entity, _| world.get::<RigidBody3D>(*entity).is_some());
        if !self.bodies.values().any(|body| body.asleep.is_some()) {
            return;
        }
        let by_entity: FastMap<Entity, &Placed> = placed
            .iter()
            .map(|placed| (placed.entity, placed))
            .collect();
        let compounds = compounds(placed);
        let mut woken = Vec::new();
        for (&entity, sleep) in &self.bodies {
            let Some(rest) = &sleep.asleep else {
                continue;
            };
            let Some(body) = world.get::<RigidBody3D>(entity) else {
                continue;
            };
            let moved = world.get::<Transform3D>(entity) != Some(&rest.at);
            let reshaped = !same_compound(
                &rest.own,
                compounds.get(&entity).map_or(&[][..], Vec::as_slice),
            );
            let lost_support = rest.partners.iter().any(|part| {
                by_entity
                    .get(&part.collider)
                    .is_none_or(|placed| !part.still(placed, &placed.pose))
            });
            if body.body_type != BodyType::Dynamic
                || !body.can_sleep
                || body.velocity != Vec3::ZERO
                || body.angular_velocity != Vec3::ZERO
                || moved
                || reshaped
                || lost_support
            {
                woken.push(entity);
            }
        }
        for entity in woken {
            self.wake(entity);
        }
    }

    /// Wakes every sleeping body in an island with something awake in it.
    /// Run after the collide, against all of this step's solid contacts,
    /// each a pair of bodies (`body_a`, `body_b`).
    pub fn wake_islands(&mut self, world: &World, links: &[(Entity, Entity)]) {
        // Seeds: sleeping bodies touching an awake dynamic body or a moving
        // kinematic one. With none — the usual step of a settled scene —
        // nothing is woken and no island needs building.
        let mut seeds: Vec<Entity> = Vec::new();
        for &(a, b) in links {
            let (a_asleep, b_asleep) = (self.is_asleep(a), self.is_asleep(b));
            if a_asleep == b_asleep {
                continue;
            }
            let (sleeper, other) = if a_asleep { (a, b) } else { (b, a) };
            if is_dynamic(world, other) || is_moving_kinematic(world, other) {
                seeds.push(sleeper);
            }
        }
        if seeds.is_empty() {
            return;
        }
        // Then everything asleep joined to a seed by contacts between
        // sleeping bodies: the rest of its island.
        let mut joined: FastMap<Entity, Vec<Entity>> = FastMap::default();
        for &(a, b) in links {
            if self.is_asleep(a) && self.is_asleep(b) {
                joined.entry(a).or_default().push(b);
                joined.entry(b).or_default().push(a);
            }
        }
        while let Some(entity) = seeds.pop() {
            if !self.is_asleep(entity) {
                continue;
            }
            self.wake(entity);
            if let Some(next) = joined.get(&entity) {
                seeds.extend(next.iter().copied());
            }
        }
    }

    /// Accumulates rest for every awake dynamic body of `stepped` (the
    /// bodies the step simulated) and puts to sleep each island that has
    /// rested long enough. Run after the bodies are written back, against
    /// the solved contacts' bodies (`links`) and the step's colliders.
    pub fn settle(&mut self, world: &mut World, step: Settle<'_>, params: &SleepParams) {
        if !params.enabled {
            self.clear();
            return;
        }
        let linear = params.linear_tolerance * params.linear_tolerance;
        let angular = params.angular_tolerance * params.angular_tolerance;
        for &entity in step.stepped {
            let Some(body) = world.get::<RigidBody3D>(entity) else {
                continue;
            };
            if body.body_type != BodyType::Dynamic {
                self.bodies.remove(&entity);
                continue;
            }
            let sleep = self.bodies.entry(entity).or_default();
            if sleep.asleep.is_some() {
                continue;
            }
            let at_rest = body.can_sleep
                && body.velocity.length_squared() <= linear
                && body.angular_velocity.length_squared() <= angular;
            sleep.rested = if at_rest { sleep.rested + step.dt } else { 0.0 };
        }

        // The least-rested member decides for its island; a driven island
        // never sleeps.
        let islands = Islands::from_links(world, step.links);
        let mut least: FastMap<Entity, f32> = FastMap::default();
        for (&entity, sleep) in &self.bodies {
            if sleep.asleep.is_some() {
                continue;
            }
            let rested = if islands.is_driven(entity) {
                0.0
            } else {
                sleep.rested
            };
            let slot = least.entry(islands.root(entity)).or_insert(f32::INFINITY);
            *slot = slot.min(rested);
        }
        let mut falling: Vec<Entity> = self
            .bodies
            .iter()
            .filter(|(entity, sleep)| {
                sleep.asleep.is_none()
                    && least
                        .get(&islands.root(**entity))
                        .is_some_and(|&rested| rested >= params.time_to_sleep)
            })
            .map(|(entity, _)| *entity)
            .collect();
        if falling.is_empty() {
            return;
        }
        falling.sort_unstable_by_key(|entity| entity.index());
        let compounds = compounds(step.placed);
        let partners = partners_of(step.links);
        for entity in falling {
            let Some(at) = world.get::<Transform3D>(entity).copied() else {
                continue;
            };
            if let Some(body) = world.get_mut::<RigidBody3D>(entity) {
                body.velocity = Vec3::ZERO;
                body.angular_velocity = Vec3::ZERO;
            }
            let supports: Vec<&Placed> = partners
                .get(&entity)
                .into_iter()
                .flatten()
                .flat_map(|owner| compounds.get(owner).into_iter().flatten().copied())
                .collect();
            let rest = Rest {
                at,
                own: own(compounds.get(&entity).map_or(&[][..], Vec::as_slice)),
                partners: rested_on(&supports),
            };
            if let Some(sleep) = self.bodies.get_mut(&entity) {
                sleep.asleep = Some(rest);
            }
        }
    }
}

/// What one step hands [`Sleep::settle`].
#[derive(Clone, Copy)]
pub struct Settle<'a> {
    /// Every body the step simulated.
    pub stepped: &'a [Entity],
    /// The bodies of every solved contact, a pair each.
    pub links: &'a [(Entity, Entity)],
    /// Every collider the step placed.
    pub placed: &'a [Placed],
    /// The step's length, in seconds.
    pub dt: f32,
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
