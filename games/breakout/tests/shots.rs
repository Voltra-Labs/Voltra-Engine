//! Screenshots of a scripted match, for a person to look at: not a check.
//! `cargo test -p breakout --test shots -- --ignored`, then open
//! `target/demo-shots/breakout-*.png`.

use breakout::{Breakout, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use std::path::PathBuf;

const FRAME: f32 = 1.0 / 60.0;

fn shot(session: &mut Headless, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/demo-shots");
    std::fs::create_dir_all(&dir).expect("a folder for the shots");
    let suffix = std::env::var("SHOT_SUFFIX").unwrap_or_else(|_| "before".into());
    match session.screenshot(1280, 720) {
        Ok(image) => image
            .save_png(&dir.join(format!("breakout-{name}-{suffix}.png")))
            .expect("the shot is written"),
        Err(e) => eprintln!("no shot: {e}"),
    }
}

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn capture() {
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    let mut session =
        Headless::open(App::default().with_game(Breakout::default()), &scene).expect("loads");
    session.step(30, FRAME);
    shot(&mut session, "1-serve");
    session.press("jump");
    session.step(1, FRAME);
    session.release("jump");
    session.step(90, FRAME);
    shot(&mut session, "2-play");
    // Follow the ball with the paddle for a while.
    for _ in 0..(60 * 20) {
        let ball = session
            .world()
            .query::<breakout::Ball>()
            .next()
            .map(|(e, _)| e)
            .expect("a ball");
        let paddle = session
            .world()
            .query::<breakout::Paddle>()
            .next()
            .map(|(e, _)| e)
            .expect("a paddle");
        let bx = session
            .world()
            .get::<fanalor_scene::Transform2D>(ball)
            .expect("placed")
            .translation
            .x;
        let px = session
            .world()
            .get::<fanalor_scene::Transform2D>(paddle)
            .expect("placed")
            .translation
            .x;
        session.release("move_left");
        session.release("move_right");
        if bx > px + 0.3 {
            session.press("move_right");
        } else if bx < px - 0.3 {
            session.press("move_left");
        }
        session.step(1, FRAME);
        if session
            .world()
            .query::<breakout::Score>()
            .next()
            .is_some_and(|(_, s)| s.balls < 3)
        {
            break;
        }
    }
    session.release("move_left");
    session.release("move_right");
    shot(&mut session, "3-rally");
    let score = *session
        .world()
        .query::<breakout::Score>()
        .next()
        .expect("score")
        .1;
    eprintln!("after rally: {score:?}");
    // Lose the rest of the balls.
    for _ in 0..3 {
        session.press("jump");
        session.step(1, FRAME);
        session.release("jump");
        session.step(60 * 8, FRAME);
    }
    shot(&mut session, "4-over");
}
