//! The 3D light lists: 128 point and spot lights among 2 000 mesh
//! instances, the view's lights gathered and each instance given its eight
//! most important — the per-object list's cost, lights × visible meshes —
//! alone and across the frame's job pool.

use fanalor_assets::{BuiltinMesh, Meshes};
use fanalor_ecs::World;
use fanalor_jobs::JobPool;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::View3D;
use fanalor_scene::{
    lighting3d, DrawList3D, MeshInstance3D, PointLight3D, SceneId, SpotLight3D, Transform3D,
};

use super::Bench;
use crate::harness::{iter, measure, Config};

const INSTANCES: usize = 2_000;
const LIGHTS: usize = 128;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("lights3d/pick/128x2k", 30.0, |config| pick(config, None)),
        Bench::new("lights3d/pick-jobs/128x2k", 30.0, |config| {
            let jobs = JobPool::with_available_parallelism();
            pick(config, Some(&jobs))
        }),
    ]
}

/// A 50 × 40 field of meshes in front of a camera, every one in view, and
/// 128 lights over it — one spot in four — each reaching 6 m, so each mesh
/// is reached by a dozen or so and most by more than eight.
fn field() -> (World, fanalor_ecs::Entity) {
    let mut world = World::new();
    let camera = world.spawn();
    world.insert(camera, SceneId::new());
    let side = 50;
    for i in 0..INSTANCES {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(
            entity,
            Transform3D::from_translation(Vec3::new(x - side as f32 * 0.5, 0.0, -z - 4.0))
                .with_rotation(Quat::from_rotation_y(i as f32 * 0.37)),
        );
        let mesh = BuiltinMesh::ALL[i % BuiltinMesh::ALL.len()];
        world.insert(entity, MeshInstance3D::new(mesh));
    }
    for i in 0..LIGHTS {
        let (x, z) = ((i % 16) as f32, (i / 16) as f32);
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        let at = Vec3::new(x * 3.2 - 25.0, 1.5, -z * 5.0 - 5.0);
        if i % 4 == 0 {
            world.insert(
                entity,
                Transform3D::from_translation(at)
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            );
            world.insert(
                entity,
                SpotLight3D {
                    range: 6.0,
                    ..SpotLight3D::default()
                },
            );
        } else {
            world.insert(entity, Transform3D::from_translation(at));
            world.insert(
                entity,
                PointLight3D {
                    energy: 0.5 + (i % 5) as f32 * 0.2,
                    range: 6.0,
                    ..PointLight3D::default()
                },
            );
        }
    }
    (world, camera)
}

fn pick(config: &Config, jobs: Option<&JobPool>) -> super::Outcome {
    let (world, camera) = field();
    let mut meshes = Meshes::new();
    let placement =
        Affine3A::from_translation(Vec3::new(0.0, 12.0, 6.0)) * Affine3A::from_rotation_x(-0.6);
    let view = View3D::perspective(placement, 1.2, 16.0 / 9.0, 0.1, None);
    let mut list = DrawList3D::default();
    list.rebuild(&world, &view, &mut meshes, None, jobs);
    let stats = measure(
        config,
        1,
        iter(|| {
            let gathered = lighting3d::gather(&world, camera, &view);
            list.light(&gathered, jobs)
        }),
    );
    debug_assert!(
        list.light(&lighting3d::gather(&world, camera, &view), None)
            .instances
            > 0
    );
    stats.into()
}
