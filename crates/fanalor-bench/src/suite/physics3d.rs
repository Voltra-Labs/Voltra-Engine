//! 3D physics steps: stage 148's gate — a ten-box stack standing, and a
//! thousand bodies piled up.
//!
//! The gate's other half, the stack's drift, is a number and not a time:
//! `fanalor-physics3d/tests/gate.rs` asserts it, and the stack here is what
//! it costs to keep standing.

use fanalor_assets::Meshes;
use fanalor_ecs::World;
use fanalor_physics3d::PhysicsWorld3D;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, RigidBody3D, Transform3D};

use super::Bench;
use crate::harness::{iter, iter_batched, measure};

const STEP: f32 = 1.0 / 60.0;
const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

/// Steps timed per iteration of the stack, reported per step.
const STACK_STEPS: u32 = 60;

/// Steps the pile is run before anything is timed: four simulated
/// seconds from the drop, its free fall and impacts over and the pile at
/// rest — what the gate's 4 ms is about. The world's worker threads start
/// in these steps too, so their spawn is not timed either.
const SETTLE_STEPS: u32 = 240;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("physics3d/stack/10", 15.0, |config| {
            let meshes = Meshes::new();
            measure(
                config,
                STACK_STEPS,
                iter_batched(stack, |(mut world, mut physics)| {
                    for _ in 0..STACK_STEPS {
                        physics.step_once(&mut world, &meshes, GRAVITY, STEP);
                    }
                    (world, physics)
                }),
            )
            .into()
        }),
        Bench::new("physics3d/pile/1k-bodies", 15.0, |config| {
            let meshes = Meshes::new();
            let (mut world, mut physics) = pile();
            for _ in 0..SETTLE_STEPS {
                physics.step_once(&mut world, &meshes, GRAVITY, STEP);
            }
            // The settled pile, stepped on: one step per iteration, the
            // same pile throughout — it stays at rest, all awake.
            measure(
                config,
                1,
                iter(|| {
                    physics.step_once(&mut world, &meshes, GRAVITY, STEP);
                    physics.steps()
                }),
            )
            .into()
        }),
    ]
}

/// A static floor, its top at y = 0.
fn floor(world: &mut World, half: f32) {
    let entity = world.spawn();
    world.insert(
        entity,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    world.insert(entity, Collider3D::cuboid(Vec3::new(half, 0.5, half)));
}

/// A 1 kg body of `collider` at `at`.
fn body(world: &mut World, at: Vec3, collider: Collider3D) {
    let entity = world.spawn();
    world.insert(entity, Transform3D::from_translation(at));
    world.insert(entity, collider);
    world.insert(entity, RigidBody3D::new_dynamic(1.0));
}

/// A world that never puts a body to sleep: what is timed is the solver
/// over every body, as stage 148 timed it, not how little a settled pile
/// costs asleep.
fn sleepless() -> PhysicsWorld3D {
    let mut physics = PhysicsWorld3D::new();
    physics.params_mut().sleep.enabled = false;
    physics
}

/// Ten one-metre boxes, each resting on the one below: every contact a
/// face on a face from the first step.
fn stack() -> (World, PhysicsWorld3D) {
    let mut world = World::new();
    floor(&mut world, 10.0);
    for level in 0..10 {
        body(
            &mut world,
            Vec3::new(0.0, 0.5 + level as f32, 0.0),
            Collider3D::cuboid(Vec3::splat(0.5)),
        );
    }
    (world, sleepless())
}

/// A thousand bodies — boxes and balls, every fourth a ball — in a 10 × 10
/// × 10 lattice a little apart, dropped onto a floor: free fall, then
/// impacts, then a pile in contact, all awake (sleep off). Timed
/// only once it has settled.
fn pile() -> (World, PhysicsWorld3D) {
    let mut world = World::new();
    floor(&mut world, 30.0);
    let mut count = 0;
    for y in 0..10 {
        for x in 0..10 {
            for z in 0..10 {
                let at = Vec3::new(
                    (x as f32 - 4.5) * 1.1 + 0.05 * (y % 2) as f32,
                    0.6 + y as f32 * 1.1,
                    (z as f32 - 4.5) * 1.1,
                );
                let collider = if count % 4 == 3 {
                    Collider3D::sphere(0.5)
                } else {
                    Collider3D::cuboid(Vec3::splat(0.5))
                };
                body(&mut world, at, collider);
                count += 1;
            }
        }
    }
    (world, sleepless())
}
