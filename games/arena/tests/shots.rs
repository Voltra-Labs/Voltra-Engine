//! Screenshots of the lobby screen and a run alone, for a person to look
//! at: not a check. `cargo test -p arena --test shots -- --ignored`, then
//! open `target/demo-shots/arena-*.png`.

use std::path::{Path, PathBuf};

use arena::{replication_config, Arena, Pilot, Session, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, WindowConfig};

const FRAME: f32 = 1.0 / 60.0;

fn shot(session: &mut Headless, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/demo-shots");
    std::fs::create_dir_all(&dir).expect("a folder for the shots");
    let suffix = std::env::var("SHOT_SUFFIX").unwrap_or_else(|_| "before".into());
    match session.screenshot(1280, 720) {
        Ok(image) => image
            .save_png(&dir.join(format!("arena-{name}-{suffix}.png")))
            .expect("the shot is written"),
        Err(e) => eprintln!("no shot: {e}"),
    }
}

fn open(session: Session, pilot: Pilot) -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_replication(replication_config())
        .with_game(Arena::new(session, pilot));
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(app, &scene)
        .expect("the scene loads")
        .with_screen(fanalor_render::glam::Vec2::new(1280.0, 720.0))
}

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn capture() {
    let mut lobby = open(Session::Menu, Pilot::Keys);
    lobby.step(10, FRAME);
    shot(&mut lobby, "1-lobby");
    drop(lobby);

    let mut solo = open(Session::Solo, Pilot::Keys);
    solo.step(30, FRAME);
    shot(&mut solo, "2-solo-start");
    solo.press("move_right");
    solo.press("move_up");
    solo.step(60, FRAME);
    solo.release("move_right");
    solo.release("move_up");
    shot(&mut solo, "3-solo-moved");
    for line in solo.take_logs() {
        eprintln!("log: {line:?}");
    }
}
