//! A body is a root; what hangs under it that is not physics follows it.

mod common;

use common::Scene;
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{self, HierarchyError};
use fanalor_scene::{Collider3D, RigidBody3D, Transform3D};

#[test]
fn a_bodys_non_physics_child_follows_it() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let body = scene.body(
        Vec3::new(0.0, 3.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene.body_mut(body).angular_velocity = Vec3::new(0.0, 2.0, 0.0);
    let local = Vec3::new(0.0, 1.0, 0.75);
    let child = scene.spawn(Transform3D::from_translation(local));
    hierarchy::set_parent(&mut scene.world, child, body).expect("a model under its body");

    scene.run(1.0);

    let parent = scene.transform(body);
    let expected = parent.translation + parent.rotation * local;
    let drawn = hierarchy::world_transform_3d(&scene.world, child);
    assert!(
        (drawn.translation - expected).length() < 1e-4,
        "{:?} drawn, {expected:?} expected",
        drawn.translation
    );
    assert!(drawn.rotation.angle_between(parent.rotation) < 1e-4);
    assert!(
        parent.translation.y < 1.0,
        "the body fell, carrying the child"
    );
}

#[test]
fn a_body_is_refused_as_a_child() {
    let mut scene = Scene::new();
    let parent = scene.spawn(Transform3D::default());
    let body = scene.spawn(Transform3D::default());
    scene.world.insert(body, RigidBody3D::new_dynamic(1.0));
    let collider = scene.spawn(Transform3D::default());
    scene.world.insert(collider, Collider3D::sphere(1.0));

    assert_eq!(
        hierarchy::set_parent(&mut scene.world, body, parent),
        Err(HierarchyError::PhysicsBody)
    );
    assert_eq!(
        hierarchy::set_parent(&mut scene.world, collider, parent),
        Err(HierarchyError::PhysicsBody),
        "a collider under a body is a compound, and those are 149's"
    );
    assert!(scene.world.get::<fanalor_scene::Parent>(body).is_none());
    // Nothing moved for being refused: 0 of 2 parents written.
    assert_eq!(
        [body, collider]
            .iter()
            .filter(|&&entity| scene.world.get::<fanalor_scene::Parent>(entity).is_some())
            .count(),
        0
    );
}
