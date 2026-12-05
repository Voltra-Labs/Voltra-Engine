//! A hull sliding across the seam between two triangles of a mesh floor
//! does not catch on the shared edge.
//!
//! The built-in plane is two triangles meeting along a diagonal. Without
//! parry's internal-edge fix, the edge between them is reported as a
//! corner a box can hit: a slide across it stops dead or hops. With it, the
//! slide crosses flat. The negative control shows the edge is really met:
//! the same box against the same two triangles built without the fix gets
//! a sideways normal from the seam.

mod common;

use std::f32::consts::FRAC_PI_4;

use common::{Scene, DT};
use fanalor_assets::{BuiltinMesh, MeshPath};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{Collider3D, ColliderShape3D, Transform3D};
use parry3d::math::Pose;
use parry3d::query::{
    ContactManifold, ContactManifoldsWorkspace, DefaultQueryDispatcher, PersistentQueryDispatcher,
};
use parry3d::shape::{SharedShape, TriMeshFlags};

/// The hull's half extents.
const HALF: Vec3 = Vec3::new(0.4, 0.25, 0.4);

/// Turned a quarter of a right angle, so a face of the hull lies along the
/// seam as it crosses — the way an edge is met, rather than corner first.
fn turn() -> Quat {
    Quat::from_rotation_y(FRAC_PI_4)
}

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
            convex: false,
        }),
    );
    let corners: Vec<Vec3> = [-1.0f32, 1.0]
        .iter()
        .flat_map(|&x| [-1.0f32, 1.0].map(move |y| (x, y)))
        .flat_map(|(x, y)| [-1.0f32, 1.0].map(move |z| turn() * (Vec3::new(x, y, z) * HALF)))
        .collect();
    let hull = scene.body(
        Vec3::new(-4.0, HALF.y, 0.3),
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

/// Two triangles, a 40 m square, seam along x = −z: the built-in plane's
/// layout, built here with or without the fix.
fn square(flags: TriMeshFlags) -> SharedShape {
    let vertices = vec![
        Vec3::new(-20.0, 0.0, -20.0),
        Vec3::new(20.0, 0.0, -20.0),
        Vec3::new(20.0, 0.0, 20.0),
        Vec3::new(-20.0, 0.0, 20.0),
    ];
    SharedShape::trimesh_with_flags(vertices, vec![[0, 2, 1], [0, 3, 2]], flags)
        .expect("two triangles make a mesh")
}

/// How far from straight up the most tilted normal is, for the hull
/// resting 2 cm into the floor `across` m along the x axis — `across` near
/// its half-diagonal leaves only its edge over the far triangle.
fn worst_tilt(floor: &SharedShape, across: f32) -> f32 {
    let hull = SharedShape::cuboid(HALF.x, HALF.y, HALF.z);
    let at = Pose::from_parts(Vec3::new(across, HALF.y - 0.02, 0.0), turn());
    let mut manifolds: Vec<ContactManifold<(), ()>> = Vec::new();
    let mut workspace: Option<ContactManifoldsWorkspace> = None;
    DefaultQueryDispatcher
        .contact_manifolds(&at, &**floor, &*hull, 0.02, &mut manifolds, &mut workspace)
        .expect("parry has a manifold for a mesh and a box");
    manifolds
        .iter()
        .filter(|manifold| !manifold.points.is_empty())
        .map(|manifold| 1.0 - manifold.local_n1.y.abs())
        .fold(0.0, f32::max)
}

#[test]
fn without_the_fix_the_seam_is_met_as_an_edge() {
    let plain = square(TriMeshFlags::empty());
    let fixed = square(TriMeshFlags::FIX_INTERNAL_EDGES);
    for across in [-0.55, 0.55] {
        let caught = worst_tilt(&plain, across);
        assert!(
            caught > 0.5,
            "without the fix, at {across} m, the normal tilted only {caught}: the control met no edge"
        );
        let flat = worst_tilt(&fixed, across);
        assert!(
            flat < 1e-3,
            "with the fix, at {across} m, the normal tilted {flat}"
        );
    }
}
