//! A box dropped on a plane comes to rest on it.

mod common;

use common::Scene;
use fanalor_render::glam::Vec3;
use fanalor_scene::Collider3D;

#[test]
fn a_box_comes_to_rest_on_a_plane_within_two_seconds() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let crate_ = scene.body(
        Vec3::new(0.0, 0.75, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );

    scene.run(2.0);

    let speed = scene.velocity(crate_).length();
    assert!(speed < 0.001, "still moving at {speed} m/s after 2 s");
    let height = scene.position(crate_).y;
    assert!(
        (height - 0.5).abs() < 0.01,
        "resting at y = {height}, its half height is 0.5"
    );
}

#[test]
fn a_tilted_box_lands_on_a_face_and_rests() {
    let mut scene = Scene::new();
    scene.floor(10.0);
    let crate_ = scene.body(
        Vec3::new(0.0, 1.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene
        .world
        .get_mut::<fanalor_scene::Transform3D>(crate_)
        .expect("placed")
        .rotation =
        fanalor_render::glam::Quat::from_euler(fanalor_render::glam::EulerRot::XYZ, 0.3, 0.2, 0.1);

    scene.run(3.0);

    let speed = scene.velocity(crate_).length();
    assert!(speed < 0.001, "still moving at {speed} m/s");
    let height = scene.position(crate_).y;
    assert!((height - 0.5).abs() < 0.01, "resting at y = {height}");
}
