use super::*;

fn built(shape: ColliderShape3D, scale: Vec3) -> Result<SharedShape, ShapeError> {
    build(&shape, scale, &Meshes::new())
}

#[test]
fn a_box_takes_the_scale_on_each_axis() {
    let shape = built(
        ColliderShape3D::Box {
            half_extents: Vec3::splat(0.5),
        },
        Vec3::new(2.0, -4.0, 1.0),
    )
    .expect("a box");

    let aabb = shape.compute_local_aabb();
    assert!(
        (aabb.maxs - Vec3::new(1.0, 2.0, 0.5)).length() < 1e-6,
        "{aabb:?}"
    );
}

#[test]
fn a_zero_scale_or_a_nan_is_refused_with_the_reason() {
    let sphere = ColliderShape3D::Sphere { radius: 1.0 };

    assert_eq!(
        built(sphere.clone(), Vec3::ZERO).err(),
        Some(ShapeError::Degenerate)
    );
    assert_eq!(built(sphere, Vec3::NAN).err(), Some(ShapeError::NotFinite));
}

#[test]
fn a_flat_hull_is_refused() {
    let flat = ColliderShape3D::ConvexHull {
        points: vec![Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::new(1.0, 0.0, 1.0)],
    };

    assert_eq!(built(flat, Vec3::ONE).err(), Some(ShapeError::FlatHull));
}

#[test]
fn a_short_capsule_is_a_ball() {
    let shape = built(
        ColliderShape3D::Capsule {
            half_height: 0.5,
            radius: 0.5,
        },
        Vec3::ONE,
    )
    .expect("a ball");

    assert!(shape.as_ball().is_some());
}

#[test]
fn a_model_mesh_is_refused_until_loaded_and_read_once_it_is() {
    let path = AssetPath::new("models/rock.glb#Mesh0/Primitive0").expect("a path");
    let mut meshes = Meshes::new();
    let hull = ColliderShape3D::Mesh {
        mesh: MeshPath::File(path.clone()),
        convex: true,
    };
    let triangles = ColliderShape3D::Mesh {
        mesh: MeshPath::File(path.clone()),
        convex: false,
    };

    assert_eq!(
        build(&hull, Vec3::ONE, &meshes).err(),
        Some(ShapeError::NotLoaded(path.clone()))
    );
    meshes
        .insert_file(&path, fanalor_assets::BuiltinMesh::Cube.generate())
        .expect("drawable");
    let hull = build(&hull, Vec3::splat(2.0), &meshes).expect("a hull");
    let mesh = build(&triangles, Vec3::ONE, &meshes).expect("a mesh");

    assert!(hull.as_convex_polyhedron().is_some());
    // The unit cube's hull, scaled twice: two metres a side.
    let aabb = hull.compute_local_aabb();
    assert!(
        ((aabb.maxs - aabb.mins) - Vec3::splat(2.0)).length() < 1e-5,
        "{aabb:?}"
    );
    assert!(mesh.as_trimesh().is_some());
}

#[test]
fn the_offset_turns_and_scales_with_the_entity() {
    let transform = Transform3D {
        translation: Vec3::new(1.0, 0.0, 0.0),
        rotation: fanalor_render::glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        scale: Vec3::splat(2.0),
    };

    let placed = pose(&transform, Vec3::X);

    // +x turned a quarter about y is −z, twice as far.
    assert!((placed.translation - Vec3::new(1.0, 0.0, -2.0)).length() < 1e-5);
}
