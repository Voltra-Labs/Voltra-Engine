//! The 3D world's events reaching a game: gathered over every step of a
//! frame, and the last body's despawn still ending what it touched.

use super::*;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, RigidBody3D, Sensor, Touch, Transform3D};
use std::cell::RefCell;
use std::rc::Rc;

const FRAME: f32 = 1.0 / 60.0;

/// A static sensor box at the origin with a dynamic ball inside it, and no
/// gravity to move either.
fn app_with_a_trigger() -> (App, Entity, Entity) {
    let mut app = App {
        gravity_3d: Vec3::ZERO,
        ..Default::default()
    };
    let trigger = app.world.spawn();
    app.world.insert(trigger, Transform3D::default());
    app.world
        .insert(trigger, Collider3D::cuboid(Vec3::splat(1.0)));
    app.world.insert(trigger, Sensor);
    let ball = app.world.spawn();
    app.world.insert(ball, Transform3D::default());
    app.world.insert(ball, Collider3D::sphere(0.5));
    app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
    (app, trigger, ball)
}

/// What each per-frame turn was handed, in order.
type Log = Rc<RefCell<Vec<Vec<Touch>>>>;

fn recording(app: App) -> (App, Log) {
    let seen: Log = Rc::new(RefCell::new(Vec::new()));
    let record = seen.clone();
    let app = app.with_simulation().with_update(move |tick| {
        record
            .borrow_mut()
            .push(tick.events_3d.iter().map(|event| event.touch).collect());
    });
    (app, seen)
}

#[test]
fn the_per_frame_tick_sees_every_3d_step_of_the_frame_once() {
    // A frame owing two steps: the ball begins inside the trigger on the
    // first and has left it by the second, at 100 m/s.
    let (mut app, trigger, ball) = app_with_a_trigger();
    app.world
        .get_mut::<RigidBody3D>(ball)
        .expect("a body")
        .velocity = Vec3::new(0.0, -100.0, 0.0);
    let (mut app, seen) = recording(app);

    // The per-frame turn runs before the frame's steps, so a frame's
    // events reach it on the next frame's turn, as 2D's do.
    app.advance(FRAME * 2.0);
    app.advance(FRAME * 0.1);
    app.advance(FRAME * 0.1);

    assert_eq!(
        *seen.borrow(),
        vec![vec![], vec![Touch::Began, Touch::Ended], vec![]],
        "nothing stepped yet, then both edges of the two steps, then spent"
    );
    assert!(!app.physics_world_3d.touching().contains(trigger, ball));
}

#[test]
fn the_last_body_despawned_still_ends_what_it_touched() {
    let (app, trigger, ball) = app_with_a_trigger();
    let (mut app, seen) = recording(app);
    app.advance(FRAME);
    assert!(app.physics_world_3d.touching().contains(trigger, ball));

    // No RigidBody3D is left: the world steps once more, for the pair.
    app.world.despawn(ball);
    app.advance(FRAME);
    app.advance(FRAME);
    app.advance(FRAME);

    assert_eq!(
        *seen.borrow(),
        vec![vec![], vec![Touch::Began], vec![Touch::Ended], vec![]],
        "began, then ended by the despawn, then nothing"
    );
    assert!(!app.physics_world_3d.needs_step(&app.world));
}
