//! What a 3D drag does to everything it carries, about the gizmo's
//! origin: one change for the whole selection.

use fanalor_render::glam::{Quat, Vec3};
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
}
