//! `AxisView`: the six views along an axis the numpad and the axis widget
//! give.

use std::f32::consts::{FRAC_PI_2, PI};

/// A view along an axis: numpad 1, 3 and 7 and the axis widget, Ctrl for
/// the opposite one (Blender's keys; Godot's too).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisView {
    /// From +Z, looking down −Z: the side a glTF model faces.
    Front,
    /// From −Z.
    Back,
    /// From +X, looking down −X.
    Right,
    /// From −X.
    Left,
    /// From +Y, looking straight down.
    Top,
    /// From −Y, looking straight up.
    Bottom,
}

impl AxisView {
    /// Every view, in the order a menu lists them.
    pub const ALL: [Self; 6] = [
        Self::Front,
        Self::Back,
        Self::Right,
        Self::Left,
        Self::Top,
        Self::Bottom,
    ];

    /// The yaw and pitch it looks along, radians.
    pub fn angles(self) -> (f32, f32) {
        match self {
            Self::Front => (0.0, 0.0),
            Self::Back => (PI, 0.0),
            Self::Right => (FRAC_PI_2, 0.0),
            Self::Left => (-FRAC_PI_2, 0.0),
            Self::Top => (0.0, -FRAC_PI_2),
            Self::Bottom => (0.0, FRAC_PI_2),
        }
    }

    /// The view from the other side.
    pub fn opposite(self) -> Self {
        match self {
            Self::Front => Self::Back,
            Self::Back => Self::Front,
            Self::Right => Self::Left,
            Self::Left => Self::Right,
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }

    /// Its name, for a menu and a tooltip.
    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Back => "Back",
            Self::Right => "Right",
            Self::Left => "Left",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
        }
    }
}
