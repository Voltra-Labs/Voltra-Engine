use super::*;
use fanalor_render::glam::Vec2;
use fanalor_scene::format::entity_with_id;
use fanalor_scene::{Sprite2D, Transform2D, UnknownComponents};
use ron::value::RawValue;

/// A [`PlayHost`] with no `App` and no GPU behind it.
///
/// The counters are what the transitions' side effects are asserted
/// against: a call this fake records is a call `UiFrame` would forward to
/// the real switch.
struct FakeHost {
    world: World,
    simulating: bool,
    steps: u32,
    resets: u32,
    resolves: u32,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            world: World::new(),
            simulating: false,
            steps: 0,
            resets: 0,
            resolves: 0,
        }
    }
}

impl PlayHost for FakeHost {
    fn world(&mut self) -> &mut World {
        &mut self.world
    }
    fn set_simulating(&mut self, simulating: bool) {
        self.simulating = simulating;
    }
    fn request_steps(&mut self, count: u32) {
        self.steps += count;
    }
    fn reset_physics(&mut self) {
        self.resets += 1;
    }
    fn resolve_scene_assets(&mut self) {
        self.resolves += 1;
    }
}

/// The three editor fields a transition touches, kept together so a test
/// body reads as the transition it exercises.
struct Fixture {
    registry: ComponentRegistry,
    selected: Selection,
    gizmo: Gizmo,
}

impl Fixture {
    fn new() -> Self {
        Self {
            registry: ComponentRegistry::with_defaults(),
            selected: Selection::default(),
            gizmo: Gizmo::default(),
        }
    }

    fn ctx(&mut self) -> PlayContext<'_> {
        PlayContext {
            registry: &self.registry,
            selected: &mut self.selected,
            gizmo: &mut self.gizmo,
        }
    }
}

/// An entity that is part of the scene: it carries an identity.
fn spawn_scene_entity(world: &mut World, at: Vec2) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Transform2D::from_translation(at));
    world.insert(entity, Sprite2D::default());
    entity
}

fn translation(world: &World, entity: Entity) -> Vec2 {
    world
        .get::<Transform2D>(entity)
        .expect("the transform is there")
        .translation
}

/// The one entity in the world, found by identity rather than by handle.
fn only_entity(world: &World) -> Entity {
    let mut all = world.query::<SceneId>().map(|(e, _)| e);
    let entity = all.next().expect("exactly one scene entity");
    assert!(all.next().is_none(), "exactly one scene entity");
    entity
}

#[test]
fn play_from_editing_takes_a_snapshot() {
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let mut fixture = Fixture::new();
    let mut play = Play::default();

    play.play(fixture.ctx(), &mut host);

    assert_eq!(play.state(), PlayState::Playing);
    assert!(play.snapshot.is_some());
    assert!(host.simulating);
}

#[test]
fn play_from_paused_does_not_replace_the_snapshot() {
    // The regression that would make Stop restore a mid-air scene: pause is
    // a switch on simulation, not a new starting point.
    let mut host = FakeHost::new();
    let entity = spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let mut fixture = Fixture::new();
    let mut play = Play::default();

    play.play(fixture.ctx(), &mut host);
    play.pause(&mut host);
    host.world
        .get_mut::<Transform2D>(entity)
        .expect("the transform is there")
        .translation = Vec2::new(0.0, -5.0);
    play.play(fixture.ctx(), &mut host);

    play.stop(fixture.ctx(), &mut host);

    let restored = only_entity(&host.world);
    assert_eq!(translation(&host.world, restored), Vec2::ZERO);
}

#[test]
fn pause_stops_the_simulation_without_leaving_play() {
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let mut fixture = Fixture::new();
    let mut play = Play::default();
    play.play(fixture.ctx(), &mut host);

    play.pause(&mut host);

    assert_eq!(play.state(), PlayState::Paused);
    assert!(!host.simulating);
    assert!(play.snapshot.is_some(), "pause must not consume it");
}

#[test]
fn step_in_editing_does_nothing() {
    // Step outside play is not a stepper: there is no snapshot to put back.
    let mut host = FakeHost::new();
    let mut play = Play::default();

    play.step(&mut host);

    assert_eq!(play.state(), PlayState::Editing);
    assert_eq!(host.steps, 0);
}

#[test]
fn step_while_paused_asks_for_exactly_one() {
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let mut fixture = Fixture::new();
    let mut play = Play::default();
    play.play(fixture.ctx(), &mut host);
    play.pause(&mut host);

    play.step(&mut host);

    assert_eq!(host.steps, 1);
    assert_eq!(play.state(), PlayState::Paused, "a step is not a resume");
    assert!(!host.simulating);
}

#[test]
fn stop_in_editing_does_nothing() {
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let before = host.world.entity_count();
    let mut fixture = Fixture::new();
    let mut play = Play::default();

    play.stop(fixture.ctx(), &mut host);

    assert_eq!(play.state(), PlayState::Editing);
    assert_eq!(host.world.entity_count(), before);
    assert_eq!(host.resets, 0, "nothing was simulated, nothing to reset");
}

#[test]
fn a_failed_snapshot_leaves_the_editor_editing() {
    // Entering play without a way back is the one outcome this mode exists
    // to prevent, so the error path is the design.
    let mut host = FakeHost::new();
    let entity = spawn_scene_entity(&mut host.world, Vec2::ZERO);
    host.world.insert(entity, Unserialisable);
    let mut fixture = Fixture::new();
    fixture
        .registry
        .register::<Unserialisable>("Unserialisable");
    let mut play = Play::default();

    play.play(fixture.ctx(), &mut host);

    assert_eq!(play.state(), PlayState::Editing);
    assert!(play.snapshot.is_none());
    assert!(!host.simulating);
}

/// A component whose `Serialize` always fails — the one real way
/// `to_scene_file` can error.
struct Unserialisable;

impl serde::Serialize for Unserialisable {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error as _;
        Err(S::Error::custom("this component refuses to serialise"))
    }
}

impl<'de> serde::Deserialize<'de> for Unserialisable {
    fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        Err(D::Error::custom("this component refuses to deserialise"))
    }
}

mod stop;
