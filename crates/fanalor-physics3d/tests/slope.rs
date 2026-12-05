//! Down a slope at the speed friction allows.
//!
//! On an incline at θ a solid ball that grips rolls with acceleration
//! `(5/7)·g·sin θ` — a seventh of the pull goes into spin — provided the
//! friction can supply it, `μ ≥ (2/7)·tan θ`. Below that it slips, and
//! slides at `g·(sin θ − μ·cos θ)`. Both are what a solver with correct
//! inertia and a Coulomb friction cone gives.

mod common;

use common::{Scene, GRAVITY};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{Collider3D, Transform3D};

const ANGLE: f32 = 0.35; // about 20°
const SECONDS: f32 = 1.5;

/// A long slope down towards +x, a ball of radius 0.5 resting on it, the
/// pair's friction `mu`. Returns the ball's speed after `SECONDS`.
fn speed_down_slope(mu: f32) -> f32 {
    let mut scene = Scene::new();
    let tilt = Quat::from_rotation_z(-ANGLE);
    let slope = scene.spawn(Transform3D {
        rotation: tilt,
        ..Transform3D::from_translation(Vec3::ZERO)
    });
    scene
        .world
        .insert(slope, Collider3D::cuboid(Vec3::new(40.0, 0.5, 5.0)));
    // On the slope's top face, near its upper end.
    let up = tilt * Vec3::Y;
    let along = tilt * Vec3::NEG_X;
    let ball = scene.body(up * 1.0 + along * 20.0, Collider3D::sphere(0.5), 1.0);
    scene.surface(slope, mu, 0.0);
    scene.surface(ball, mu, 0.0);
    // Timed from rest at the spawn, with no settling run first: the ball
    // starts touching the face, so the only slack is float rounding, which
    // the speculative contact closes in the first step.
    scene.run(SECONDS);
    scene.velocity(ball).length()
}

#[test]
fn a_ball_that_grips_rolls_at_five_sevenths_of_the_pull() {
    let mu = 1.0; // well over (2/7)·tan θ ≈ 0.10
    let expected = 5.0 / 7.0 * GRAVITY.length() * ANGLE.sin() * SECONDS;

    let speed = speed_down_slope(mu);

    let error = (speed - expected).abs() / expected;
    assert!(
        error < 0.05,
        "rolled at {speed} m/s, expected {expected} (±5 %)"
    );
}

#[test]
fn a_ball_on_a_slippery_slope_slides_at_what_friction_leaves() {
    let mu = 0.05; // under (2/7)·tan θ: it slips
    let g = GRAVITY.length();
    let expected = g * (ANGLE.sin() - mu * ANGLE.cos()) * SECONDS;

    let speed = speed_down_slope(mu);

    let error = (speed - expected).abs() / expected;
    assert!(
        error < 0.05,
        "slid at {speed} m/s, expected {expected} (±5 %)"
    );
}
