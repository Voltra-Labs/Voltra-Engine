//! The spray when a rock catches the player.

use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::{ParticleEmitter, Transform2D};

/// A short red burst at `at`. The loop despawns it once the sparks fade.
pub(super) fn hit_burst(world: &mut World, at: Vec2) {
    let sparks = world.spawn();
    world.insert(sparks, Transform2D::from_translation(at));
    let mut emitter = ParticleEmitter {
        emitting: false,
        one_shot: true,
        lifetime: (0.2, 0.45),
        speed: (1.5, 3.5),
        spread: std::f32::consts::TAU,
        size: (0.16, 0.0),
        color_start: [1.0, 0.4, 0.15, 1.0],
        color_end: [0.7, 0.12, 0.05, 0.0],
        sort_order: 6,
        ..ParticleEmitter::default()
    };
    emitter.burst(12);
    world.insert(sparks, emitter);
}
