//! The scores line, read as a player reads it: alone, the one player is
//! `You`; before anyone has joined there are no empty scores to show.

use std::path::Path;

use arena::{replication_config, Arena, Pilot, Session, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_scene::{Name, Text};

const FRAME: f32 = 1.0 / 60.0;

fn open(session: Session) -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_replication(replication_config())
        .with_game(Arena::new(session, Pilot::Keys));
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(app, &scene).expect("the scene loads")
}

fn text(game: &Headless, name: &str) -> String {
    let world = game.world();
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .and_then(|(entity, _)| world.get::<Text>(entity))
        .map(|text| text.content.clone())
        .unwrap_or_else(|| panic!("the scene has a {name} text"))
}

#[test]
fn alone_the_player_is_you() {
    let mut game = open(Session::Solo);
    game.step(5, FRAME);
    assert_eq!(text(&game, "Scores"), "You 0   — first to 5");
}

#[test]
fn the_lobby_shows_the_target_not_an_empty_score() {
    let mut game = open(Session::Menu);
    game.step(5, FRAME);
    assert_eq!(text(&game, "Scores"), "Arena — first to 5");
}

#[test]
fn the_controls_are_on_screen() {
    let game = open(Session::Solo);
    let controls = text(&game, "Controls");
    assert!(
        controls.contains("Space") && controls.contains("WASD"),
        "{controls}"
    );
}
