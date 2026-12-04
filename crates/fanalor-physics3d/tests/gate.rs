//! Stage 148's gate (ARCHITECTURE, "Physics: `parry3d` geometry, our
//! dynamics"): at 60 Hz with the default `SolverParams`, a ten-box stack
//! keeps its top box within 1 cm and 1° of where it settled after 10 s,
//! and a thousand-body pile steps in under 4 ms median.
//!
//! The drift holds in any build. The time is a release number on the CI
//! runner, so its test is ignored by default and run as
//! `cargo test --release -p fanalor-physics3d --test gate -- --ignored`;
//! `cargo xtask bench` times the same pile in its `physics3d` suite.
//! `RUST_LOG=info` with `--nocapture` prints what was measured.

mod common;

use std::time::Instant;

use common::Scene;
use fanalor_render::glam::Vec3;
use fanalor_scene::Collider3D;

fn logged() {
    let _ = env_logger::builder().is_test(true).try_init();
}

#[test]
fn a_ten_box_stack_keeps_its_top_within_a_centimetre_and_a_degree() {
    logged();
    let mut scene = Scene::new();
    scene.floor(10.0);
    let boxes: Vec<_> = (0..10)
        .map(|level| {
            scene.body(
                Vec3::new(0.0, 0.5 + level as f32, 0.0),
                Collider3D::cuboid(Vec3::splat(0.5)),
                1.0,
            )
        })
        .collect();
    let top = *boxes.last().expect("ten boxes");
    scene.run(1.0);
    let settled = scene.transform(top);

    scene.run(10.0);

    let now = scene.transform(top);
    let drift = (now.translation - settled.translation).length();
    let turn = now.rotation.angle_between(settled.rotation).to_degrees();
    log::info!(
        "ten-box stack: top drifted {:.3} cm and {:.3}° in 10 s (settled at y = {:.4})",
        drift * 100.0,
        turn,
        settled.translation.y
    );
    assert!(drift < 0.01, "the top box drifted {drift} m");
    assert!(turn < 1.0, "the top box turned {turn}°");
    assert!(
        (settled.translation.y - 9.5).abs() < 0.05,
        "the stack sank to {}",
        settled.translation.y
    );
}

#[test]
#[ignore = "a release timing: run with --release -- --ignored"]
fn a_thousand_body_pile_steps_in_under_four_milliseconds_median() {
    logged();
    let mut scene = Scene::new();
    scene.floor(30.0);
    let mut count = 0;
    for y in 0..10 {
        for x in 0..10 {
            for z in 0..10 {
                let at = Vec3::new(
                    (x as f32 - 4.5) * 1.1 + 0.05 * (y % 2) as f32,
                    0.6 + y as f32 * 1.1,
                    (z as f32 - 4.5) * 1.1,
                );
                let collider = if count % 4 == 3 {
                    Collider3D::sphere(0.5)
                } else {
                    Collider3D::cuboid(Vec3::splat(0.5))
                };
                scene.body(at, collider, 1.0);
                count += 1;
            }
        }
    }

    let mut times: Vec<f64> = (0..600)
        .map(|_| {
            let start = Instant::now();
            scene.step();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let median = times[times.len() / 2];
    let worst = times[times.len() - 1];
    let contacts = scene.physics.contacts().len();
    log::info!(
        "1000-body pile: {median:.3} ms median per step over 10 s, worst {worst:.3} ms, \
         {contacts} contacts at the end"
    );
    assert!(median < 4.0, "{median} ms median per step");
}
