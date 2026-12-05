//! The level played headless from the game's own code: the ball waits on
//! the paddle, breaks bricks once launched, and a spent match starts again.

use breakout::{Ball, Breakout, Brick, Score, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{RigidBody2D, Text, Transform2D};

const FRAME: f32 = 1.0 / 60.0;

fn session() -> Headless {
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(App::default().with_game(Breakout::default()), &scene).expect("the level loads")
}

fn bricks(session: &Headless) -> usize {
    session.world().query::<Brick>().count()
}

fn score(session: &Headless) -> Score {
    *session.world().query::<Score>().next().expect("a score").1
}

fn ball(session: &Headless) -> Entity {
    session
        .world()
        .query::<Ball>()
        .next()
        .map(|(entity, _)| entity)
        .expect("a ball")
}

fn speed(session: &Headless) -> f32 {
    session
        .world()
        .get::<RigidBody2D>(ball(session))
        .expect("a body")
        .velocity
        .length()
}

fn hud(session: &Headless) -> String {
    session
        .world()
        .query::<Text>()
        .map(|(_, text)| text.content.clone())
        .find(|text| {
            text.contains("Score")
                || text.contains("over")
                || text.contains("Cleared")
                || text.contains("launch")
        })
        .expect("the HUD")
}

/// Presses jump for one frame, which is what sends a waiting ball.
fn launch(session: &mut Headless) {
    assert!(session.press("jump"), "jump is bound");
    session.step(1, FRAME);
    session.release("jump");
}

#[test]
fn the_ball_waits_on_the_paddle_until_it_is_launched() {
    let mut session = session();
    session.step(120, FRAME);
    assert_eq!(score(&session).balls, 3, "a waiting ball is not lost");
    assert!(speed(&session) < 0.05, "held still: {}", speed(&session));
    let y = session
        .world()
        .get::<Transform2D>(ball(&session))
        .expect("placed")
        .translation
        .y;
    assert!(y > -5.0, "above the floor, on the paddle: {y}");
    assert!(
        hud(&session).contains("launch"),
        "the HUD says how to start: {}",
        hud(&session)
    );

    launch(&mut session);
    session.step(5, FRAME);
    assert!(
        speed(&session) > 1.0,
        "it left the paddle: {}",
        speed(&session)
    );
}

#[test]
fn the_ball_breaks_bricks_and_the_score_counts_them() {
    let mut session = session();
    let at_start = bricks(&session);
    assert_eq!(at_start, 45);
    launch(&mut session);
    session.step(60 * 6, FRAME);
    let left = bricks(&session);
    assert!(
        left < at_start,
        "some bricks broke: {left} of {at_start} left"
    );
    let points = score(&session).points;
    assert!(points >= 10 * (at_start - left) as u32, "{points} points");
    let shown = hud(&session);
    assert!(shown.contains(&points.to_string()), "{shown}");
}

#[test]
fn the_ball_keeps_its_speed() {
    let mut session = session();
    launch(&mut session);
    // Still on the way up: a loss would park it and the speed would be zero.
    session.step(45, FRAME);
    let (entity, settings) = session
        .world()
        .query::<Ball>()
        .next()
        .map(|(entity, ball)| (entity, *ball))
        .expect("a ball");
    let speed = session
        .world()
        .get::<RigidBody2D>(entity)
        .expect("a body")
        .velocity
        .length();
    assert!((speed - settings.speed).abs() < 0.5, "{speed}");
}

#[test]
fn a_lost_ball_is_served_again_and_costs_one() {
    let mut session = session();
    launch(&mut session);
    session.step(3, FRAME);
    let entity = ball(&session);
    session
        .world_mut()
        .get_mut::<Transform2D>(entity)
        .expect("placed")
        .translation
        .y = -10.0;
    session.step(2, FRAME);
    assert_eq!(score(&session).balls, 2);
    let at = session
        .world()
        .get::<Transform2D>(entity)
        .expect("placed")
        .translation;
    assert!(at.y > -4.0, "held above the paddle: {at}");
    assert!(
        session
            .world()
            .get::<RigidBody2D>(entity)
            .expect("a body")
            .velocity
            .length()
            < 0.05,
        "waiting to be launched again"
    );
}

#[test]
fn game_over_stops_the_ball_and_jump_starts_again() {
    let mut session = session();
    for life in 0..3 {
        launch(&mut session);
        session.step(3, FRAME);
        let entity = ball(&session);
        session
            .world_mut()
            .get_mut::<Transform2D>(entity)
            .expect("placed")
            .translation = Vec2::new(0.0, -10.0);
        session.step(2, FRAME);
        assert_eq!(score(&session).balls, 2u32 - (life as u32));
    }
    assert!(speed(&session) < 0.05, "the last ball is stopped");
    assert!(hud(&session).contains("Game over"), "{}", hud(&session));

    launch(&mut session);
    session.step(2, FRAME);
    assert_eq!(bricks(&session), 45, "the wall is back");
    assert_eq!(score(&session).balls, 3, "three balls again");
    assert!(
        speed(&session) < 0.05,
        "the new ball waits: {}",
        speed(&session)
    );
}

#[test]
fn the_ball_leaves_the_way_the_paddle_is_steered() {
    for (key, left) in [("move_left", true), ("move_right", false)] {
        let mut session = session();
        session.step(2, FRAME);
        assert!(session.press(key));
        launch(&mut session);
        session.step(2, FRAME);
        let velocity = session
            .world()
            .get::<RigidBody2D>(ball(&session))
            .expect("a body")
            .velocity;
        assert_eq!(velocity.x < 0.0, left, "{key}: {velocity}");
        assert!(velocity.y > 0.0, "up: {velocity}");
    }
}

#[test]
fn the_ball_quickens_as_the_wall_comes_down() {
    let mut session = session();
    session.step(2, FRAME);
    let settings = *session.world().query::<Ball>().next().expect("a ball").1;
    let doomed: Vec<Entity> = session
        .world()
        .query::<Brick>()
        .map(|(entity, _)| entity)
        .skip(1)
        .collect();
    for brick in doomed {
        session.world_mut().despawn(brick);
    }
    launch(&mut session);
    session.step(10, FRAME);
    let expected = settings.speed_with(1, 45);
    assert!(expected > settings.speed + 2.5, "{expected}");
    assert!(
        (speed(&session) - expected).abs() < 0.3,
        "{} against {expected}",
        speed(&session)
    );
}
