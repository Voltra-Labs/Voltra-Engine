//! What a sky's environment map is made from, as the map cache keys it.

use fanalor_assets::AssetPath;
use fanalor_render::render3d::SkyGradient;

/// What a map was made from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum SkyKey {
    /// A panorama file, by its path: the store's handle for it changes
    /// when it lets the pixels go, while the map made from them is kept.
    Panorama(AssetPath),
    /// A gradient that lights, by its colours' bits.
    Gradient([u32; 9]),
}

/// A gradient's key: its colours' bits, so any change makes another map.
pub(super) fn gradient_key(sky: SkyGradient) -> SkyKey {
    let mut bits = [0; 9];
    for (i, c) in [sky.top, sky.horizon, sky.bottom]
        .iter()
        .flatten()
        .enumerate()
    {
        bits[i] = c.to_bits();
    }
    SkyKey::Gradient(bits)
}

/// The gradient a key was made from, sanitized as the sky draws it.
pub(super) fn gradient(bits: [u32; 9]) -> SkyGradient {
    let c = |i: usize| {
        [bits[i], bits[i + 1], bits[i + 2]].map(|b| {
            let c = f32::from_bits(b);
            if c.is_finite() {
                c.max(0.0)
            } else {
                0.0
            }
        })
    };
    SkyGradient {
        top: c(0),
        horizon: c(3),
        bottom: c(6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gradient_s_key_holds_its_colours_and_sanitizes_on_the_way_back() {
        let sky = SkyGradient {
            top: [0.1, 0.2, 0.3],
            horizon: [1.0, 2.0, 3.0],
            bottom: [-1.0, f32::NAN, 0.5],
        };
        let SkyKey::Gradient(bits) = gradient_key(sky) else {
            panic!("a gradient");
        };
        let back = gradient(bits);
        assert_eq!(back.top, sky.top);
        assert_eq!(back.horizon, sky.horizon);
        assert_eq!(back.bottom, [0.0, 0.0, 0.5]);
        let other = SkyGradient {
            top: [0.1, 0.2, 0.31],
            ..sky
        };
        assert_ne!(gradient_key(sky), gradient_key(other));
    }
}
