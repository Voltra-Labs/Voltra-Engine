//! Screenshots of a scripted run, for a person to look at: not a check.
//! `cargo test -p fanalor-platformer --test shots -- --ignored`, then open
//! `target/demo-shots/platformer-*.png`.

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_platformer::{walker, Platformer, FIRST_LEVEL};
use fanalor_render::glam::Vec2;
use fanalor_scene::Transform2D;
use std::path::PathBuf;

const FRAME: f32 = 1.0 / 60.0;

fn shot(session: &mut Headless, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/demo-shots");
    std::fs::create_dir_all(&dir).expect("a folder for the shots");
    let suffix = std::env::var("SHOT_SUFFIX").unwrap_or_else(|_| "before".into());
    match session.screenshot(1280, 720) {
        Ok(image) => image
            .save_png(&dir.join(format!("platformer-{name}-{suffix}.png")))
            .expect("the shot is written"),
        Err(e) => eprintln!("no shot: {e}"),
    }
}

fn at(session: &Headless) -> Vec2 {
    let me = walker::find(session.world()).expect("a walker");
    session
        .world()
        .get::<Transform2D>(me)
        .expect("placed")
        .translation
}

fn hold_jump(session: &mut Headless, frames: u32) {
    session.press("jump");
    session.step(frames, FRAME);
    session.release("jump");
}

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn capture() {
    let mut app = App::default().with_game(Platformer::default());
    app.gravity = Vec2::new(0.0, -9.81);
    let mut session = Headless::open(app, &AssetPath::new(FIRST_LEVEL).expect("a path"))
        .expect("loads")
        .with_screen(Vec2::new(1280.0, 720.0));
    session.step(30, FRAME);
    shot(&mut session, "1-start");
    session.press("move_right");
    for second in 0..12 {
        hold_jump(&mut session, 12);
        session.step(48, FRAME);
        eprintln!("t={second}s walker at {}", at(&session));
        if second == 2 {
            shot(&mut session, "2-walk");
        }
    }
    session.release("move_right");
    shot(&mut session, "3-later");
    for line in session.take_logs() {
        eprintln!("log: {line:?}");
    }
}
