//! The jump on the first level, played headless: a press a moment before
//! landing still jumps, and a tap hops lower than a held press.

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_platformer::{walker, Platformer, FIRST_LEVEL};
use fanalor_render::glam::Vec2;
use fanalor_scene::Transform;

const FRAME: f32 = 1.0 / 60.0;

fn level() -> Headless {
    let mut app = App::default().with_game(Platformer::default());
    app.gravity = Vec2::new(0.0, -9.81);
    Headless::open(app, &AssetPath::new(FIRST_LEVEL).expect("a path")).expect("the level loads")
}

fn height(session: &Headless) -> f32 {
    let me = walker::find(session.world()).expect("a walker");
    session
        .world()
        .get::<Transform>(me)
        .expect("placed")
        .translation
        .y
}

/// The highest the walker gets in `frames` frames.
fn peak(session: &mut Headless, frames: u32) -> f32 {
    let mut top = height(session);
    for _ in 0..frames {
        session.step(1, FRAME);
        top = top.max(height(session));
    }
    top
}

/// The level, with the walker landed at the start, and where it stands.
fn standing() -> (Headless, f32) {
    let mut session = level();
    session.step(90, FRAME);
    let floor = height(&session);
    (session, floor)
}

#[test]
fn a_press_just_before_landing_jumps_on_landing() {
    let (mut session, floor) = standing();
    let me = walker::find(session.world()).expect("a walker");
    // About ten frames of fall; the press comes with five still to go.
    walker::place(session.world_mut(), me, Vec2::new(0.0, floor + 0.15));
    session.step(5, FRAME);
    assert!(height(&session) > floor + 0.01, "still in the air");
    session.press("jump");
    let top = peak(&mut session, 60);
    session.release("jump");
    assert!(
        top > floor + 1.5,
        "the early press was kept and jumped: {} above the floor",
        top - floor
    );
}

#[test]
fn a_tap_hops_lower_than_a_held_jump() {
    let (mut held, floor) = standing();
    held.press("jump");
    let high = peak(&mut held, 90) - floor;
    held.release("jump");

    let (mut tapped, floor) = standing();
    tapped.press("jump");
    tapped.step(2, FRAME);
    tapped.release("jump");
    let low = peak(&mut tapped, 90) - floor;

    assert!(high > 2.0, "a held jump clears two units: {high}");
    assert!(low < high * 0.6, "a tap is a hop: {low} against {high}");
    assert!(low > 0.3, "but still leaves the floor: {low}");
}
