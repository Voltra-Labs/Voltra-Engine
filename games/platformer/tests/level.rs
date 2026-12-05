//! The first level played headless: walked right into a coin, the counter
//! counting it, and a coin worth more counting for more.

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, KeyCode};
use fanalor_ecs::World;
use fanalor_platformer::components::{Coin, CoinCounter};
use fanalor_platformer::{walker, Platformer, FIRST_LEVEL};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Text, Transform2D};

const FRAME: f32 = 1.0 / 60.0;

fn level(game: Platformer) -> Headless {
    let app = App::default().with_game(game);
    let mut app = app;
    app.gravity = fanalor_render::glam::Vec2::new(0.0, -9.81);
    Headless::open(app, &AssetPath::new(FIRST_LEVEL).expect("a path")).expect("the level loads")
}

pub fn counter(world: &World) -> String {
    let (entity, _) = world
        .query::<CoinCounter>()
        .next()
        .expect("the level has a counter");
    world.get::<Text>(entity).expect("a text").content.clone()
}

#[test]
fn the_second_level_loads_with_every_component_known() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/scenes/platformer-2.ron");
    let mut registry = fanalor_scene::ComponentRegistry::with_defaults();
    fanalor_platformer::components::register(&mut registry);
    let mut world = World::new();
    fanalor_scene::format::load(&path, &registry, &mut world).expect("the shipped level loads");
    assert!(world.entity_count() >= 4);
    assert!(
        world
            .query::<fanalor_scene::UnknownComponents>()
            .next()
            .is_none(),
        "nothing in it is unregistered"
    );
}

#[test]
fn the_level_holds_the_games_components() {
    let session = level(Platformer::default());
    assert_eq!(session.world().query::<Coin>().count(), 3);
    assert_eq!(counter(session.world()), "Coins 0 / 3");
}

#[test]
fn walking_right_takes_the_first_coin_and_counts_it() {
    let mut session = level(Platformer::default());
    session.step(30, FRAME);
    assert!(session.press("move_right"));
    let mut frames = 0;
    while counter(session.world()) == "Coins 0 / 3" && frames < 240 {
        session.step(1, FRAME);
        frames += 1;
    }

    assert_eq!(
        counter(session.world()),
        "Coins 1 / 3",
        "after {frames} frames"
    );
    assert_eq!(session.world().query::<Coin>().count(), 2);
}

#[test]
fn a_coin_worth_more_counts_for_more() {
    let mut session = level(Platformer::default());
    let coins: Vec<_> = session.world().query::<Coin>().map(|(e, _)| e).collect();
    for coin in coins {
        session
            .world_mut()
            .get_mut::<Coin>(coin)
            .expect("a coin")
            .value = 5;
    }
    session.step(30, FRAME);
    session.press("move_right");
    session.step(150, FRAME);

    assert!(
        counter(session.world()).starts_with("Coins 5 / 15"),
        "{}",
        counter(session.world())
    );
}

#[test]
fn f11_goes_fullscreen_and_back() {
    use fanalor_core::{Fullscreen, KeyCode};

    let mut session = level(Platformer::default());
    session.step(2, FRAME);
    for expected in [Fullscreen::Borderless, Fullscreen::Windowed] {
        session.input_mut().on_key(KeyCode::F11, true, false);
        session.step(1, FRAME);
        session.input_mut().on_key(KeyCode::F11, false, false);
        session.step(1, FRAME);
        assert_eq!(session.window().fullscreen(), expected);
    }
}

#[test]
fn falling_out_of_the_level_returns_to_the_start() {
    let mut session = level(Platformer::default());
    let me = walker::find(session.world()).expect("a walker");
    walker::place(session.world_mut(), me, Vec2::new(0.0, -9.0));
    session.step(3, FRAME);
    let at = session
        .world()
        .get::<Transform2D>(me)
        .expect("placed")
        .translation;
    assert!(at.y > -1.0 && at.x.abs() < 0.5, "back near the start: {at}");
}

/// Holds the walker on `at` for a few frames, so a sensor it overlaps is
/// seen: the touch is reported on the step after the overlap.
fn overlap(session: &mut Headless, at: Vec2) {
    for _ in 0..12 {
        let Some(me) = walker::find(session.world()) else {
            return;
        };
        walker::place(session.world_mut(), me, at);
        session.step(1, FRAME);
    }
}

#[test]
fn the_goals_lead_to_level_two_then_a_win_and_r_starts_again() {
    let mut session = level(Platformer::default());
    session.step(5, FRAME);
    overlap(&mut session, Vec2::new(10.5, -1.9));
    let shown = counter(session.world());
    assert!(
        shown.contains("/ 6"),
        "level 2's coins join the total: {shown}"
    );

    overlap(&mut session, Vec2::new(13.5, -1.4));
    let won = counter(session.world());
    assert!(won.starts_with("You win!"), "{won}");

    session.input_mut().on_key(KeyCode::KeyR, true, false);
    session.step(1, FRAME);
    session.input_mut().on_key(KeyCode::KeyR, false, false);
    session.step(2, FRAME);
    assert_eq!(counter(session.world()), "Coins 0 / 3");
    let coin_returned = session.world().query::<Coin>().any(|(entity, _)| {
        session
            .world()
            .get::<Transform2D>(entity)
            .is_some_and(|transform| (transform.translation.x - 2.0).abs() < 0.05)
    });
    assert!(coin_returned, "the first level is back");
}

fn hints_hidden(session: &Headless) -> Vec<bool> {
    let world = session.world();
    world
        .query::<fanalor_platformer::components::TouchHint>()
        .map(|(entity, _)| fanalor_scene::ui::hidden::is_hidden(world, entity))
        .collect()
}

#[test]
fn touch_controls_show_only_once_the_screen_is_touched() {
    use fanalor_core::input::TouchPhase;

    let mut session = level(Platformer::default());
    session.step(5, FRAME);
    assert_eq!(hints_hidden(&session), vec![true, true], "hidden at first");
    session
        .input_mut()
        .on_touch(1, TouchPhase::Started, Vec2::new(100.0, 600.0));
    session.step(1, FRAME);
    session
        .input_mut()
        .on_touch(1, TouchPhase::Ended, Vec2::new(100.0, 600.0));
    session.step(5, FRAME);
    assert_eq!(hints_hidden(&session), vec![false, false], "shown for good");
}
