//! Stop: what play changed is put back by scene identity.

use super::*;

#[test]
fn stop_restores_a_moved_transform() {
    let mut host = FakeHost::new();
    let entity = spawn_scene_entity(&mut host.world, Vec2::new(1.0, 2.0));
    let mut fixture = Fixture::new();
    let mut play = Play::default();
    play.play(fixture.ctx(), &mut host);
    host.world
        .get_mut::<Transform2D>(entity)
        .expect("the transform is there")
        .translation = Vec2::new(-9.0, -9.0);

    play.stop(fixture.ctx(), &mut host);

    let restored = only_entity(&host.world);
    assert_eq!(translation(&host.world, restored), Vec2::new(1.0, 2.0));
    assert_eq!(play.state(), PlayState::Editing);
    assert!(!host.simulating);
}

#[test]
fn stop_despawns_what_play_spawned() {
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let mut fixture = Fixture::new();
    let mut play = Play::default();
    play.play(fixture.ctx(), &mut host);
    spawn_scene_entity(&mut host.world, Vec2::new(5.0, 5.0));

    play.stop(fixture.ctx(), &mut host);

    assert_eq!(host.world.query::<SceneId>().count(), 1);
    let survivor = only_entity(&host.world);
    assert_eq!(translation(&host.world, survivor), Vec2::ZERO);
}

#[test]
fn stop_respawns_what_play_despawned() {
    let mut host = FakeHost::new();
    let entity = spawn_scene_entity(&mut host.world, Vec2::new(3.0, 0.0));
    let id = *host.world.get::<SceneId>(entity).expect("it has one");
    let mut fixture = Fixture::new();
    let mut play = Play::default();
    play.play(fixture.ctx(), &mut host);
    host.world.despawn(entity);

    play.stop(fixture.ctx(), &mut host);

    let restored = entity_with_id(&host.world, id).expect("it must come back");
    assert_eq!(translation(&host.world, restored), Vec2::new(3.0, 0.0));
}

#[test]
fn an_entity_without_a_scene_id_is_left_alone() {
    // Transient by the same definition `Scene ▸ Clear` uses: not captured
    // by the snapshot, and not despawned by the restore.
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let transient = host.world.spawn();
    host.world.insert(
        transient,
        Transform2D::from_translation(Vec2::new(7.0, 7.0)),
    );
    let mut fixture = Fixture::new();
    let mut play = Play::default();

    play.play(fixture.ctx(), &mut host);
    play.stop(fixture.ctx(), &mut host);

    assert!(
        host.world.is_alive(transient),
        "it must survive the restore"
    );
    assert_eq!(translation(&host.world, transient), Vec2::new(7.0, 7.0));
}

#[test]
fn unknown_components_survive_the_round_trip() {
    // The snapshot goes through the same format a save does, so a scene
    // authored by a newer build must not lose anything to a play session.
    let mut host = FakeHost::new();
    let entity = spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let value: Box<RawValue> = RawValue::from_ron("(mass: 5.0)")
        .expect("valid RON")
        .to_owned();
    let mut unknown = UnknownComponents::default();
    unknown.0.insert("Physics".to_owned(), value.clone());
    host.world.insert(entity, unknown);
    let mut fixture = Fixture::new();
    let mut play = Play::default();

    play.play(fixture.ctx(), &mut host);
    play.stop(fixture.ctx(), &mut host);

    let restored = only_entity(&host.world);
    let kept = host
        .world
        .get::<UnknownComponents>(restored)
        .expect("the unknown component must come back");
    assert_eq!(kept.0.get("Physics"), Some(&value));
}

#[test]
fn the_selection_survives_by_scene_id() {
    // Every `Entity` handle is stale after a despawn-and-respawn, so the
    // selection is matched by identity or not at all.
    let mut host = FakeHost::new();
    let entity = spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let id = *host.world.get::<SceneId>(entity).expect("it has one");
    let mut fixture = Fixture::new();
    fixture.selected = Selection::single(entity);
    let mut play = Play::default();

    play.play(fixture.ctx(), &mut host);
    play.stop(fixture.ctx(), &mut host);

    let selected = fixture
        .selected
        .primary()
        .expect("the selection must survive");
    assert_eq!(host.world.get::<SceneId>(selected), Some(&id));
}

