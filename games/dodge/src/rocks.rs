//! Falling rocks: where they start, and when one that has left the arena goes.

use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, RigidBody2D, Sensor, Sprite2D, Transform2D};

use crate::{Rock, Rockfall};

/// The next number of the walk, `0` to `1`, and the seed it leaves behind.
pub(super) fn random(seed: &mut u32) -> f32 {
    // xorshift32, seeded on first use.
    let mut x = if *seed == 0 { 0x9E37_79B9 } else { *seed };
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// `seed` mixed with `frames`, a count only a person's timing decides.
pub(super) fn stir(seed: u32, frames: u32) -> u32 {
    seed ^ frames.wrapping_add(1).wrapping_mul(0x85EB_CA6B)
}

/// One rock, somewhere along the top, a little quicker than the last.
pub(super) fn drop(world: &mut World, fall: Rockfall, seed: &mut u32, dropped: &mut u32) {
    let x = (random(seed) * 2.0 - 1.0) * fall.width;
    let speed = fall.speeds.x + random(seed) * (fall.speeds.y - fall.speeds.x);
    let size = 0.5 + random(seed) * 0.5;
    let rock = world.spawn();
    world.insert(rock, Rock);
    world.insert(
        rock,
        Transform2D::from_translation(Vec2::new(x, fall.top)).with_scale(Vec2::splat(size)),
    );
    world.insert(
        rock,
        Sprite2D::new([0.6, 0.5, 0.45, 1.0]).with_sort_order(1),
    );
    world.insert(rock, Collider2D::Circle { radius: 0.5 });
    world.insert(rock, Sensor);
    world.insert(
        rock,
        RigidBody2D {
            body_type: fanalor_scene::body::BodyType::Kinematic,
            velocity: Vec2::new(0.0, -speed),
            ..RigidBody2D::default()
        },
    );
    *dropped += 1;
}

/// Rocks fallen out of sight go.
pub(super) fn clear_fallen(world: &mut World, fall: Rockfall) {
    let gone: Vec<_> = world
        .query::<Rock>()
        .filter(|(entity, _)| {
            world
                .get::<Transform2D>(*entity)
                .is_some_and(|t| t.translation.y < -fall.top)
        })
        .map(|(entity, _)| entity)
        .collect();
    for rock in gone {
        world.despawn(rock);
    }
}
