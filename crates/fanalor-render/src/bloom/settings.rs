//! What bloom draws from: its settings, and the uniform made safe from them.

use bytemuck::{Pod, Zeroable};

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
    pub(super) fn new(settings: &BloomSettings) -> Self {
        let finite = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
        let threshold = finite(settings.threshold, 0.8).max(0.0);
        let softness = finite(settings.softness, 0.5).clamp(0.0, 1.0);
        Self {
            params: [
                threshold,
                // A knee of zero would divide by zero in the shader's ease.
                (threshold * softness).max(1e-4),
                finite(settings.radius, 1.0).clamp(0.25, 4.0),
                0.0,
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
        let u = BloomUniform::new(&BloomSettings {
            intensity: 1.0,
            threshold: -1.0,
            softness: 0.0,
            radius: f32::INFINITY,
        });
        assert_eq!(u.params[0], 0.0);
        assert!(u.params[1] > 0.0, "the knee never divides by zero");
        assert_eq!(u.params[2], 1.0);
    }
}
