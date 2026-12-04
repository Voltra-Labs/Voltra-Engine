//! What a 3D drag does to everything it carries, about the gizmo's
//! origin: one change for the whole selection.
//!
//! Written back in the parent's space ([`Change3D::local`]) so a move
//! or a turn under a parent scaled unevenly touches only what it changes:
//! a world transform round-tripped through such a parent's inverse comes
//! back sheared, and the shear a `Transform3D` cannot hold is thrown away
//! as a different rotation and scale. Unity and Godot move and turn the
//! local values the same way.

use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_scene::Transform3D;

use super::drag::clear_of_zero;
use super::handle3d::GizmoFrame3D;

/// What a drag does to everything it carries, about the gizmo's origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change3D {
    /// Moved by this many metres.
    Move(Vec3),
    /// Turned by this, about the origin.
    Turn(Quat),
    /// Stretched by these factors along the gizmo's axes, about the origin.
    Stretch(Vec3),
}

impl Change3D {
    /// Where an entity at `from` (world space, when the drag began) goes,
    /// the gizmo's origin and axes being `frame`'s.
    pub fn apply(&self, frame: &GizmoFrame3D, from: &Transform3D) -> Transform3D {
        let origin = frame.origin;
        match *self {
            Self::Move(delta) => Transform3D {
                translation: from.translation + delta,
                ..*from
            },
            Self::Turn(turn) => Transform3D {
                translation: origin + turn * (from.translation - origin),
                rotation: (turn * from.rotation).normalize(),
                ..*from
            },
            Self::Stretch(factors) => {
                let local = frame.rotation.inverse() * (from.translation - origin);
                let scale = from.scale * factors;
                Transform3D {
                    translation: origin + frame.rotation * (local * factors),
                    scale: Vec3::new(
                        clear_of_zero(scale.x),
                        clear_of_zero(scale.y),
                        clear_of_zero(scale.z),
                    ),
                    ..*from
                }
            }
        }
    }

    /// The local transform an entity whose world and local transforms
    /// were `world` and `local` when the drag began, under `parent`
    /// (every ancestor's matrix), takes: a move adds the delta in the
    /// parent's space to the translation and leaves the rotation and
    /// scale alone; a turn swings the translation the same way and turns
    /// the rotation by the turn seen from the parent's frame; a stretch
    /// goes through the world matrix, as nothing else can express it.
    /// `None` under a collapsed parent, which has no space to write in.
    pub fn local(
        &self,
        frame: &GizmoFrame3D,
        world: &Transform3D,
        local: &Transform3D,
        parent: &Affine3A,
    ) -> Option<Transform3D> {
        if Transform3D::is_collapsed(parent) {
            return None;
        }
        let inverse = parent.inverse();
        let to = self.apply(frame, world);
        let moved = match *self {
            Self::Move(delta) => Transform3D {
                translation: local.translation + inverse.transform_vector3(delta),
                ..*local
            },
            Self::Turn(turn) => {
                let (_, parent_rotation, _) = parent.to_scale_rotation_translation();
                let seen = parent_rotation.inverse() * turn * parent_rotation;
                Transform3D {
                    translation: inverse.transform_point3(to.translation),
                    rotation: (seen * local.rotation).normalize(),
                    ..*local
                }
            }
            Self::Stretch(_) => Transform3D::from_matrix(inverse * to.matrix()),
        };
        moved.translation.is_finite().then_some(moved)
    }
}
