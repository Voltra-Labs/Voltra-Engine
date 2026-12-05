//! Waking: a sleeper disturbed from outside, and an island something awake
//! touches.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{RigidBody3D, Transform3D};

use super::poses::{compounds, holds, same_compound};
use super::{is_dynamic, is_moving_kinematic, Sleep};
use crate::colliders::Placed;
use crate::narrow::Contact3D;

impl Sleep {
    /// Wakes every sleeping body whose own state says it was disturbed —
    /// moved, given a velocity, its body set differently (retyped, opted
    /// out, its mass, damping, gravity scale or locks changed), a part of
    /// its compound changed, or a collider it rested on moved, gone, made a
    /// sensor or given layers. Run after the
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
            // Its type, `can_sleep`, mass, damping, gravity scale and locks
            // as they were: what it was put to sleep as.
            let resettled = RigidBody3D {
                velocity: Vec3::ZERO,
                angular_velocity: Vec3::ZERO,
                ..*body
            } != rest.body;
            if resettled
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

    /// Wakes every sleeping body in a solid contact with a collider it was
    /// not touching when it fell asleep: a wall or a kinematic body moved
    /// into it from outside the step, which no velocity announces. Run
    /// after the collide, before [`Sleep::wake_islands`], so the woken
    /// body's island follows it.
    pub fn wake_on_new_contacts(&mut self, contacts: &[Contact3D]) {
        let mut woken = Vec::new();
        for contact in contacts {
            for (body, other) in [(contact.body_a, contact.b), (contact.body_b, contact.a)] {
                let new = self
                    .bodies
                    .get(&body)
                    .and_then(|sleep| sleep.asleep.as_ref())
                    .is_some_and(|rest| !holds(&rest.partners, other));
                if new {
                    woken.push(body);
                }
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
}
