//! The points a drag names: two numbers in 2D, three in 3D.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// A point a [`Command::Drag`](super::Command::Drag) names, world units: `[x, y]` in the 2D
/// world, `[x, y, z]` in the 3D one.
///
/// Read from a list of numbers, so a list of another length is refused
/// by name rather than as matching no variant.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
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

impl<'de> Deserialize<'de> for DragPoint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let numbers = Vec::<f32>::deserialize(deserializer)?;
        match numbers[..] {
            [x, y] => Ok(Self::D2([x, y])),
            [x, y, z] => Ok(Self::D3([x, y, z])),
            _ => Err(D::Error::custom(format!(
                "a drag point is [x, y] in 2D or [x, y, z] in 3D, not {} numbers",
                numbers.len()
            ))),
        }
    }
}
