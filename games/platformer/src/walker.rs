//! The walker: found by its [`Walker`] mark, walked by the actions and
//! moved by `move_and_slide` — a `CharacterBody2D`, which stands on slopes,
//! climbs the hill at the speed it walks on the flat and pushes the crates.

use fanalor_core::{move_and_slide, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{CharacterBody2D, CharacterContact, Transform};

use crate::components::{Walker, WalkerMotion};
use crate::ladder::Climbing;

/// World units per second the walker travels at full tilt.
const WALK_SPEED: f32 = 4.0;
/// Upward speed a jump starts with, in world units per second.
const JUMP_SPEED: f32 = 7.0;

/// The entity the keys move: the first carrying [`Walker`].
pub fn find(world: &World) -> Option<Entity> {
    world.query::<Walker>().map(|(entity, _)| entity).next()
}

/// The walker's velocity, standing still if it has none yet.
pub fn velocity(world: &World, walker: Entity) -> Vec2 {
    world
        .get::<WalkerMotion>(walker)
        .map_or(Vec2::ZERO, |motion| motion.velocity)
}

fn set_velocity(world: &mut World, walker: Entity, velocity: Vec2) {
    world.insert(walker, WalkerMotion { velocity });
}

/// The walker stood on something at the end of its last step.
pub fn grounded(world: &World, walker: Entity) -> bool {
    world
        .get::<CharacterBody2D>(walker)
        .is_some_and(CharacterBody2D::is_on_floor)
}

/// Sets the walker's velocity from the move actions, and jumps it when
/// `jump` — the caller decides whether one is allowed
/// ([`JumpTiming`](crate::jump::JumpTiming)). `rise` then shapes the
/// upward speed, which is how a short press makes a short hop. [`step`]
/// moves it.
///
/// Horizontal velocity is set rather than accelerated: a walker that
/// slides to a halt is a crate pretending to be a character.
pub fn steer(tick: &mut Tick<'_>, walker: Entity, jump: bool, rise: impl FnOnce(f32) -> f32) {
    // Actions, from `assets/default.input.ron` and the player's own
    // controls laid over it: rebinding the keys for everyone is an
    // edit to that file, picked up while the game runs.
    let direction = tick.input.action_axis("move_left", "move_right");
    let mut velocity = velocity(tick.world, walker);
    velocity.x = direction.clamp(-1.0, 1.0) * WALK_SPEED;
    if jump {
        velocity.y = JUMP_SPEED;
    }
    velocity.y = rise(velocity.y);
    set_velocity(tick.world, walker, velocity);
}

/// Moves the walker by its velocity for one step: falling by the world's
/// gravity unless it is on a ladder, stopped and slid by what it meets, and
/// shoving the crates it walks into (the level's `CharacterBody2D` sets how
/// hard). `false`, moving nothing, when the walker is no character — the
/// game says so once.
pub fn step(tick: &mut Tick<'_>, walker: Entity) -> bool {
    let mut velocity = velocity(tick.world, walker);
    if tick.world.get::<Climbing>(walker).is_none() {
        velocity += tick.gravity * tick.delta;
    }
    match move_and_slide(tick.world, walker, velocity, tick.delta) {
        Some(slide) => {
            set_velocity(tick.world, walker, slide.velocity);
            true
        }
        None => false,
    }
}

/// Stops the walker walking: under a menu. It still falls, as a paused
/// game's character lands rather than hangs in the air. [`step`]'s answer.
pub fn halt(tick: &mut Tick<'_>, walker: Entity) -> bool {
    let mut velocity = velocity(tick.world, walker);
    velocity.x = 0.0;
    velocity.y = velocity.y.min(0.0);
    set_velocity(tick.world, walker, velocity);
    step(tick, walker)
}

/// Puts the walker at `at`, standing still: after a load or a level change.
/// What it last touched is forgotten too — the floor it stood on may be
/// gone, and a floor that is not would carry it back.
pub fn place(world: &mut World, walker: Entity, at: Vec2) {
    if let Some(transform) = world.get_mut::<Transform>(walker) {
        transform.translation = at;
    }
    if let Some(body) = world.get_mut::<CharacterBody2D>(walker) {
        body.contact = CharacterContact::default();
    }
    set_velocity(world, walker, Vec2::ZERO);
}
