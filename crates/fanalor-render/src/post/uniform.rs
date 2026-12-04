//! What the post pass's shader is handed: the grade's numbers, made safe.

use bytemuck::{Pod, Zeroable};

use super::PostSettings;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(super) struct PostUniform {
    tint_exposure: [f32; 4],
    grade: [f32; 4],
    /// x: bloom intensity, y: the tone curve's number, z: 1 for a 3D
    /// picture in straight alpha; w unused.
    bloom: [f32; 4],
    /// A 3D picture's exposure: x the fixed exposure's scale,
    /// `2^(15 − EV100)` made here — exactly 1.0 at EV100 15, so simple
    /// units multiply every pixel by 1 and change none — y 1 to read the
    /// adapted EV100 instead; zw unused.
    exposure: [f32; 4],
}

impl PostUniform {
    /// With the tone curve `grade` names, if it names one.
    pub(super) fn with_grade(mut self, grade: super::Grade) -> Self {
        if let super::Grade::Tonemap(curve, alpha) = grade {
            self.bloom[1] = curve.index();
            self.bloom[2] = f32::from(u8::from(alpha == super::PictureAlpha::Straight));
        }
        self
    }

    /// Exposed as `exposure` says: its fixed EV100's scale
    /// ([`Exposure3D::scale`](crate::render3d::Exposure3D::scale)), or the
    /// adapted one when it has a target.
    pub(super) fn with_exposure(mut self, exposure: &super::Exposed<'_>) -> Self {
        self.exposure = [
            crate::render3d::Exposure3D::scale(exposure.ev100),
            f32::from(u8::from(exposure.adapted.is_some())),
            0.0,
            0.0,
        ];
        self
    }

    pub(super) fn new(settings: &PostSettings, aspect: f32) -> Self {
        let finite = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
        Self {
            tint_exposure: [
                finite(settings.tint[0], 1.0).max(0.0),
                finite(settings.tint[1], 1.0).max(0.0),
                finite(settings.tint[2], 1.0).max(0.0),
                finite(settings.exposure, 1.0).max(0.0),
            ],
            grade: [
                finite(settings.contrast, 1.0).max(0.0),
                finite(settings.saturation, 1.0).max(0.0),
                finite(settings.vignette, 0.0).clamp(0.0, 1.0),
                finite(aspect, 1.0).max(1e-3),
            ],
            bloom: [
                finite(settings.bloom.intensity, 0.0).max(0.0),
                0.0,
                0.0,
                0.0,
            ],
            exposure: [1.0, 0.0, 0.0, 0.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bloom::BloomSettings;

    #[test]
    fn nonsense_settings_become_safe_ones() {
        let wild = PostSettings {
            exposure: f32::NAN,
            contrast: -3.0,
            saturation: f32::INFINITY,
            tint: [-1.0, f32::NAN, 2.0],
            vignette: 7.0,
            bloom: BloomSettings {
                intensity: -2.0,
                ..BloomSettings::OFF
            },
        };
        let u = PostUniform::new(&wild, f32::NAN);
        assert_eq!(u.tint_exposure, [0.0, 1.0, 2.0, 1.0]);
        assert_eq!(u.grade, [0.0, 1.0, 1.0, 1.0]);
        assert_eq!(u.bloom[0], 0.0);
        assert_eq!(u.exposure, [1.0, 0.0, 0.0, 0.0], "EV100 15 unless told");
        let at = |ev100: f32| {
            u.with_exposure(&super::super::Exposed {
                ev100,
                adapted: None,
            })
            .exposure[0]
        };
        // Bit for bit 1.0: a pixel times it is the pixel.
        assert_eq!(at(15.0).to_bits(), 1.0f32.to_bits());
        assert_eq!(
            at(super::super::Exposed::SIMPLE.ev100).to_bits(),
            1.0f32.to_bits()
        );
        assert_eq!(at(f32::NAN), 1.0);
        assert_eq!(at(17.0), 0.25);
        assert_eq!(at(1e30), 2f32.powi(-25), "held at EV100 40");
    }
}
