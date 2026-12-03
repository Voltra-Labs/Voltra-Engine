//! What a directional light's shadow is asked to be: how many cascades,
//! how far, how they split and how much a receiver is biased.

/// The most cascades a shadow is split into: the layers of the shadow
/// map, and the matrices in the light uniform.
pub const MAX_CASCADES: usize = 4;

/// A directional light's shadow, as numbers: the scene side's
/// `Shadows3D`, checked. See [`sanitized`](Self::sanitized) for what a
/// broken number becomes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSettings3D {
    /// How many slices of the view get a shadow map layer each, 1 to
    /// [`MAX_CASCADES`].
    pub cascades: u32,
    /// How far from the eye, in view depth (metres), shadows reach; they
    /// fade out over its last tenth.
    pub max_distance: f32,
    /// How far a receiver is moved toward the light before it is
    /// compared, in shadow texels of its cascade: what keeps a lit surface
    /// from shadowing itself ("acne").
    pub bias: f32,
    /// How far a receiver is moved along its normal, in shadow texels of
    /// its cascade, times the sine of its angle to the light — the slope
    /// bias: nothing facing the light, the whole of it edge-on.
    pub normal_bias: f32,
    /// Where the splits lie between uniform (0) and logarithmic (1): the
    /// practical split scheme.
    pub split_blend: f32,
}

impl Default for ShadowSettings3D {
    /// Three cascades over 100 m (Godot's distance), split three quarters
    /// logarithmic, half a texel toward the light and two along the
    /// normal: no acne on a plane lit at 80° from its normal (pinned by
    /// `headless_shadows3d.rs`).
    fn default() -> Self {
        Self {
            cascades: 3,
            max_distance: 100.0,
            bias: 0.5,
            normal_bias: 2.0,
            split_blend: 0.75,
        }
    }
}

impl ShadowSettings3D {
    /// The settings drawn with: cascades kept within 1 to
    /// [`MAX_CASCADES`], a bias that is not a number its default and a
    /// negative one 0, the blend kept within 0 to 1 (not a number: its
    /// default). `None` when `max_distance` is not a positive number: no
    /// shadow can be fitted.
    pub fn sanitized(&self) -> Option<Self> {
        let defaults = Self::default();
        let or = |value: f32, default: f32| if value.is_finite() { value } else { default };
        (self.max_distance.is_finite() && self.max_distance > 0.0).then(|| Self {
            cascades: self.cascades.clamp(1, MAX_CASCADES as u32),
            max_distance: self.max_distance,
            bias: or(self.bias, defaults.bias).max(0.0),
            normal_bias: or(self.normal_bias, defaults.normal_bias).max(0.0),
            split_blend: or(self.split_blend, defaults.split_blend).clamp(0.0, 1.0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_numbers_are_drawn_kept_in_range() {
        let wild = ShadowSettings3D {
            cascades: 9,
            max_distance: 50.0,
            bias: f32::NAN,
            normal_bias: -1.0,
            split_blend: 2.0,
        };
        let drawn = wild.sanitized().expect("a distance");
        assert_eq!(drawn.cascades, 4);
        assert_eq!(drawn.bias, ShadowSettings3D::default().bias);
        assert_eq!(drawn.normal_bias, 0.0);
        assert_eq!(drawn.split_blend, 1.0);
        let none = ShadowSettings3D {
            cascades: 0,
            ..ShadowSettings3D::default()
        };
        assert_eq!(none.sanitized().map(|s| s.cascades), Some(1));
        for distance in [0.0, -1.0, f32::INFINITY, f32::NAN] {
            let far = ShadowSettings3D {
                max_distance: distance,
                ..ShadowSettings3D::default()
            };
            assert!(far.sanitized().is_none(), "{distance}");
        }
    }
}
