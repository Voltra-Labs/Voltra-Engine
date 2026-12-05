//! Settling: rest accumulated, and the islands that rested long enough put
//! to sleep.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, RigidBody3D, Transform3D};

use super::islands::Islands;
use super::poses::{compounds, own, partners_of, rested_on};
use super::{Rest, Sleep, SleepParams};
use crate::colliders::Placed;

impl Sleep {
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
            let Some(body) = world.get_mut::<RigidBody3D>(entity) else {
                continue;
            };
            body.velocity = Vec3::ZERO;
            body.angular_velocity = Vec3::ZERO;
            let body = *body;
            let supports: Vec<&Placed> = partners
                .get(&entity)
                .into_iter()
                .flatten()
                .flat_map(|owner| compounds.get(owner).into_iter().flatten().copied())
                .collect();
            let rest = Rest {
                at,
                body,
                own: own(compounds.get(&entity).map_or(&[][..], Vec::as_slice)),
                partners: rested_on(world, &supports),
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
