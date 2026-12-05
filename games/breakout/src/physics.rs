//! Paddle steering and the ball's speed, angle and serve.

use fanalor_core::Tick;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{RigidBody2D, Transform2D};

use crate::{first, Paddle};

/// How far above the paddle's middle a waiting ball sits.
const REST: f32 = 0.55;

/// The least `|direction.y|` after aiming, so the ball comes back down.
const MIN_Y: f32 = 0.32;

/// The least `|direction.x|` after aiming, so it cannot loop straight up.
const MIN_X: f32 = 0.08;

/// The paddle follows the move actions, and cannot leave its reach even on
/// a long step: a kinematic body is stopped by nothing.
pub(super) fn steer_paddle(tick: &mut Tick<'_>) {
    let Some((entity, paddle)) = first::<Paddle>(tick.world) else {
        return;
    };
    let Some(x) = tick
        .world
        .get::<Transform2D>(entity)
        .map(|t| t.translation.x)
    else {
        return;
    };
    let x = x.clamp(-paddle.reach, paddle.reach);
    if let Some(transform) = tick.world.get_mut::<Transform2D>(entity) {
        transform.translation.x = x;
    }
    let mut velocity_x = tick.input.action_axis("move_left", "move_right") * paddle.speed;
    if tick.delta > 0.0 {
        let max_step = (paddle.reach - x) / tick.delta;
        let min_step = (-paddle.reach - x) / tick.delta;
        velocity_x = velocity_x.clamp(min_step, max_step);
    }
    if let Some(body) = tick.world.get_mut::<RigidBody2D>(entity) {
        body.velocity = Vec2::new(velocity_x, 0.0);
    }
}

/// How far from the paddle's middle the ball met its top this step, `-1` to
/// `1`. A hit on the underside is ignored, so it is not flung upward.
pub(super) fn paddle_tilt(tick: &Tick<'_>, ball: Entity) -> Option<f32> {
    use fanalor_core::Touch;

    let (paddle, _) = first::<Paddle>(tick.world)?;
    let met = tick
        .events
        .iter()
        .any(|event| event.touch == Touch::Began && event.other(ball) == Some(paddle));
    if !met {
        return None;
    }
    let at = |e| tick.world.get::<Transform2D>(e).map(|t| t.translation);
    let (ball_at, paddle_at) = (at(ball)?, at(paddle)?);
    if ball_at.y < paddle_at.y - 0.15 {
        return None;
    }
    let half = tick
        .world
        .get::<Transform2D>(paddle)
        .map_or(1.0, |t| t.scale.x * 0.5);
    Some(((ball_at.x - paddle_at.x) / half.max(0.1)).clamp(-1.0, 1.0))
}

/// The ball at `speed`, never flat enough or steep enough to loop, tilted
/// by the paddle when it just met the paddle's top.
pub(super) fn keep_moving(world: &mut World, ball: Entity, speed: f32, tilt: Option<f32>) {
    let Some(body) = world.get_mut::<RigidBody2D>(ball) else {
        return;
    };
    let mut velocity = body.velocity;
    if let Some(tilt) = tilt {
        velocity = Vec2::new(tilt * 1.1, 1.0);
    }
    body.velocity = aimed(velocity) * speed;
}

/// The ball centered on the paddle, not moving.
pub(super) fn park_on_paddle(world: &mut World, ball: Entity) {
    let at = first::<Paddle>(world)
        .and_then(|(paddle, _)| world.get::<Transform2D>(paddle).map(|t| t.translation))
        .map_or(Vec2::new(0.0, -3.65), |paddle| {
            Vec2::new(paddle.x, paddle.y + REST)
        });
    if let Some(transform) = world.get_mut::<Transform2D>(ball) {
        transform.translation = at;
    }
    if let Some(body) = world.get_mut::<RigidBody2D>(ball) {
        body.velocity = Vec2::ZERO;
    }
}

/// Sends the parked ball up at `speed`, a little to the side `lean`
/// points (the move axis): left below zero, right otherwise.
pub(super) fn launch(world: &mut World, ball: Entity, speed: f32, lean: f32) {
    if let Some(body) = world.get_mut::<RigidBody2D>(ball) {
        body.velocity = aimed(Vec2::new(0.35 * sign(lean), 1.0)) * speed;
    }
}

/// Stops the ball where it is: the match is over.
pub(super) fn freeze(world: &mut World, ball: Entity) {
    if let Some(body) = world.get_mut::<RigidBody2D>(ball) {
        body.velocity = Vec2::ZERO;
    }
}

/// Unit direction with [`MIN_X`] and [`MIN_Y`] kept. A floor that
/// normalisation would shave off is pinned, and the other axis takes the
/// rest of the length — `MIN_X² + MIN_Y² < 1`, so both can hold at once.
fn aimed(velocity: Vec2) -> Vec2 {
    let mut direction = if velocity.length_squared() < 1e-6 {
        Vec2::new(0.35, 1.0)
    } else {
        velocity
    };
    direction = direction.normalize();
    if direction.x.abs() < MIN_X {
        direction.x = MIN_X.copysign(sign(direction.x));
    }
    if direction.y.abs() < MIN_Y {
        direction.y = MIN_Y.copysign(sign(direction.y));
    }
    direction = direction.normalize();
    if direction.y.abs() < MIN_Y {
        let y = MIN_Y.copysign(sign(direction.y));
        let x = (1.0 - MIN_Y * MIN_Y).sqrt();
        return Vec2::new(x.copysign(sign(direction.x)), y);
    }
    if direction.x.abs() < MIN_X {
        let x = MIN_X.copysign(sign(direction.x));
        let y = (1.0 - MIN_X * MIN_X).sqrt();
        return Vec2::new(x, y.copysign(sign(direction.y)));
    }
    direction
}

/// `1` for zero and for positive, `-1` for negative.
fn sign(value: f32) -> f32 {
    if value < 0.0 {
        -1.0
    } else {
        1.0
    }
}
