//! The arena played headless from the game's own code: rocks fall more and
//! more often, the clock runs while the player is untouched, and the first
//! rock to reach the player ends the run.

use dodge::{Dodge, Player, Rock, Run, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_scene::{Name, Text, Transform2D};

const FRAME: f32 = 1.0 / 60.0;

fn session() -> Headless {
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(App::default().with_game(Dodge::default()), &scene).expect("the arena loads")
}

fn run(session: &Headless) -> Run {
    *session.world().query::<Run>().next().expect("a run").1
}

/// One frame of jump, which is enough to let the rocks start.
fn begin(session: &mut Headless) {
    assert!(session.press("jump"), "jump is bound");
    session.step(1, FRAME);
    session.release("jump");
}

fn hud(session: &Headless) -> String {
    session
        .world()
        .query::<Text>()
        .next()
        .expect("the timer")
        .1
        .content
        .clone()
}

fn player(session: &Headless) -> fanalor_ecs::Entity {
    session
        .world()
        .query::<Name>()
        .find(|(_, n)| n.as_str() == "Player")
        .map(|(e, _)| e)
        .expect("a player")
}

#[test]
fn rocks_fall_and_the_clock_runs() {
    let mut session = session();
    begin(&mut session);
    // Outside the arena, and no longer a player, so steering cannot pull
    // them back under a rock. The clock and the rocks do not need the mark.
    let p = player(&session);
    session.world_mut().remove::<Player>(p);
    session
        .world_mut()
        .get_mut::<Transform2D>(p)
        .expect("placed")
        .translation = fanalor_render::glam::Vec2::new(-30.0, 30.0);
    session.step(60 * 2, FRAME);
    let rocks = session.world().query::<Rock>().count();
    assert!(rocks >= 2, "rocks are falling: {rocks}");
    let r = run(&session);
    assert!(!r.over && r.seconds > 1.9, "{r:?}");
}

#[test]
fn a_rock_on_the_player_ends_the_run_and_dims_it() {
    let mut session = session();
    begin(&mut session);
    session.step(1, FRAME);
    // A rock dropped right on the player.
    let p = player(&session);
    let at = session
        .world()
        .get::<Transform2D>(p)
        .expect("placed")
        .translation;
    let rock = session.world_mut().spawn();
    let world = session.world_mut();
    world.insert(rock, Rock);
    world.insert(
        rock,
        Transform2D::from_translation(at + fanalor_render::glam::Vec2::new(0.0, 0.6)),
    );
    world.insert(rock, fanalor_scene::Collider2D::Circle { radius: 0.5 });
    world.insert(rock, fanalor_scene::Sensor);
    world.insert(
        rock,
        fanalor_scene::RigidBody2D {
            body_type: fanalor_scene::body::BodyType::Kinematic,
            velocity: fanalor_render::glam::Vec2::new(0.0, -5.0),
            ..fanalor_scene::RigidBody2D::default()
        },
    );
    session.step(30, FRAME);
    let r = run(&session);
    assert!(r.over, "hit: {r:?}");
    let seconds = r.seconds;
    session.step(60, FRAME);
    assert_eq!(run(&session).seconds, seconds, "the clock stopped");
    let color = session
        .world()
        .get::<fanalor_scene::Sprite2D>(p)
        .expect("a sprite")
        .color;
    assert!(
        (color[3] - dodge::HIT_COLOR[3]).abs() < 0.05 && color[3] > 0.2,
        "dimmed, still seen where it was caught: {color:?}"
    );
}

/// Where the first rock of a run starts, after waiting `frames` first.
fn first_rock_after(frames: u32) -> f32 {
    let mut session = session();
    session.step(frames, FRAME);
    begin(&mut session);
    let world = session.world();
    let x = world
        .query::<Rock>()
        .next()
        .and_then(|(rock, _)| world.get::<Transform2D>(rock))
        .expect("the first rock falls at once")
        .translation
        .x;
    x
}

#[test]
fn how_long_the_player_waits_changes_where_rocks_fall() {
    assert_eq!(
        first_rock_after(10),
        first_rock_after(10),
        "the same wait, the same rocks"
    );
    let places: Vec<f32> = [10, 11, 37, 90].map(first_rock_after).to_vec();
    let apart = places
        .iter()
        .enumerate()
        .all(|(i, a)| places[i + 1..].iter().all(|b| (a - b).abs() > 0.01));
    assert!(apart, "every wait drops its own first rock: {places:?}");
}

#[test]
fn the_run_waits_to_start_and_a_hit_can_be_retried() {
    let mut session = session();
    session.step(60, FRAME);
    let waiting = run(&session);
    assert!(!waiting.over && waiting.seconds == 0.0, "{waiting:?}");
    assert_eq!(session.world().query::<Rock>().count(), 0);
    assert!(hud(&session).contains("to start"), "{}", hud(&session));

    begin(&mut session);
    let mut frames = 0;
    while !run(&session).over && frames < 90 {
        let p = player(&session);
        let at = session
            .world()
            .get::<Transform2D>(p)
            .expect("placed")
            .translation;
        if frames == 0 {
            let rock = session.world_mut().spawn();
            let world = session.world_mut();
            world.insert(rock, Rock);
            world.insert(
                rock,
                Transform2D::from_translation(at + fanalor_render::glam::Vec2::new(0.0, 0.6)),
            );
            world.insert(rock, fanalor_scene::Collider2D::Circle { radius: 0.5 });
            world.insert(rock, fanalor_scene::Sensor);
            world.insert(
                rock,
                fanalor_scene::RigidBody2D {
                    body_type: fanalor_scene::body::BodyType::Kinematic,
                    velocity: fanalor_render::glam::Vec2::new(0.0, -5.0),
                    ..fanalor_scene::RigidBody2D::default()
                },
            );
        }
        session.step(1, FRAME);
        frames += 1;
    }
    let first = run(&session);
    assert!(first.over, "hit: {first:?}");
    session.step(1, FRAME);
    let best = first.seconds;
    assert!(hud(&session).contains("Best"), "{}", hud(&session));

    // The frame of the hit, and the ones just after, do not skip the score.
    assert!(session.press("jump"));
    session.step(2, FRAME);
    session.release("jump");
    assert!(run(&session).over, "still showing the hit");

    session.step(40, FRAME);
    assert!(session.press("jump"));
    session.step(3, FRAME);
    session.release("jump");
    let again = run(&session);
    assert!(!again.over && again.seconds < best, "a new run: {again:?}");

    let p = player(&session);
    let at = session
        .world()
        .get::<Transform2D>(p)
        .expect("placed")
        .translation;
    let rock = session.world_mut().spawn();
    let world = session.world_mut();
    world.insert(rock, Rock);
    world.insert(
        rock,
        Transform2D::from_translation(at + fanalor_render::glam::Vec2::new(0.0, 0.6)),
    );
    world.insert(rock, fanalor_scene::Collider2D::Circle { radius: 0.5 });
    world.insert(rock, fanalor_scene::Sensor);
    world.insert(
        rock,
        fanalor_scene::RigidBody2D {
            body_type: fanalor_scene::body::BodyType::Kinematic,
            velocity: fanalor_render::glam::Vec2::new(0.0, -5.0),
            ..fanalor_scene::RigidBody2D::default()
        },
    );
    session.step(30, FRAME);
    assert!(run(&session).over, "the retry can end too");
    assert!(
        hud(&session).contains(&format!("{best:.1}")),
        "the record survived: {}",
        hud(&session)
    );
}

#[test]
fn rocks_keep_falling_at_high_refresh_rates_and_after_focus_spikes() {
    const FAST_FRAME: f32 = 1.0 / 144.0;

    let mut session = session();
    begin(&mut session);
    let p = player(&session);
    session.world_mut().remove::<Player>(p);
    session
        .world_mut()
        .get_mut::<Transform2D>(p)
        .expect("placed")
        .translation = fanalor_render::glam::Vec2::new(-30.0, 30.0);

    // 6 seconds at 144 Hz: most frames owe zero 60 Hz physics steps.
    session.step(144 * 6, FAST_FRAME);
    let before_spike = session.world().query::<Rock>().count();
    assert!(
        before_spike >= 4,
        "rocks kept spawning at 144 Hz: {before_spike}"
    );

    // Leaving the tab and returning hands the loop a long frame, then 144 Hz again.
    session.step(1, 2.5);
    // Clear existing rocks and verify fresh ones still arrive afterwards.
    let existing: Vec<_> = session.world().query::<Rock>().map(|(e, _)| e).collect();
    for rock in existing {
        session.world_mut().despawn(rock);
    }
    session.step(144 * 3, FAST_FRAME);
    let after_spike = session.world().query::<Rock>().count();
    assert!(
        after_spike >= 3,
        "fresh rocks still fall after returning: {after_spike}"
    );
}
