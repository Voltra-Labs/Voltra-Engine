use super::*;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, RigidBody2D, Transform2D};

const G: Vec2 = Vec2::new(0.0, -10.0);
const FRAME: f32 = 1.0 / 60.0;

/// An app holding one dynamic body over a static floor, with no window.
///
/// `App::default` never touches the event loop, so everything the switch
/// decides is reachable without a device or a surface.
fn app_with_a_ball() -> (App, Entity) {
    let mut app = App {
        gravity: G,
        ..Default::default()
    };

    let floor = app.world.spawn();
    app.world
        .insert(floor, Transform2D::from_translation(Vec2::new(0.0, -2.0)));
    app.world.insert(
        floor,
        Collider2D::Box {
            half_extents: Vec2::new(10.0, 0.5),
        },
    );
    app.world.insert(floor, RigidBody2D::new_static());

    let ball = app.world.spawn();
    app.world.insert(ball, Transform2D::default());
    app.world.insert(ball, Collider2D::Circle { radius: 0.5 });
    app.world.insert(ball, RigidBody2D::new_dynamic(1.0));

    (app, ball)
}

fn height(app: &App, entity: Entity) -> f32 {
    app.world
        .get::<Transform2D>(entity)
        .expect("the transform is there")
        .translation
        .y
}

#[test]
fn a_frame_does_not_step_while_simulation_is_off() {
    // The whole point of the switch: an editor in `Editing` must be able to
    // place a body without it falling out from under the cursor.
    let (mut app, ball) = app_with_a_ball();

    app.step_physics(FRAME);

    assert_eq!(height(&app, ball), 0.0);
}

#[test]
fn a_requested_step_runs_while_simulation_is_off() {
    let (mut app, ball) = app_with_a_ball();

    app.request_steps(1);
    app.step_physics(0.0);

    assert!(height(&app, ball) < 0.0, "the Step button must advance it");
}

#[test]
fn two_requested_steps_run_two_steps() {
    // Additive, so two presses in one frame are two steps rather than one.
    let (mut app_one, ball_one) = app_with_a_ball();
    app_one.request_steps(1);
    app_one.step_physics(0.0);

    let (mut app_two, ball_two) = app_with_a_ball();
    app_two.request_steps(1);
    app_two.request_steps(1);
    app_two.step_physics(0.0);

    assert!(
        height(&app_two, ball_two) < height(&app_one, ball_one),
        "two steps must fall further than one"
    );
}

#[test]
fn requested_steps_are_consumed_once() {
    let (mut app, ball) = app_with_a_ball();
    app.request_steps(1);
    app.step_physics(0.0);
    let after_one = height(&app, ball);

    app.step_physics(0.0);

    assert_eq!(
        height(&app, ball),
        after_one,
        "a request must not run again on the next frame"
    );
}

#[test]
fn a_requested_reset_forgets_the_contact_impulses() {
    // What Stop needs: the restored scene must not be warm-started with the
    // played scene's forces.
    let (mut app, _) = app_with_a_ball();
    app.set_simulating(true);
    for _ in 0..300 {
        app.step_physics(FRAME);
    }
    assert!(app.physics_mut().cached_pairs() > 0, "it should be resting");

    app.set_simulating(false);
    app.simulation.request_reset();
    app.step_physics(FRAME);

    assert_eq!(app.physics_mut().cached_pairs(), 0);
}

#[test]
fn with_simulation_starts_the_switch_on() {
    // It keeps its name and becomes the *initial* value: a game says it
    // once, the editor says nothing and starts in `Editing`.
    assert!(!App::default().is_simulating());
    assert!(App::default().with_simulation().is_simulating());
}

#[test]
fn a_ball_lands_on_a_solid_tile_layer() {
    // End to end: the layer has no collider of its own, so the ball only
    // stops if the app generated the boxes before stepping.
    use fanalor_render::glam::IVec2;
    use fanalor_scene::{Tile, Tilemap};

    let mut app = App {
        gravity: G,
        ..Default::default()
    }
    .with_simulation();
    let mut layer = Tilemap::new(Vec2::ONE);
    layer.collision = true;
    for x in -5..5 {
        layer.set(IVec2::new(x, 0), Some(Tile::new(0)));
    }
    let floor = app.world.spawn();
    app.world
        .insert(floor, Transform2D::from_translation(Vec2::new(0.0, -3.0)));
    app.world.insert(floor, layer);

    let ball = app.world.spawn();
    app.world.insert(ball, Transform2D::default());
    app.world.insert(ball, Collider2D::Circle { radius: 0.5 });
    app.world.insert(ball, RigidBody2D::new_dynamic(1.0));

    for _ in 0..180 {
        app.advance(FRAME);
    }

    // The layer's top edge is at y = -2; the ball rests half a unit above.
    assert!(
        (height(&app, ball) + 1.5).abs() < 0.05,
        "ball at {}",
        height(&app, ball)
    );
}
