//! The shape an entity occupies in the 3D world.
//!
//! A size and an offset, nothing else: where the shape is and which way it
//! faces come from the entity's `Transform3D`, its scale included. The
//! geometry itself — contacts, inertia, hulls — is `fanalor-physics3d`'s,
//! over `parry3d`; this is what a scene file holds.

use fanalor_assets::MeshPath;
use fanalor_render::glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::{BodyType, RigidBody3D};

/// The kinds of shape a [`Collider3D`] can be, each centred on the
/// collider's offset and upright along the entity's local y.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ColliderShape3D {
    /// A ball. Scales with the transform's largest axis.
    Sphere {
        /// Metres, before the transform's scale.
        radius: f32,
    },
    /// A box, turned with the entity.
    Box {
        /// Half the width, height and depth, before the transform's scale.
        half_extents: Vec3,
    },
    /// A cylinder with hemispherical ends, upright along y: what a
    /// character stands in.
    ///
    /// `half_height` is half the whole height, caps included — the measure
    /// [`Collider2D::Capsule`](crate::Collider2D::Capsule) uses, so a box
    /// swapped for a capsule keeps its feet where they were. Below `radius`
    /// it is a sphere. The radius scales with the larger of the transform's
    /// x and z, the height with its y.
    Capsule {
        /// Half the whole height, caps included, before the y scale.
        half_height: f32,
        /// Of the body and its caps, before the x and z scale.
        radius: f32,
    },
    /// A flat-ended cylinder, upright along y. Scales as a capsule does.
    Cylinder {
        /// Half the height, before the y scale.
        half_height: f32,
        /// Before the x and z scale.
        radius: f32,
    },
    /// The convex hull of these points, in the entity's space before its
    /// scale. Fewer than four points not on one plane enclose nothing and
    /// are refused with the reason.
    ConvexHull {
        /// The points the hull wraps; interior points are allowed and
        /// ignored.
        points: Vec<Vec3>,
    },
    /// A mesh's triangles, as they are drawn — or, `convex`, the hull
    /// around its vertices (Unity's `MeshCollider.convex`).
    ///
    /// Its triangles are for static geometry only — floors, walls, a
    /// level — or a kinematic body moved by code: a triangle mesh is a
    /// surface with no inside, so it has no volume to weigh and nothing to
    /// push out of, and a dynamic body made of one is refused with that
    /// reason. Its hull can move: what a model's import settings make for
    /// `colliders: Convex`.
    Mesh {
        /// The mesh, as a [`MeshInstance3D`](crate::MeshInstance3D) names it:
        /// a built-in, or a model's primitive.
        mesh: MeshPath,
        /// The hull around the mesh's vertices instead of its triangles.
        #[serde(default)]
        convex: bool,
    },
}

impl ColliderShape3D {
    /// The shape's name, as the inspector and the logs show it.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Sphere { .. } => "Sphere",
            Self::Box { .. } => "Box",
            Self::Capsule { .. } => "Capsule",
            Self::Cylinder { .. } => "Cylinder",
            Self::ConvexHull { .. } => "ConvexHull",
            Self::Mesh { .. } => "Mesh",
        }
    }
}

/// The shape used for collision in the 3D world.
///
/// A struct around the shape rather than an enum of its own, unlike
/// [`Collider2D`](crate::Collider2D): the offset applies to every kind, and
/// a field in each variant would be the duplication `PhysicsMaterial` was
/// split out to avoid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collider3D {
    /// What the collider is.
    pub shape: ColliderShape3D,
    /// Where the shape's centre sits in the entity's space, before its
    /// scale. A body's centre of mass moves with it.
    #[serde(default)]
    pub offset: Vec3,
}

impl Default for Collider3D {
    /// A one-metre cube: the size of the default `MeshInstance3D`, so a
    /// spawned body collides where it is drawn.
    fn default() -> Self {
        Self::new(ColliderShape3D::Box {
            half_extents: Vec3::splat(0.5),
        })
    }
}

