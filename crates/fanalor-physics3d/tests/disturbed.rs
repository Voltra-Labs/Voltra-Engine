//! A sleeping body wakes for whatever changes what it rests in, not only
//! for what it was resting on: a collider moved into it from outside the
//! step, a support that stops being solid for it, its own body's settings.

mod common;

use common::Scene;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, CollisionLayers, RigidBody3D, Sensor, Transform3D};

/// A floor and a 1 m crate asleep on it.
fn sleeping_crate() -> (Scene, Entity, Entity) {
    let mut scene = Scene::new();
    let floor = scene.floor(20.0);
    let crate_body = scene.body(
        Vec3::new(0.0, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene.run(2.0);
    assert!(scene.physics.is_asleep(crate_body), "settled first");
    (scene, floor, crate_body)
}

#[test]
fn a_wall_moved_into_a_sleeper_wakes_it_and_pushes_it_out() {
    let (mut scene, _, crate_body) = sleeping_crate();
    let wall = scene.spawn(Transform3D::from_translation(Vec3::new(5.0, 0.5, 0.0)));
    scene
        .world
        .insert(wall, Collider3D::cuboid(Vec3::new(0.5, 0.5, 2.0)));
    scene.run(0.5);
    assert!(
        scene.physics.is_asleep(crate_body),
        "a wall far off is nothing"
    );

    // Teleported to overlap the crate by 0.4 m, as an editor or a level
    // script moves a static collider.
    if let Some(transform) = scene.world.get_mut::<Transform3D>(wall) {
        transform.translation.x = 0.6;
    }
    scene.step();
    assert!(
        !scene.physics.is_asleep(crate_body),
        "a new contact wakes it"
    );
    scene.run(1.0);

    assert!(
        scene.position(crate_body).x < -0.39,
        "pushed out of the wall: x = {}",
        scene.position(crate_body).x
    );
}

#[test]
fn a_kinematic_body_moved_by_its_transform_wakes_a_sleeper_it_enters() {
    // The animator's way: the transform is written, the velocity stays zero.
    let (mut scene, _, crate_body) = sleeping_crate();
    let pusher = scene.spawn(Transform3D::from_translation(Vec3::new(-5.0, 0.5, 0.0)));
    scene
        .world
        .insert(pusher, Collider3D::cuboid(Vec3::splat(0.5)));
    scene.world.insert(pusher, RigidBody3D::new_kinematic());
    scene.run(0.5);
    assert!(scene.physics.is_asleep(crate_body));

    if let Some(transform) = scene.world.get_mut::<Transform3D>(pusher) {
        transform.translation.x = -0.6;
    }
    scene.step();

    assert!(!scene.physics.is_asleep(crate_body));
}

#[test]
fn a_floor_that_turns_sensor_or_stops_seeing_the_sleeper_lets_it_fall() {
    for change in ["sensor", "layers"] {
        let (mut scene, floor, crate_body) = sleeping_crate();
        match change {
            "sensor" => {
                scene.world.insert(floor, Sensor);
            }
            _ => {
                // On layer 0 and looking at none: the crate, on every layer by
                // default, is no longer seen by it.
                scene
                    .world
                    .insert(floor, CollisionLayers::new(CollisionLayers::bit(0), 0));
            }
        }
        scene.run(0.5);

        assert!(
            !scene.physics.is_asleep(crate_body),
            "{change}: it woke rather than hanging"
        );
        assert!(
            scene.position(crate_body).y < 0.0,
            "{change}: and fell: y = {}",
            scene.position(crate_body).y
        );
    }
}

#[test]
fn a_change_to_the_sleepers_own_body_wakes_it() {
    let changes: [fn(&mut RigidBody3D); 4] = [
        |body| body.gravity_scale = -1.0,
        |body| body.linear_damping = 3.0,
        |body| body.lock_rotation = [true; 3],
        |body| body.mass = fanalor_scene::BodyMass3D::Total(5.0),
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let (mut scene, _, crate_body) = sleeping_crate();
        change(scene.body_mut(crate_body));
        scene.step();

        assert!(
            !scene.physics.is_asleep(crate_body),
            "change {index}: a body set differently is simulated again"
        );
    }
}
