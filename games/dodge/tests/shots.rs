//! Screenshots of a scripted run, for a person to look at: not a check.
//! `cargo test -p dodge --test shots -- --ignored`, then open
//! `target/demo-shots/dodge-*.png`.

use dodge::{Dodge, FIRST_SCENE};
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
            .save_png(&dir.join(format!("dodge-{name}-{suffix}.png")))
            .expect("the shot is written"),
        Err(e) => eprintln!("no shot: {e}"),
    }
}

fn run(session: &Headless) -> dodge::Run {
    *session
        .world()
        .query::<dodge::Run>()
        .next()
        .expect("a run")
        .1
}

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn capture() {
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    let mut session =
        Headless::open(App::default().with_game(Dodge::default()), &scene).expect("loads");
    session.step(30, FRAME);
    shot(&mut session, "1-start");
    session.press("move_left");
    session.step(30, FRAME);
    session.release("move_left");
    session.step(60 * 3, FRAME);
    shot(&mut session, "2-falling");
    // Stand still until hit.
    let mut frames = 0;
    while !run(&session).over && frames < 60 * 60 {
        session.step(1, FRAME);
        frames += 1;
    }
    eprintln!("standing still lasted {:.1} s", run(&session).seconds);
    session.step(20, FRAME);
    shot(&mut session, "3-hit");
}
