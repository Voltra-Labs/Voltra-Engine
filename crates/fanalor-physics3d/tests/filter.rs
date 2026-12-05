//! Acceptance 5 of stage 149: layers and sensors, the shared
//! `CollisionLayers` and `Sensor` 2D reads, in 3D.

mod common;

use common::Scene;
use fanalor_physics3d::CollisionEvent3D;
use fanalor_render::glam::Vec3;
use fanalor_scene::{hierarchy, Collider3D, CollisionLayers, Sensor, Touch, Transform3D};

#[test]
fn acceptance_5a_a_body_on_a_layer_the_floor_does_not_look_at_falls_through() {
    let mut scene = Scene::new();
    let floor = scene.floor(10.0);
    scene
        .world
        .insert(floor, CollisionLayers::on(0).looking_at(0));
    let kept = scene.body(Vec3::new(-2.0, 1.0, 0.0), Collider3D::sphere(0.5), 1.0);
    let ghost = scene.body(Vec3::new(2.0, 1.0, 0.0), Collider3D::sphere(0.5), 1.0);
    // On layer 1, looking at everything: the floor does not look at it,
    // and the rule is symmetric.
    scene.world.insert(ghost, CollisionLayers::on(1));
    // Set once on a compound's body, its parts follow: a child collider
    // with no layers of its own is on layer 1 too.
    let part = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, -0.75, 0.0)));
    scene.world.insert(part, Collider3D::sphere(0.25));
    hierarchy::set_parent(&mut scene.world, part, ghost).expect("a part under its body");

    scene.run(1.5);

    assert!(
        (scene.position(kept).y - 0.5).abs() < 0.02,
        "the default collides"
    );
    assert!(
        scene.position(ghost).y < -2.0,
        "filtered out, it fell through"
    );
    assert!(scene
        .physics
        .events()
        .iter()
        .all(|e| e.other(ghost).is_none()));
}

#[test]
fn acceptance_5b_a_sensor_detects_and_never_pushes() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    // A static trigger volume a ball falls through, and a pickup radius on
    // a body: a sensor child, its own side in the events.
    let trigger = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 3.0, 0.0)));
    scene
        .world
        .insert(trigger, Collider3D::cuboid(Vec3::new(1.0, 0.5, 1.0)));
    scene.world.insert(trigger, Sensor);
    let ball = scene.body(Vec3::new(0.0, 5.0, 0.0), Collider3D::sphere(0.25), 1.0);
    let radius = scene.spawn(Transform3D::default());
    scene.world.insert(radius, Collider3D::sphere(1.5));
    scene.world.insert(radius, Sensor);
    hierarchy::set_parent(&mut scene.world, radius, ball).expect("a sensor under its body");

    let mut events: Vec<CollisionEvent3D> = Vec::new();
    for _ in 0..(2.0 / common::DT) as usize {
        scene.step();
        events.extend_from_slice(scene.physics.events());
    }

    // It fell through the trigger untouched and landed on the floor.
    assert!((scene.position(ball).y - 0.25).abs() < 0.02);
    assert!(scene.velocity(ball).length() < 0.05);
    let through: Vec<_> = events
        .iter()
        .filter(|e| e.a.min(e.b) == trigger.min(ball) && e.a.max(e.b) == trigger.max(ball))
        .collect();
    assert_eq!(through.len(), 2, "began and ended once: {events:?}");
    assert!(through.iter().all(|e| e.sensor));
    assert_eq!(through[0].touch, Touch::Began);
    assert_eq!(through[1].touch, Touch::Ended);
    // The pickup radius is its own side: it met the trigger and the floor,
    // never its own body.
    assert!(events.iter().all(|e| e.other(radius) != Some(ball)));
    assert!(events
        .iter()
        .any(|e| e.other(radius) == Some(trigger) && e.sensor));
}
