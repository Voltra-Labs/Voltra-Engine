//! What a selection outline looks like: its colours and width, and the
//! edge pass's uniform made of them.

use bytemuck::{Pod, Zeroable};

/// The widest edge drawn, in pixels: the edge pass reads a square this
/// far round each pixel.
pub const MAX_OUTLINE_WIDTH: u32 = 8;

/// What the outline looks like. The mask's ids say which colour: an
/// instance drawn as [`PRIMARY`](Self::PRIMARY) is edged in `primary`,
/// any other id in `other`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline3D {
    /// The primary selection's edge, straight alpha, as the picture's
    /// colours are written.
    pub primary: [f32; 4],
    /// Every other selected entity's edge.
    pub other: [f32; 4],
    /// The edge's width in pixels: rounded, 1 to [`MAX_OUTLINE_WIDTH`].
    pub width: f32,
}

impl Outline3D {
    /// The id an instance of the primary selection is drawn with; any
    /// other id but [`PICK_NONE`](crate::render3d::PICK_NONE) is the rest.
    pub const PRIMARY: u32 = 2;

    /// The id every other selected instance is drawn with.
    pub const OTHER: u32 = 1;

    /// The width drawn: rounded, within 1 to [`MAX_OUTLINE_WIDTH`], 2 when
    /// not a number.
    pub fn pixels(&self) -> u32 {
        if self.width.is_finite() {
            (self.width.round() as i64).clamp(1, i64::from(MAX_OUTLINE_WIDTH)) as u32
        } else {
            2
        }
    }
}

/// The edge pass's uniform, `outline3d.wgsl`'s `Outline`: 48 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct OutlineUniform {
    primary: [f32; 4],
    other: [f32; 4],
    width: [f32; 4],
}

impl OutlineUniform {
    pub(super) fn new(outline: &Outline3D) -> Self {
        let finite = |c: [f32; 4]| {
            c.map(|v| {
                if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
        };
        Self {
            primary: finite(outline.primary),
            other: finite(outline.other),
            width: [outline.pixels() as f32, 0.0, 0.0, 0.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_width_is_whole_pixels_within_its_bounds() {
        let at = |width| Outline3D {
            primary: [1.0; 4],
            other: [1.0; 4],
            width,
        };
        assert_eq!(at(2.4).pixels(), 2);
        assert_eq!(at(0.0).pixels(), 1);
        assert_eq!(at(100.0).pixels(), MAX_OUTLINE_WIDTH);
        assert_eq!(at(f32::NAN).pixels(), 2);
        assert_eq!(size_of::<OutlineUniform>(), 48);
        let broken = OutlineUniform::new(&Outline3D {
            primary: [f32::NAN, 2.0, -1.0, 1.0],
            ..at(3.0)
        });
        assert_eq!(broken.primary, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(broken.width[0], 3.0);
    }
}
