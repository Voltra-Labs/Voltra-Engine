//! The threads change nothing: a big step's sweep, narrow phase and
//! prepare give the same pairs, contacts and constraints, in the same
//! order, spread over a pool as on one thread.

mod common;

use common::Scene;
use fanalor_jobs::JobPool;
use fanalor_physics3d::body::SolverBodies;
use fanalor_physics3d::broad::{self, PARALLEL_COLLIDERS};
use fanalor_physics3d::cache::ImpulseCache;
use fanalor_physics3d::colliders::ShapeCache;
use fanalor_physics3d::constraint::prepare;
use fanalor_physics3d::narrow::{Narrow, PARALLEL_PAIRS};
use fanalor_physics3d::sleep::Sleep;
use fanalor_physics3d::SolverParams;
use fanalor_render::glam::Vec3;
use fanalor_scene::Collider3D;

/// A settled heap of boxes and balls: well past every threshold.
fn heap() -> Scene {
    let mut scene = Scene::new();
    scene.floor(20.0);
    let mut count = 0;
    for y in 0..4 {
        for x in 0..10 {
            for z in 0..10 {
                let at = Vec3::new(x as f32 * 1.05, 0.55 + y as f32 * 1.05, z as f32 * 1.05);
                let collider = if count % 3 == 0 {
                    Collider3D::sphere(0.5)
                } else {
                    Collider3D::cuboid(Vec3::splat(0.5))
                };
                scene.body(at, collider, 1.0);
                count += 1;
            }
        }
    }
    scene.run(1.0);
    scene
}

#[test]
fn a_big_step_comes_out_the_same_on_one_thread_and_on_many() {
    let scene = heap();
    let pool = JobPool::new(3);
    let params = SolverParams::default();
    let margin = params.margin();

    let placed = ShapeCache::default().place(&scene.world, &scene.meshes, margin);
    assert!(placed.len() >= PARALLEL_COLLIDERS);
    let alone = broad::sweep(&placed, None);
    let spread = broad::sweep(&placed, Some(&pool));
    assert_eq!(alone, spread, "the sweep's pairs");
    assert!(alone.pairs.len() >= PARALLEL_PAIRS);

    let contacts = Narrow::default().collide(&placed, &alone.pairs, margin, None);
    let threaded = Narrow::default().collide(&placed, &alone.pairs, margin, Some(&pool));
    assert_eq!(contacts, threaded, "the narrow phase's contacts");

    let bodies = SolverBodies::gather(
        &scene.world,
        &placed,
        &Sleep::default(),
        &mut Default::default(),
    );
    let contacts = contacts.contacts;
    let softness = params.softness(params.sub_step(common::DT));
    let cache = ImpulseCache::default();
    let (mut one, mut many) = (Vec::new(), Vec::new());
    prepare(&mut one, &contacts, &bodies, softness, &cache, true, None);
    prepare(
        &mut many,
        &contacts,
        &bodies,
        softness,
        &cache,
        true,
        Some(&pool),
    );
    assert_eq!(one, many, "prepare's constraints");
    assert!(!one.is_empty());
}
