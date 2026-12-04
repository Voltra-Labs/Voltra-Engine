//! A ball dropped on a floor bounces to `e²` of the height it fell.

mod common;

use common::Scene;
use fanalor_render::glam::Vec3;
use fanalor_scene::Collider3D;

const RADIUS: f32 = 0.25;
const DROP: f32 = 2.0;

/// The highest the ball's bottom gets after its first bounce, dropped from
/// `DROP` with both surfaces at `restitution`.
fn bounce_height(restitution: f32) -> f32 {
    let mut scene = Scene::new();
    let floor = scene.floor(10.0);
    let ball = scene.body(
        Vec3::new(0.0, DROP + RADIUS, 0.0),
        Collider3D::sphere(RADIUS),
        1.0,
    );
    scene.surface(floor, 0.6, restitution);
    scene.surface(ball, 0.6, restitution);

    let mut bounced = false;
    let mut apex: f32 = 0.0;
    for _ in 0..(4.0 / common::DT) as usize {
        scene.step();
        let velocity = scene.velocity(ball).y;
        if !bounced {
            bounced = velocity > 0.0;
            continue;
        }
        apex = apex.max(scene.position(ball).y - RADIUS);
        if velocity < 0.0 {
            break;
        }
    }
    apex
}

#[test]
fn a_half_bouncy_ball_rises_to_a_quarter_of_its_drop() {
    let expected = 0.5f32 * 0.5 * DROP;

    let height = bounce_height(0.5);

    let error = (height - expected).abs() / expected;
    assert!(error < 0.05, "rose {height} m, expected {expected} (±5 %)");
}

#[test]
fn a_very_bouncy_ball_rises_to_e_squared_of_its_drop() {
    let expected = 0.8f32 * 0.8 * DROP;

    let height = bounce_height(0.8);

    let error = (height - expected).abs() / expected;
    assert!(error < 0.05, "rose {height} m, expected {expected} (±5 %)");
}

#[test]
fn a_dead_ball_does_not_bounce() {
    let height = bounce_height(0.0);

    assert!(height < 0.01, "rose {height} m with no restitution");
}
