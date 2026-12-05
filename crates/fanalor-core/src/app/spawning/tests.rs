//! Prefabs spawned from a tick and before the first one.

use super::*;
use fanalor_render::glam::Vec2;
use fanalor_scene::{ComponentRegistry, Name, SceneId, Transform2D};
use fanalor_testkit::scratch_root;
use std::cell::RefCell;
use std::rc::Rc;

/// An asset root holding `coin.ron`: one named, positioned entity.
fn root_with_a_coin() -> fanalor_testkit::Scratch {
    let root = scratch_root();
    let mut world = fanalor_ecs::World::new();
    let coin = world.spawn();
    world.insert(coin, SceneId::new());
    world.insert(coin, Name::new("coin"));
    world.insert(coin, Transform2D::default());
    fanalor_scene::format::save(
        &world,
        &ComponentRegistry::with_defaults(),
        &root.join("coin.ron"),
    )
    .expect("the fixture writes");
    root
}

fn coin() -> AssetPath {
    AssetPath::new("coin.ron").expect("valid")
}

#[test]
fn a_tick_spawns_a_3d_prefab_where_it_is_told() {
    let root = scratch_root();
    let mut world = fanalor_ecs::World::new();
    let lamp = world.spawn();
    world.insert(lamp, SceneId::new());
    world.insert(lamp, fanalor_scene::Transform3D::default());
    fanalor_scene::format::save(
        &world,
        &ComponentRegistry::with_defaults(),
        &root.join("lamp.ron"),
    )
    .expect("the fixture writes");
    let spawned = Rc::new(RefCell::new(Vec::new()));
    let seen = spawned.clone();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_simulation()
        .with_update(move |tick| {
            let lamp = tick.prefab(&AssetPath::new("lamp.ron").expect("valid"));
            let at = fanalor_scene::Transform3D::from_translation(fanalor_render::glam::Vec3::new(
                1.0, 2.0, 3.0,
            ));
            let instance = tick.spawn(lamp, at).expect("the prefab reads");
            seen.borrow_mut().extend(instance.roots);
        });

    app.advance(1.0 / 60.0);

    let roots = spawned.borrow();
    assert_eq!(roots.len(), 1);
    assert_eq!(
        app.world
            .get::<fanalor_scene::Transform3D>(roots[0])
            .map(|t| t.translation),
        Some(fanalor_render::glam::Vec3::new(1.0, 2.0, 3.0))
    );
}

#[test]
fn a_tick_spawns_a_prefab_where_it_is_told() {
    let spawned = Rc::new(RefCell::new(Vec::new()));
    let seen = spawned.clone();
    let root = root_with_a_coin();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_simulation()
        .with_update(move |tick| {
            let coin = tick.prefab(&coin());
            let instance = tick
                .spawn(coin, Transform2D::from_translation(Vec2::new(3.0, 4.0)))
                .expect("the prefab reads");
            seen.borrow_mut().extend(instance.roots);
        });

    app.advance(1.0 / 60.0);

    let roots = spawned.borrow();
    assert_eq!(roots.len(), 1);
    assert_eq!(
        app.world
            .get::<Transform2D>(roots[0])
            .map(|t| t.translation),
        Some(Vec2::new(3.0, 4.0))
    );
    assert!(app.spawned.is_empty(), "the queue was resolved and emptied");
}

#[test]
fn a_tick_that_spawns_every_frame_makes_one_per_frame() {
    let root = root_with_a_coin();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_simulation()
        .with_update(|tick| {
            let coin = tick.prefab(&coin());
            tick.spawn(coin, Transform2D::default()).expect("reads");
        });

    for _ in 0..3 {
        app.advance(1.0 / 60.0);
    }

    assert_eq!(app.world.component_count::<Name>(), 3);
}

#[test]
fn a_forged_handle_spawns_nothing_rather_than_panicking() {
    let root = scratch_root();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_simulation()
        .with_update(|tick| {
            let instance = tick
                .spawn(Handle::forge(40, 0), Transform2D::default())
                .expect("not an error");
            assert!(instance.entities.is_empty());
        });

    app.advance(1.0 / 60.0);

    assert_eq!(app.world.entity_count(), 0);
}

#[test]
fn an_entity_despawned_by_the_tick_that_made_it_is_skipped() {
    let root = root_with_a_coin();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_simulation()
        .with_update(|tick| {
            let coin = tick.prefab(&coin());
            let instance = tick.spawn(coin, Transform2D::default()).expect("reads");
            for entity in instance.entities {
                tick.world.despawn(entity);
            }
        });

    app.advance(1.0 / 60.0);

    assert_eq!(app.world.entity_count(), 0);
}

#[test]
fn a_game_can_load_its_prefabs_before_the_first_tick() {
    let root = root_with_a_coin();
    let mut app = App::default().with_asset_root(&root);

    let handle = app.prefabs().load(&coin());

    assert_eq!(app.prefabs().get(handle).len(), 1);
}
