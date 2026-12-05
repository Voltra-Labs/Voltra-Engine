//! What bloom draws from: its settings, and the uniform made safe from them.

use bytemuck::{Pod, Zeroable};

use crate::post::Exposed;
use crate::render3d::Exposure3D;

/// How much glow, from what.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomSettings {
    /// How strongly the glow is added; `0` is off.
    pub intensity: f32,
    /// Linear brightness where bloom begins.
    pub threshold: f32,
    /// How gradually it begins, `0` (a hard edge) to `1`.
    pub softness: f32,
    /// How far each upsample reaches, in texels of its source; `1` is the
    /// tight default, larger is a wider, softer glow.
    pub radius: f32,
}

impl BloomSettings {
    /// Bloom switched off: zero intensity, with the other settings at their defaults.
    pub const OFF: Self = Self {
        intensity: 0.0,
        threshold: 0.8,
        softness: 0.5,
        radius: 1.0,
    };

    /// Whether any glow is drawn.
    pub fn is_on(&self) -> bool {
        self.intensity.is_finite() && self.intensity > 0.0
    }
}

impl Default for BloomSettings {
    fn default() -> Self {
        Self::OFF
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(super) struct BloomUniform {
    pub(super) params: [f32; 4],
}

impl BloomUniform {
    /// `settings` made safe. The threshold and knee are in light as
    /// `exposure` exposes it: the shader multiplies them by `w`, a fixed
    /// exposure's `1 / scale` (exactly 1 at EV100 15), or when `w` is 0
    /// by the adapted exposure's.
    pub(super) fn new(settings: &BloomSettings, exposure: &Exposed<'_>) -> Self {
        let finite = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
        let threshold = finite(settings.threshold, 0.8).max(0.0);
        let softness = finite(settings.softness, 0.5).clamp(0.0, 1.0);
        // A knee of zero would divide by zero in the shader's ease.
        let knee = (threshold * softness).max(1e-4);
        // Held in −20..40, the scale is 2⁻²⁵..2³⁵: the knee times its
        // inverse stays a positive normal float either way.
        let by = match exposure.adapted {
            Some(_) => 0.0,
            None => 1.0 / Exposure3D::scale(exposure.ev100),
        };
        Self {
            params: [
                threshold,
                knee,
                finite(settings.radius, 1.0).clamp(0.25, 4.0),
                by,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_off_and_nonsense_is_safe() {
        assert!(!BloomSettings::OFF.is_on());
        assert!(!BloomSettings {
            intensity: f32::NAN,
            ..BloomSettings::OFF
        }
        .is_on());
        let u = BloomUniform::new(
            &BloomSettings {
                intensity: 1.0,
                threshold: -1.0,
                softness: 0.0,
                radius: f32::INFINITY,
            },
            &Exposed::SIMPLE,
        );
        assert_eq!(u.params[0], 0.0);
        assert!(u.params[1] > 0.0, "the knee never divides by zero");
        assert_eq!(u.params[2], 1.0);
        assert_eq!(u.params[3], 1.0, "as stored");
    }

    #[test]
    fn the_threshold_is_in_light_as_exposed() {
        let on = BloomSettings {
            intensity: 1.0,
            threshold: 0.8,
            softness: 0.5,
            radius: 1.0,
        };
        let at = |ev100: f32| {
            BloomUniform::new(
                &on,
                &Exposed {
                    ev100,
                    adapted: None,
                },
            )
            .params
        };
        // EV100 15: as written, times exactly 1.
        assert_eq!(at(15.0)[0].to_bits(), 0.8f32.to_bits());
        assert_eq!(at(15.0)[1].to_bits(), 0.4f32.to_bits());
        assert_eq!(at(15.0)[3].to_bits(), 1.0f32.to_bits());
        // Two EV darker exposed: four times the stored light to bloom.
        assert_eq!(at(17.0)[3], 4.0);
        // Nonsense exposures stay finite and positive, the knee too.
        for ev100 in [1e30, -1e30, f32::NAN] {
            let p = at(ev100);
            let knee = p[1] * p[3];
            assert!(
                knee.is_finite() && knee > f32::MIN_POSITIVE,
                "{ev100}: {p:?}"
            );
        }
    }
}
