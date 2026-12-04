//! A hull sliding across the seam between two triangles of a mesh floor
//! does not catch on the shared edge.
//!
//! The built-in plane is two triangles meeting along a diagonal. Without
//! parry's internal-edge fix, the edge between them is reported as a
//! corner a box can hit: a slide across it stops dead or hops. With it, the
//! slide crosses flat.

mod common;

use common::{Scene, DT};
use fanalor_assets::{BuiltinMesh, MeshPath};
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, ColliderShape3D, Transform3D};

#[test]
fn a_hull_slides_across_a_mesh_seam_without_snagging() {
    let mut scene = Scene::new();
    // A 40 m square of two triangles; its seam runs corner to corner
    // through the origin.
    let floor = scene.spawn(Transform3D {
        scale: Vec3::new(40.0, 1.0, 40.0),
        ..Transform3D::from_translation(Vec3::ZERO)
    });
    scene.world.insert(
        floor,
        Collider3D::new(ColliderShape3D::Mesh {
            mesh: MeshPath::Builtin(BuiltinMesh::Plane),
        }),
    );
    let corners: Vec<Vec3> = [-0.4f32, 0.4]
        .iter()
        .flat_map(|&x| [-0.25f32, 0.25].map(move |y| (x, y)))
        .flat_map(|(x, y)| [-0.4f32, 0.4].map(move |z| Vec3::new(x, y, z)))
        .collect();
    let hull = scene.body(
        Vec3::new(-4.0, 0.25, 0.3),
        Collider3D::new(ColliderShape3D::ConvexHull { points: corners }),
        1.0,
    );
    // Frictionless, so the slide keeps its speed across the whole floor and
    // the only thing that could change its course is the edge.
    scene.surface(floor, 0.0, 0.0);
    scene.surface(hull, 0.0, 0.0);
    scene.run(0.5);
    scene.body_mut(hull).velocity = Vec3::new(4.0, 0.0, 0.0);

    let mut worst: f32 = 0.0;
    let mut crossed = false;
    for _ in 0..(2.0 / DT) as usize {
        scene.step();
        let at = scene.position(hull);
        // Within a hull's width of the diagonal x = −z.
        if (at.x + at.z).abs() < 1.0 {
            worst = worst.max(scene.velocity(hull).y.abs());
        }
        crossed |= at.x + at.z > 1.0;
    }

    assert!(crossed, "the hull never reached the far triangle");
    assert!(
        worst < 0.01,
        "vertical speed {worst} m/s at the seam: it caught on the edge"
    );
    let speed = scene.velocity(hull).x;
    assert!(speed > 3.9, "slowed to {speed} m/s on a frictionless floor");
}