#[test]
fn a_selection_made_during_play_is_cleared_by_stop() {
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let mut fixture = Fixture::new();
    let mut play = Play::default();
    play.play(fixture.ctx(), &mut host);
    fixture.selected = Selection::single(spawn_scene_entity(&mut host.world, Vec2::new(2.0, 0.0)));

    play.stop(fixture.ctx(), &mut host);

    assert_eq!(
        fixture.selected.primary(),
        None,
        "it named an entity the snapshot never held"
    );
}

#[test]
fn stop_resets_physics_and_re_resolves_textures() {
    // The impulses and the clock's debt belong to a world that no longer
    // exists, and every texture handle died with the despawn.
    let mut host = FakeHost::new();
    spawn_scene_entity(&mut host.world, Vec2::ZERO);
    let mut fixture = Fixture::new();
    let mut play = Play::default();
    play.play(fixture.ctx(), &mut host);

    play.stop(fixture.ctx(), &mut host);

    assert_eq!(host.resets, 1);
    assert_eq!(host.resolves, 1);
}

#[test]
fn stop_restores_a_3d_compound_the_simulation_moved_and_resets_its_world() {
    use fanalor_assets::Meshes;
    use fanalor_physics3d::PhysicsWorld3D;
    use fanalor_render::glam::{Quat, Vec3};
    use fanalor_scene::{hierarchy, Collider3D, Parent, RigidBody3D, Transform3D};

    let mut host = FakeHost::new();
    let spawn = |world: &mut World, at: Vec3| {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Transform3D::from_translation(at));
        entity
    };
    let floor = spawn(&mut host.world, Vec3::new(0.0, -0.5, 0.0));
    host.world
        .insert(floor, Collider3D::cuboid(Vec3::new(10.0, 0.5, 10.0)));
    let body = spawn(&mut host.world, Vec3::new(0.0, 3.0, 0.0));
    host.world.insert(body, RigidBody3D::new_dynamic(2.0));
    host.world
        .insert(body, Collider3D::cuboid(Vec3::splat(0.5)));
    if let Some(transform) = host.world.get_mut::<Transform3D>(body) {
        transform.rotation = Quat::from_rotation_z(0.6);
    }
    let part = spawn(&mut host.world, Vec3::new(1.5, 0.0, 0.0));
    host.world
        .insert(part, Collider3D::cuboid(Vec3::splat(0.5)));
    hierarchy::set_parent(&mut host.world, part, body).expect("a part under its body");
    let authored = *host.world.get::<Transform3D>(body).expect("a transform");
    let body_id = *host.world.get::<SceneId>(body).expect("an id");
    let part_id = *host.world.get::<SceneId>(part).expect("an id");
    let mut fixture = Fixture::new();
    let mut play = Play::default();

    play.play(fixture.ctx(), &mut host);
    // What core's loop does while playing: the 3D world steps the scene.
    let mut physics = PhysicsWorld3D::new();
    let meshes = Meshes::new();
    for _ in 0..120 {
        physics.step_once(
            &mut host.world,
            &meshes,
            Vec3::new(0.0, -9.81, 0.0),
            1.0 / 60.0,
        );
    }
    let fallen = *host.world.get::<Transform3D>(body).expect("a transform");
    assert!(fallen.translation.y < 1.5, "it fell while playing");
    play.stop(fixture.ctx(), &mut host);

    let body = entity_with_id(&host.world, body_id).expect("the body comes back");
    let part = entity_with_id(&host.world, part_id).expect("its part comes back");
    assert_eq!(host.world.get::<Transform3D>(body), Some(&authored));
    let restored = host.world.get::<RigidBody3D>(body).expect("a body");
    assert_eq!(restored.velocity, Vec3::ZERO);
    assert_eq!(restored.angular_velocity, Vec3::ZERO);
    assert_eq!(
        host.world.get::<Parent>(part).map(|parent| parent.id),
        Some(body_id),
        "the part is under its body again"
    );
    assert_eq!(
        host.resets, 1,
        "the worlds forget the play session's contacts and sleep"
    );
}
