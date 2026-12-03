//! Where a view is cut into cascades: the practical split scheme.

use super::settings::MAX_CASCADES;

/// Where each of `count` cascades between view depths `near` and `far`
/// ends, nearest first — the practical split scheme (Zhang et al.'s, as
/// Unity and Godot split): each split `blend` of the way from the uniform
/// one, `near + (far − near)·i/n`, to the logarithmic one,
/// `near·(far/near)^(i/n)`. The logarithmic gives each cascade the same
/// texels per metre of depth relative to its distance; the uniform keeps
/// the far cascades from growing huge. Entries past `count` are `far`.
///
/// `count` is kept within 1 to [`MAX_CASCADES`], `blend` within 0 to 1;
/// `near` must be positive and below `far` (the caller's checks).
pub fn cascade_splits(near: f32, far: f32, count: usize, blend: f32) -> [f32; MAX_CASCADES] {
    let count = count.clamp(1, MAX_CASCADES);
    let blend = blend.clamp(0.0, 1.0);
    let mut splits = [far; MAX_CASCADES];
    for (i, split) in splits.iter_mut().enumerate().take(count - 1) {
        let t = (i + 1) as f32 / count as f32;
        let uniform = near + (far - near) * t;
        let logarithmic = near * (far / near).powf(t);
        *split = blend * logarithmic + (1.0 - blend) * uniform;
    }
    splits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_blend_uniform_and_logarithmic_and_end_at_far() {
        let uniform = cascade_splits(1.0, 100.0, 4, 0.0);
        assert_eq!(uniform, [25.75, 50.5, 75.25, 100.0]);
        let logarithmic = cascade_splits(1.0, 1000.0, 3, 1.0);
        for (got, want) in logarithmic.iter().zip([10.0, 100.0, 1000.0]) {
            assert!((got - want).abs() < want * 1e-5, "{got} {want}");
        }
        // The default: three over 0.1 to 100 m, three quarters logarithmic
        // — near Godot's 10 %, 20 %, 50 %.
        let default = cascade_splits(0.1, 100.0, 3, 0.75);
        assert!((default[0] - 9.1).abs() < 0.05, "{default:?}");
        assert!((default[1] - 24.2).abs() < 0.05, "{default:?}");
        assert_eq!(default[2], 100.0);
        assert_eq!(default[3], 100.0, "past the count: far");
        assert_eq!(cascade_splits(0.1, 50.0, 1, 0.5), [50.0; 4]);
        assert_eq!(cascade_splits(0.1, 50.0, 0, 0.5), [50.0; 4], "kept to 1");
        let increasing = cascade_splits(0.5, 300.0, 4, 0.9);
        assert!(increasing.windows(2).all(|w| w[0] < w[1]), "{increasing:?}");
    }
}
