//! A `Collider3D` turned into `parry3d` geometry, its scale applied.
//!
//! The one place the scene's shape meets parry's: every size is scaled
//! here, every refusal is decided here, and the result is what the broad
//! phase bounds, the narrow phase collides and the mass is read from.

use fanalor_assets::{MeshPath, Meshes};
use fanalor_render::glam::Vec3;
use fanalor_scene::{ColliderShape3D, Transform3D};
use parry3d::shape::{SharedShape, TriMeshFlags};

/// The smallest size a shape may have along any axis, in metres: below it
/// the shape is a point or a sheet, which collides as nothing or as
/// noise. A zero scale is the usual way to get one.
pub const MIN_SIZE: f32 = 1e-4;

/// Why a collider has no geometry, said once in the log by whoever asked.
#[derive(Debug, Clone, PartialEq)]
pub enum ShapeError {
    /// A size, a scale or a point that is not a finite number.
    NotFinite,
    /// A size at or under [`MIN_SIZE`] once scaled.
    Degenerate,
    /// A convex hull of points that enclose no volume.
    FlatHull,
    /// A mesh that names a file: a model's primitive, which the physics
    /// does not read as a collider yet.
    MeshFile(String),
    /// A mesh whose triangles parry would not take.
    BadMesh(String),
}

impl std::fmt::Display for ShapeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFinite => write!(f, "a size, scale or point is not a finite number"),
            Self::Degenerate => write!(f, "it is thinner than {MIN_SIZE} m once scaled"),
            Self::FlatHull => write!(
                f,
                "its hull points enclose no volume (four not on one plane are needed)"
            ),
            Self::MeshFile(path) => write!(
                f,
                "mesh {path} cannot be a collider: a model's mesh is not read by the physics yet"
            ),
            Self::BadMesh(why) => write!(f, "its mesh is not a usable triangle mesh: {why}"),
        }
    }
}

/// The geometry of `shape` under `scale`, centred on its own origin; the
/// collider's offset is the caller's to apply to the pose.
///
/// A negative scale mirrors, and a shape's size is a magnitude, so the
/// absolute value is used: a mirrored crate collides like the crate.
pub fn build(
    shape: &ColliderShape3D,
    scale: Vec3,
    meshes: &Meshes,
) -> Result<SharedShape, ShapeError> {
    if !scale.is_finite() {
        return Err(ShapeError::NotFinite);
    }
    let scale = scale.abs();
    match shape {
        ColliderShape3D::Sphere { radius } => {
            let radius = sized(radius * scale.max_element())?;
            Ok(SharedShape::ball(radius))
        }
        ColliderShape3D::Box { half_extents } => {
            let half = *half_extents * scale;
            if !half.is_finite() {
                return Err(ShapeError::NotFinite);
            }
            if half.min_element() <= MIN_SIZE {
                return Err(ShapeError::Degenerate);
            }
            Ok(SharedShape::cuboid(half.x, half.y, half.z))
        }
        ColliderShape3D::Capsule {
            half_height,
            radius,
        } => {
            let radius = sized(radius * scale.x.max(scale.z))?;
            let half_height = sized(half_height * scale.y)?;
            // The segment between the caps' centres; none once the capsule
            // is no taller than it is wide, which is then a ball.
            let segment = (half_height - radius).max(0.0);
            if segment <= radius * 1e-4 {
                return Ok(SharedShape::ball(radius));
            }
            Ok(SharedShape::capsule_y(segment, radius))
        }
        ColliderShape3D::Cylinder {
            half_height,
            radius,
        } => {
            let radius = sized(radius * scale.x.max(scale.z))?;
            let half_height = sized(half_height * scale.y)?;
            Ok(SharedShape::cylinder(half_height, radius))
        }
        ColliderShape3D::ConvexHull { points } => {
            let scaled: Vec<Vec3> = points.iter().map(|point| *point * scale).collect();
            if scaled.iter().any(|point| !point.is_finite()) {
                return Err(ShapeError::NotFinite);
            }
            let shape = SharedShape::convex_hull(&scaled).ok_or(ShapeError::FlatHull)?;
            // parry builds a "hull" of coplanar points without complaint;
            // a hull with no volume has no inside to push anything out of.
            let aabb = shape.compute_local_aabb();
            if (aabb.maxs - aabb.mins).min_element() <= MIN_SIZE {
                return Err(ShapeError::FlatHull);
            }
            Ok(shape)
        }
        ColliderShape3D::Mesh { mesh } => mesh_shape(mesh, scale, meshes),
    }
}

/// `size` if it is a usable length.
fn sized(size: f32) -> Result<f32, ShapeError> {
    if !size.is_finite() {
        Err(ShapeError::NotFinite)
    } else if size <= MIN_SIZE {
        Err(ShapeError::Degenerate)
    } else {
        Ok(size)
    }
}

/// A mesh's triangles, scaled, as a parry triangle mesh that knows its
/// internal edges.
///
/// `FIX_INTERNAL_EDGES` is the flag the "seam" test is about: without it a
/// box sliding from one triangle onto the next can meet the shared edge as
/// if it were a step, and stop dead or hop. With it parry bends each
/// contact normal into the cone its neighbouring faces allow.
fn mesh_shape(path: &MeshPath, scale: Vec3, meshes: &Meshes) -> Result<SharedShape, ShapeError> {
    let data = match path {
        MeshPath::Builtin(mesh) => meshes
            .data(meshes.builtin(*mesh))
            .ok_or_else(|| ShapeError::BadMesh("the built-in mesh is not in the store".into()))?,
        MeshPath::File(file) => return Err(ShapeError::MeshFile(file.as_str().to_owned())),
    };
    let vertices: Vec<Vec3> = data
        .vertices
        .iter()
        .map(|vertex| Vec3::from(vertex.position) * scale)
        .collect();
    if vertices.iter().any(|vertex| !vertex.is_finite()) {
        return Err(ShapeError::NotFinite);
    }
    let triangles: Vec<[u32; 3]> = data
        .indices
        .chunks_exact(3)
        .map(|triangle| [triangle[0], triangle[1], triangle[2]])
        .filter(|triangle| {
            triangle
                .iter()
                .all(|&index| (index as usize) < vertices.len())
        })
        .collect();
    if triangles.is_empty() {
        return Err(ShapeError::BadMesh("it has no triangle".into()));
    }
    SharedShape::trimesh_with_flags(vertices, triangles, TriMeshFlags::FIX_INTERNAL_EDGES)
        .map_err(|error| ShapeError::BadMesh(error.to_string()))
}

/// Where a collider's shape sits in the world: the entity's pose, moved by
/// the offset in the entity's (scaled, turned) space.
pub fn pose(transform: &Transform3D, offset: Vec3) -> parry3d::math::Pose {
    let centre = transform.translation + transform.rotation * (offset * transform.scale);
    parry3d::math::Pose::from_parts(centre, transform.rotation)
}

#[cfg(test)]
mod tests {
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
    fn a_mesh_file_is_refused_until_one_can_be_read() {
        let mesh = ColliderShape3D::Mesh {
            mesh: MeshPath::File(fanalor_assets::AssetPath::new("level.glb").expect("a path")),
        };

        assert!(matches!(
            built(mesh, Vec3::ONE),
            Err(ShapeError::MeshFile(_))
        ));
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
}