impl Collider3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Collider3D";

    /// `shape`, centred on the entity.
    pub fn new(shape: ColliderShape3D) -> Self {
        Self {
            shape,
            offset: Vec3::ZERO,
        }
    }

    /// A ball of `radius`.
    pub fn sphere(radius: f32) -> Self {
        Self::new(ColliderShape3D::Sphere { radius })
    }

    /// A box of these half extents.
    pub fn cuboid(half_extents: Vec3) -> Self {
        Self::new(ColliderShape3D::Box { half_extents })
    }

    /// `self`, its centre moved to `offset`.
    pub fn with_offset(mut self, offset: Vec3) -> Self {
        self.offset = offset;
        self
    }

    /// Why this collider cannot take part as it is in `body`'s compound —
    /// the body on its entity or above it, if any — if it cannot: what the
    /// inspector shows under it and the solver warns once. `None` when
    /// nothing is wrong with the shape's *kind*; sizes and hulls are judged
    /// where the geometry is built.
    pub fn problem(&self, body: Option<&RigidBody3D>) -> Option<&'static str> {
        let dynamic = body.is_some_and(|body| body.body_type == BodyType::Dynamic);
        match &self.shape {
            ColliderShape3D::Mesh { convex: false, .. } if dynamic => Some(
                "a mesh collider cannot be on a dynamic body: a triangle mesh is a surface, not a \
                 volume, so it has no mass and nothing to push out of; make it convex",
            ),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_collider_is_a_metre_cube_at_the_origin() {
        let collider = Collider3D::default();

        assert_eq!(
            collider.shape,
            ColliderShape3D::Box {
                half_extents: Vec3::splat(0.5)
            }
        );
        assert_eq!(collider.offset, Vec3::ZERO);
    }

    #[test]
    fn a_mesh_written_before_convex_existed_reads_as_triangles() {
        let collider: Collider3D =
            ron::from_str("(shape: Mesh(mesh: \"builtin:cube\"))").expect("reads");

        assert!(matches!(
            collider.shape,
            ColliderShape3D::Mesh { convex: false, .. }
        ));
    }

    #[test]
    fn every_shape_round_trips_through_ron() {
        let shapes = [
            ColliderShape3D::Sphere { radius: 0.5 },
            ColliderShape3D::Box {
                half_extents: Vec3::new(1.0, 2.0, 3.0),
            },
            ColliderShape3D::Capsule {
                half_height: 1.0,
                radius: 0.25,
            },
            ColliderShape3D::Cylinder {
                half_height: 0.5,
                radius: 0.5,
            },
            ColliderShape3D::ConvexHull {
                points: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
            },
            ColliderShape3D::Mesh {
                mesh: MeshPath::default(),
                convex: false,
            },
            ColliderShape3D::Mesh {
                mesh: MeshPath::default(),
                convex: true,
            },
        ];
        for shape in shapes {
            let collider = Collider3D::new(shape).with_offset(Vec3::new(0.0, 1.0, 0.0));

            let text = ron::to_string(&collider).expect("serialise");
            let back: Collider3D = ron::from_str(&text).expect("deserialise");

            assert_eq!(back, collider, "{text}");
        }
    }

    #[test]
    fn a_mesh_on_a_dynamic_body_is_refused_and_elsewhere_is_not() {
        let mesh = Collider3D::new(ColliderShape3D::Mesh {
            mesh: MeshPath::default(),
            convex: false,
        });
        let hull = Collider3D::new(ColliderShape3D::Mesh {
            mesh: MeshPath::default(),
            convex: true,
        });

        assert!(mesh.problem(Some(&RigidBody3D::new_dynamic(1.0))).is_some());
        assert!(mesh.problem(Some(&RigidBody3D::new_static())).is_none());
        assert!(mesh.problem(Some(&RigidBody3D::new_kinematic())).is_none());
        assert!(mesh.problem(None).is_none());
        assert!(hull.problem(Some(&RigidBody3D::new_dynamic(1.0))).is_none());
        assert!(Collider3D::sphere(1.0)
            .problem(Some(&RigidBody3D::new_dynamic(1.0)))
            .is_none());
    }
}
