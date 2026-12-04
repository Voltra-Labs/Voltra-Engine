//! The points a drag names: two numbers in 2D, three in 3D.

use serde::{Deserialize, Serialize};

/// A point a [`Command::Drag`](super::Command::Drag) names, world units: `[x, y]` in the 2D
/// world, `[x, y, z]` in the 3D one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DragPoint {
    /// A 2D world point.
    D2([f32; 2]),
    /// A 3D world point.
    D3([f32; 3]),
}

impl From<[f32; 2]> for DragPoint {
    fn from(point: [f32; 2]) -> Self {
        Self::D2(point)
    }
}

impl From<[f32; 3]> for DragPoint {
    fn from(point: [f32; 3]) -> Self {
        Self::D3(point)
    }
}
