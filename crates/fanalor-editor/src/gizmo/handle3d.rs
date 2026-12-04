//! The parts of the 3D gizmo, and the frame its handles are laid out in.
//!
//! The 2D gizmo's [`Handle`](super::handle::Handle) grown by a dimension:
//! three arms instead of two, a square for each plane between two arms, a
//! ring about each axis instead of one, and the parts that only exist
//! with depth — the screen-plane centre, the view ring and the free
//! (trackball) turn.

use fanalor_render::glam::{Quat, Vec3};

/// One of the gizmo's three axes, in its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis3 {
    /// Red.
    X,
    /// Green.
    Y,
    /// Blue.
    Z,
}

impl Axis3 {
    /// The three, in order.
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    /// 0, 1 or 2.
    pub fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    /// The unit vector along it, in the gizmo's own frame.
    pub fn unit(self) -> Vec3 {
        match self {
            Self::X => Vec3::X,
            Self::Y => Vec3::Y,
            Self::Z => Vec3::Z,
        }
    }

    /// The other two, in the order a right-handed turn about this one goes
    /// from the first to the second (Y then Z about X).
    pub fn others(self) -> (Self, Self) {
        match self {
            Self::X => (Self::Y, Self::Z),
            Self::Y => (Self::Z, Self::X),
            Self::Z => (Self::X, Self::Y),
        }
    }
}

/// The part of the 3D gizmo under the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle3D {
    /// An arm: move along it, or scale along it.
    Axis(Axis3),
    /// The square between the two arms other than this one: move in the
    /// plane this axis is the normal of.
    Plane(Axis3),
    /// The move tool's centre square: move in the plane facing the view.
    Screen,
    /// The ring about an axis: turn about it.
    Ring(Axis3),
    /// The outer ring, facing the view: turn about the line of sight.
    ViewRing,
    /// Inside the rings: turn freely, as a trackball.
    Trackball,
    /// The scale tool's centre square: scale all three axes together.
    Uniform,
}

impl Handle3D {
    /// The axes of the gizmo's frame this handle moves or scales along:
    /// one for an arm, two for a plane, all three for the screen plane and
    /// the uniform scale; none for a turn. What snapping rounds.
    pub fn moved_axes(self) -> [bool; 3] {
        match self {
            Self::Axis(axis) => {
                let mut moved = [false; 3];
                moved[axis.index()] = true;
                moved
            }
            Self::Plane(normal) => {
                let mut moved = [true; 3];
                moved[normal.index()] = false;
                moved
            }
            Self::Screen | Self::Uniform => [true; 3],
            Self::Ring(_) | Self::ViewRing | Self::Trackball => [false; 3],
        }
    }
}

/// Where the gizmo stands and which way its axes point, in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GizmoFrame3D {
    /// The point it turns and scales about: the pivot, or the selection's
    /// centre.
    pub origin: Vec3,
    /// Its axes' turn: none in global space, the primary's in local.
    pub rotation: Quat,
}

impl GizmoFrame3D {
    /// `axis` in the world, unit length.
    pub fn axis(&self, axis: Axis3) -> Vec3 {
        (self.rotation * axis.unit()).normalize_or_zero()
    }
}

/// Which way the move and rotate handles point (the toolbar's switch).
///
/// The scale handles always follow the primary's own axes, global or not:
/// a scale is applied in the entity's frame, the 2D decision ("translate
/// draws on the world axes, scale on the entity's own") carried over —
/// Unity's scale handle ignores its Global switch for the same reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HandleSpace {
    /// The world's axes.
    #[default]
    Global,
    /// The primary's own axes.
    Local,
}

/// Where the gizmo stands over a selection (the toolbar's other switch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HandlePivot {
    /// On the primary's origin.
    #[default]
    Pivot,
    /// At the middle of the selection's origins.
    Centre,
}

impl HandleSpace {
    /// The other one.
    pub fn toggled(self) -> Self {
        match self {
            Self::Global => Self::Local,
            Self::Local => Self::Global,
        }
    }

    /// The toolbar's word for it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::Local => "Local",
        }
    }
}

impl HandlePivot {
    /// The other one.
    pub fn toggled(self) -> Self {
        match self {
            Self::Pivot => Self::Centre,
            Self::Centre => Self::Pivot,
        }
    }

    /// The toolbar's word for it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pivot => "Pivot",
            Self::Centre => "Centre",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_two_axes_turn_right_handed() {
        for axis in Axis3::ALL {
            let (a, b) = axis.others();
            assert!(a.unit().cross(b.unit()).distance(axis.unit()) < 1e-6);
        }
    }

    #[test]
    fn a_handle_moves_the_axes_it_says() {
        assert_eq!(Handle3D::Axis(Axis3::Y).moved_axes(), [false, true, false]);
        assert_eq!(Handle3D::Plane(Axis3::Y).moved_axes(), [true, false, true]);
        assert_eq!(Handle3D::Screen.moved_axes(), [true; 3]);
        assert_eq!(Handle3D::Ring(Axis3::X).moved_axes(), [false; 3]);
    }

    #[test]
    fn a_local_frame_turns_its_axes() {
        let frame = GizmoFrame3D {
            origin: Vec3::ZERO,
            rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        };
        assert!(frame.axis(Axis3::X).distance(Vec3::NEG_Z) < 1e-6);
        assert!(frame.axis(Axis3::Y).distance(Vec3::Y) < 1e-6);
    }

    #[test]
    fn the_switches_toggle_back() {
        assert_eq!(HandleSpace::Global.toggled().toggled(), HandleSpace::Global);
        assert_eq!(HandlePivot::Pivot.toggled(), HandlePivot::Centre);
    }
}
