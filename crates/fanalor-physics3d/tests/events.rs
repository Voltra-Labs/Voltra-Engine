//! Acceptance 6 of stage 149: collision events, once per begin and end.
//!
//! A compound of three boxes lands on a floor: one `Began` between the
//! body and the floor, however many colliders and points touch, none while
//! it rests — awake or asleep — and one `Ended` when it is lifted off.

mod common;

use common::Scene;
use fanalor_physics3d::CollisionEvent3D;
use fanalor_render::glam::Vec3;
use fanalor_scene::{hierarchy, Collider3D, Touch, Transform3D};

#[test]
fn acceptance_6_a_compound_landing_begins_once_rests_silently_and_ends_once() {
    let mut scene = Scene::new();
    let floor = scene.floor(10.0);
    let body = scene.body(
        Vec3::new(0.0, 2.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        3.0,
    );
    for x in [-1.0, 1.0] {
        let part = scene.spawn(Transform3D::from_translation(Vec3::new(x, 0.0, 0.0)));
        scene
            .world
            .insert(part, Collider3D::cuboid(Vec3::splat(0.5)));
        hierarchy::set_parent(&mut scene.world, part, body).expect("a part under its body");
    }

    let mut events: Vec<CollisionEvent3D> = Vec::new();
    for _ in 0..(3.0 / common::DT) as usize {
        scene.step();
        events.extend_from_slice(scene.physics.events());
    }
    let spin = scene
        .world
        .get::<fanalor_scene::RigidBody3D>(body)
        .map(|b| (b.velocity, b.angular_velocity));
    assert!(
        scene.physics.is_asleep(body),
        "settled and asleep: {spin:?} {events:?}"
    );
    assert_eq!(
        events,
        vec![CollisionEvent3D {
            a: floor.min(body),
            b: floor.max(body),
            touch: Touch::Began,
            sensor: false,
        }],
        "one begin for the body, not one per collider or point"
    );
    assert!(scene.physics.touching().contains(body, floor));

    // Thrown up and away: one end.
    scene.body_mut(body).velocity = Vec3::new(0.0, 6.0, 0.0);
    events.clear();
    for _ in 0..20 {
        scene.step();
        events.extend_from_slice(scene.physics.events());
    }
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].touch, Touch::Ended);
    assert_eq!(events[0].other(floor), Some(body));
    assert!(scene.physics.touching().is_empty());
}

#[test]
fn a_despawned_body_ends_what_it_touched_and_a_reset_says_nothing() {
    let mut scene = Scene::new();
    let floor = scene.floor(10.0);
    let ball = scene.body(Vec3::new(0.0, 0.25, 0.0), Collider3D::sphere(0.25), 1.0);
    scene.run(0.5);
    assert!(scene.physics.touching().contains(ball, floor));

    scene.world.despawn(ball);
    scene.step();
    assert_eq!(scene.physics.events().len(), 1);
    assert_eq!(scene.physics.events()[0].touch, Touch::Ended);

    let other = scene.body(Vec3::new(0.0, 0.25, 0.0), Collider3D::sphere(0.25), 1.0);
    scene.run(0.5);
    assert!(scene.physics.touching().contains(other, floor));
    scene.physics.reset();
    assert!(scene.physics.touching().is_empty());
    assert!(scene.physics.events().is_empty());
}
