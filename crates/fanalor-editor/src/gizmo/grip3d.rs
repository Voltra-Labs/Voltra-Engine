//! What a 3D grab holds before it meets the pointer: the tool, the
//! handle, the gizmo's frame and the view it was grabbed in.

use fanalor_render::glam::Vec3;

use super::constraint3d::Constraint;
use super::drag3d::Drag3D;
use super::handle3d::{GizmoFrame3D, Handle3D, HandleSpace};
use super::screen3d::Screen3D;
use crate::tool::Tool;

/// The view a drag began in, as far as its arithmetic needs it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Basis3D {
    /// The way the view looks, unit length.
    pub forward: Vec3,
    /// Its right, unit length.
    pub right: Vec3,
    /// Its up, unit length.
    pub up: Vec3,
    /// Metres a point covers at the gizmo's origin.
    pub per_point: f32,
}

impl Basis3D {
    /// `screen`'s, at `origin`; `None` with the origin behind the eye.
    pub fn of(screen: &Screen3D, origin: Vec3) -> Option<Self> {
        let (right, up) = screen.right_up();
        Some(Self {
            forward: screen.view.forward,
            right,
            up,
            per_point: screen.metres_per_point(origin)?,
        })
    }
}

/// What a grab holds before it meets the pointer: the tool, the handle,
/// the frame, the view, the primary's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grip3D {
    /// The tool.
    pub tool: Tool,
    /// The handle grabbed.
    pub handle: Handle3D,
    /// The gizmo's frame.
    pub frame: GizmoFrame3D,
    /// Global or local.
    pub space: HandleSpace,
    /// The view it was grabbed in.
    pub basis: Basis3D,
    /// The primary's own (local) scale: what a snapped scale rounds.
    pub start_scale: Vec3,
}

impl Grip3D {
    /// What the handle lets the grab go along.
    pub(super) fn constraint(&self) -> Constraint {
        let origin = self.frame.origin;
        match self.handle {
            Handle3D::Axis(axis) => Constraint::Line {
                origin,
                direction: self.frame.axis(axis),
                facing: self.basis.forward,
            },
            Handle3D::Plane(normal) | Handle3D::Ring(normal) => Constraint::Plane {
                origin,
                normal: self.frame.axis(normal),
            },
            Handle3D::Screen | Handle3D::ViewRing | Handle3D::Trackball | Handle3D::Uniform => {
                Constraint::Plane {
                    origin,
                    normal: self.basis.forward,
                }
            }
        }
    }

    /// The axis a turn is about: the ring's, or the line of sight.
    pub(super) fn turn_axis(&self) -> Vec3 {
        match self.handle {
            Handle3D::Ring(axis) => self.frame.axis(axis),
            _ => -self.basis.forward,
        }
    }

    /// A grab of nothing in particular at `at` in the world: a free move
    /// by the points' difference, a free uniform scale by the ratio of
    /// their distances from the origin (the 2D centre handle's rule). The
    /// bridge's, which names points and no handle.
    pub fn free(self, at: Vec3) -> Drag3D {
        let axis = self.turn_axis();
        Drag3D::held(self, Constraint::Space, at, axis)
    }
}
