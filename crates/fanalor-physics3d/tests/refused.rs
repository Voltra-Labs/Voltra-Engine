//! What the step will not simulate as it is, and what it does instead:
//!
//! - a body whose velocity is not finite starts from rest, and the stack
//!   it lands on stays finite;
//! - a body whose rotation has no length is left out, its transform never
//!   written;
//! - a body given a parent at run time is left out — its transform is not
//!   its world pose;
//! - a rotation that is merely not unit length is simulated, made unit.

mod common;

use common::Scene;
use fanalor_render::glam::{Quat, Vec3, Vec4};
use fanalor_scene::{Collider3D, Parent, SceneId, Transform3D};

fn finite(scene: &Scene, entity: fanalor_ecs::Entity) -> bool {
    let transform = scene.transform(entity);
    transform.translation.is_finite()
        && transform.rotation.is_finite()
        && scene.velocity(entity).is_finite()
}

#[test]
fn a_body_with_a_nan_velocity_starts_from_rest_and_its_stack_stays_finite() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let stack: Vec<_> = (0..3)
        .map(|level| {
            scene.body(
                Vec3::new(0.0, 0.5 + level as f32, 0.0),
                Collider3D::cuboid(Vec3::splat(0.5)),
                1.0,
            )
        })
        .collect();
    let wild = scene.body(
        Vec3::new(0.0, 3.6, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene.body_mut(wild).velocity = Vec3::new(f32::NAN, 0.0, 0.0);
    scene.body_mut(wild).angular_velocity = Vec3::splat(f32::INFINITY);

    scene.run(2.0);

    for &entity in stack.iter().chain([&wild]) {
        assert!(finite(&scene, entity), "{entity:?} went non-finite");
    }
    // It started from rest and landed on the stack: four boxes high.
    let top = scene.position(wild).y;
    assert!((top - 3.5).abs() < 0.05, "the fourth box rests at {top}");
}

#[test]
fn a_body_with_a_zero_rotation_is_left_out_and_never_written() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let body = scene.body(
        Vec3::new(0.0, 2.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    let broken = Transform3D {
        rotation: Quat::from_vec4(Vec4::ZERO),
        ..scene.transform(body)
    };
    scene.world.insert(body, broken);

    scene.run(0.5);

    assert_eq!(scene.transform(body), broken);
}

#[test]
fn a_body_given_a_parent_at_run_time_is_left_out() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let holder = scene.spawn(Transform3D::from_translation(Vec3::new(5.0, 5.0, 5.0)));
    let body = scene.body(
        Vec3::new(0.0, 2.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene
        .world
        .insert(body, Parent::resolved(SceneId::new(), holder));

    scene.run(0.5);

    assert_eq!(scene.position(body), Vec3::new(0.0, 2.0, 0.0));
}

#[test]
fn a_parented_body_is_refused_with_every_collider_it_has() {
    // A broken file: a dynamic box under a holder. The body is refused, so
    // its colliders are too — the one on its own entity as well as one on
    // a child — rather than the own one standing in as a static obstacle.
    let mut scene = Scene::new();
    scene.floor(10.0);
    let holder = scene.spawn(Transform3D::default());
    let body = scene.body(
        Vec3::new(0.0, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene
        .world
        .insert(body, Parent::resolved(SceneId::new(), holder));
    let ball = scene.body(Vec3::new(0.0, 2.0, 0.0), Collider3D::sphere(0.25), 1.0);

    scene.run(1.5);

    assert!(
        (scene.position(ball).y - 0.25).abs() < 0.02,
        "the ball fell through the refused box onto the floor: y = {}",
        scene.position(ball).y
    );
}

#[test]
fn a_rotation_not_of_unit_length_is_simulated_and_written_back_unit() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let body = scene.body(
        Vec3::new(0.0, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    let long = Transform3D {
        rotation: Quat::from_vec4(Vec4::new(0.0, 0.0, 0.0, 2.0)),
        ..scene.transform(body)
    };
    scene.world.insert(body, long);

    scene.run(0.5);

    let rotation = scene.rotation(body);
    assert!((rotation.length() - 1.0).abs() < 1e-5, "{rotation}");
    assert!((scene.position(body).y - 0.5).abs() < 0.01);
}
