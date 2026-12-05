//! The shadow's part of the light uniform: what `shadow3d.wgsl`'s
//! `ShadowGpu` reads.

use bytemuck::{Pod, Zeroable};

use super::cascades::ShadowCascades3D;
use super::settings::MAX_CASCADES;

/// Where shadows start to fade, as a share of where they end: over the
/// last tenth they thin to nothing, so their end is no line on the ground.
pub const FADE_FROM: f32 = 0.9;

/// What `params.x` holds when no light casts: past any light's index.
pub const NO_SHADOW: u32 = u32::MAX;

/// The shadowed light's cascades, as the lit shader reads them: 336
/// bytes beside the lights in their block (group 0, binding 1).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ShadowGpu {
    /// Each cascade's world-to-clip matrix.
    cascades: [[[f32; 4]; 4]; MAX_CASCADES],
    /// Each cascade's end, in view depth.
    splits: [f32; MAX_CASCADES],
    /// Each cascade's bias toward the light, in metres.
    depth_bias: [f32; MAX_CASCADES],
    /// Each cascade's bias along the normal, in metres, before the slope.
    normal_bias: [f32; MAX_CASCADES],
    /// x: the shadowed light's index ([`NO_SHADOW`] for none); y: how many
    /// cascades; z: 1 to tint by cascade (the editor's debug view).
    params: [u32; 4],
    /// x: where the fade starts and y where shadows end, in view depth;
    /// z: one texel in texture coordinates.
    range: [f32; 4],
}

impl ShadowGpu {
    /// The block for `shadow`, or one saying there is none.
    pub fn new(shadow: Option<&ShadowCascades3D>) -> Self {
        let mut out = Self::zeroed();
        out.params[0] = NO_SHADOW;
        let Some(shadow) = shadow else {
            return out;
        };
        let cascades = shadow.cascades.iter().take(MAX_CASCADES);
        for (i, cascade) in cascades.enumerate() {
            out.cascades[i] = cascade.view_proj.to_cols_array_2d();
            out.splits[i] = cascade.split;
            out.depth_bias[i] = shadow.bias * cascade.texel;
            out.normal_bias[i] = shadow.normal_bias * cascade.texel;
        }
        if shadow.cascades.is_empty() {
            return out;
        }
        out.params = [
            u32::try_from(shadow.light).unwrap_or(NO_SHADOW),
            shadow.cascades.len().min(MAX_CASCADES) as u32,
            0,
            0,
        ];
        out.range = [
            shadow.end * FADE_FROM,
            shadow.end,
            1.0 / shadow.resolution.max(1) as f32,
            0.0,
        ];
        out
    }

    /// Itself telling the lit shader to tint each surface by the cascade
    /// it reads when `tint`: red, green, blue, yellow, nearest first.
    pub fn tinted(mut self, tint: bool) -> Self {
        self.params[2] = u32::from(tint);
        self
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3};

    use super::*;
    use crate::render3d::{ShadowSettings3D, View3D};

    #[test]
    fn the_block_holds_each_cascade_and_says_when_there_is_none() {
        assert_eq!(size_of::<ShadowGpu>(), 4 * 64 + 5 * 16);
        let none = ShadowGpu::new(None);
        assert_eq!(none.params[0], NO_SHADOW);
        assert_eq!(none.params[1], 0);
        let view = View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, None);
        let shadow = ShadowCascades3D::fit(
            &view,
            1,
            Vec3::NEG_Y,
            &ShadowSettings3D {
                cascades: 2,
                max_distance: 50.0,
                bias: 1.0,
                normal_bias: 3.0,
                split_blend: 0.5,
            },
            1024,
        )
        .expect("fits");
        let gpu = ShadowGpu::new(Some(&shadow));
        assert_eq!(gpu.params, [1, 2, 0, 0]);
        assert_eq!(gpu.splits[1], 50.0);
        assert_eq!(gpu.splits[2], 0.0, "unused");
        assert_eq!(gpu.depth_bias[0], shadow.cascades[0].texel);
        assert_eq!(gpu.normal_bias[1], 3.0 * shadow.cascades[1].texel);
        assert_eq!(gpu.range, [45.0, 50.0, 1.0 / 1024.0, 0.0]);
    }
}
