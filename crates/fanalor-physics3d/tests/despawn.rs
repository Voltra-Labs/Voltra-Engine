//! A body or a collider despawned while the simulation runs takes its
//! state with it.

mod common;

use common::Scene;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, RigidBody3D};

#[test]
fn a_body_despawned_between_steps_is_forgotten_and_the_rest_go_on() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let gone = scene.body(
        Vec3::new(0.0, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    let stays = scene.body(
        Vec3::new(3.0, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene.run(0.5);
    let before = scene.physics.cached_points();
    assert!(before >= 8, "two boxes resting: {before} points warm");

    scene.world.despawn(gone);
    scene.step();

    let after = scene.physics.cached_points();
    assert!(after <= before - 4, "{before} points before, {after} after");
    assert_eq!(scene.physics.kept_pairs(), 1, "only the box that stays");
    assert!(scene
        .physics
        .contacts()
        .iter()
        .all(|c| c.a != gone && c.b != gone));
    scene.run(0.5);
    assert!((scene.position(stays).y - 0.5).abs() < 0.01);
}

#[test]
fn a_collider_removed_or_a_body_left_without_one_steps_on() {
    let mut scene = Scene::new();
    let floor = scene.floor(10.0);
    let ball = scene.body(Vec3::new(0.0, 0.25, 0.0), Collider3D::sphere(0.25), 1.0);
    scene.run(0.25);

    // The floor's collider goes: the ball falls through where it was.
    scene.world.remove::<Collider3D>(floor);
    scene.run(0.5);
    assert!(scene.position(ball).y < -0.5, "nothing holds the ball up");
    assert_eq!(scene.physics.kept_pairs(), 0);

    // The ball's own collider goes: it is a point mass and still falls.
    scene.world.remove::<Collider3D>(ball);
    let y = scene.position(ball).y;
    scene.run(0.25);
    assert!(scene.position(ball).y < y - 0.1);

    // And the body goes, leaving nothing to step: 0 bodies, no panic.
    scene.world.remove::<RigidBody3D>(ball);
    scene.step();
    assert_eq!(scene.physics.contacts().len(), 0);
}
