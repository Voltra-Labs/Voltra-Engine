//! The burst a brick leaves behind when the ball breaks it.

use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::{ParticleEmitter, Transform2D};

/// A short spray in `color` at `at`. The loop despawns the emitter once the
/// last spark has faded (`one_shot`).
pub(super) fn brick_burst(world: &mut World, at: Vec2, color: [f32; 4]) {
    let sparks = world.spawn();
    world.insert(sparks, Transform2D::from_translation(at));
    let mut emitter = ParticleEmitter {
        emitting: false,
        one_shot: true,
        lifetime: (0.2, 0.45),
        speed: (1.5, 3.5),
        spread: std::f32::consts::TAU,
        size: (0.14, 0.0),
        color_start: color,
        color_end: [color[0], color[1], color[2], 0.0],
        sort_order: 4,
        ..ParticleEmitter::default()
    };
    emitter.burst(10);
    world.insert(sparks, emitter);
}
