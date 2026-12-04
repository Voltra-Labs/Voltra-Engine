//! Both physics worlds step in the app's one fixed tick, 2D then 3D, and
//! the 3D one only while there is a 3D body.

use fanalor_core::{App, Headless};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Collider2D, Collider3D, RigidBody2D, RigidBody3D, Transform2D, Transform3D};

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn a_2d_and_a_3d_body_both_fall_in_the_same_ticks() {
    // `App::default` has no gravity, as a headless test of anything else wants.
    let mut app = App::default();
    app.gravity = Vec2::new(0.0, -9.81);
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    let flat = app.world.spawn();
    app.world.insert(flat, Transform2D::default());
    app.world.insert(flat, Collider2D::Circle { radius: 0.5 });
    app.world.insert(flat, RigidBody2D::new_dynamic(1.0));
    let solid = app.world.spawn();
    app.world.insert(solid, Transform3D::default());
    app.world.insert(solid, Collider3D::sphere(0.5));
    app.world.insert(solid, RigidBody3D::new_dynamic(1.0));
    let mut headless = Headless::new(app);

    headless.step(60, FRAME);

    // A second of free fall at 9.81 m/s²: ½·g·t² = 4.905 m, give or take
    // the steps' rounding.
    let fell_2d = -headless
        .world()
        .get::<Transform2D>(flat)
        .expect("2D")
        .translation
        .y;
    let fell_3d = -headless
        .world()
        .get::<Transform3D>(solid)
        .expect("3D")
        .translation
        .y;
    assert!((fell_2d - 4.905).abs() < 0.1, "2D fell {fell_2d}");
    assert!((fell_3d - 4.905).abs() < 0.1, "3D fell {fell_3d}");
    assert!(
        (fell_2d - fell_3d).abs() < 1e-3,
        "the same ticks: {fell_2d} and {fell_3d}"
    );
    assert_eq!(headless.physics_3d().steps(), 60, "one 3D step a tick");
}

#[test]
fn a_3d_collider_with_no_body_is_not_stepped() {
    let mut app = App::default();
    let floor = app.world.spawn();
    app.world.insert(floor, Transform3D::default());
    app.world.insert(floor, Collider3D::cuboid(Vec3::ONE));
    let mut headless = Headless::new(app);

    headless.step(10, FRAME);

    assert_eq!(headless.physics_3d().steps(), 0, "the 3D world ran");
    assert_eq!(
        headless.world().get::<Transform3D>(floor),
        Some(&Transform3D::default())
    );
}
