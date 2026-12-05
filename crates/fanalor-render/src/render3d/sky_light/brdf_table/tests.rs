use std::f32::consts::{FRAC_PI_2, TAU};

use super::*;
use crate::render3d::surface::brdf::d_ggx;

/// `(A, B)` by brute-force quadrature over the hemisphere of `l` — no
/// importance sampling, so it checks the table's estimator, not itself.
fn quadrature(n_dot_v: f32, roughness: f32) -> [f32; 2] {
    let a = roughness.max(MIN_ROUGHNESS).powi(2);
    let v = Vec3::new((1.0 - n_dot_v * n_dot_v).sqrt(), 0.0, n_dot_v);
    let (thetas, phis) = (768, 768);
    let (d_theta, d_phi) = (FRAC_PI_2 / thetas as f32, TAU / phis as f32);
    let (mut scale, mut bias) = (0.0f64, 0.0f64);
    for i in 0..thetas {
        let theta = (i as f32 + 0.5) * d_theta;
        let (sin_theta, cos_theta) = theta.sin_cos();
        for j in 0..phis {
            let phi = (j as f32 + 0.5) * d_phi;
            let l = Vec3::new(sin_theta * phi.cos(), sin_theta * phi.sin(), cos_theta);
            let h = (v + l).normalize();
            let f = d_ggx(h.z, Vec3::Z.cross(h), a) * v_smith_ggx_correlated(n_dot_v, l.z, a);
            let fresnel = (1.0 - v.dot(h)).powi(5);
            let w = f64::from(f * l.z * sin_theta * d_theta * d_phi);
            scale += w * f64::from(1.0 - fresnel);
            bias += w * f64::from(fresnel);
        }
    }
    [scale as f32, bias as f32]
}

/// A mirror's `(A, B)`: all of v's reflection, Schlick's `(1 − n·v)⁵`
/// split, times height-correlated Smith for `l` = `v` mirrored.
fn mirror(n_dot_v: f32) -> [f32; 2] {
    let a = MIN_ROUGHNESS * MIN_ROUGHNESS;
    let shadowing = n_dot_v / (n_dot_v * n_dot_v * (1.0 - a * a) + a * a).sqrt();
    let fresnel = (1.0 - n_dot_v).powi(5);
    [(1.0 - fresnel) * shadowing, fresnel * shadowing]
}

#[test]
fn the_table_s_corners_hold_their_known_values() {
    let table = brdf_table();
    let size = BRDF_TABLE_SIZE as usize;
    let centre = |i: usize| (i as f32 + 0.5) / size as f32;
    let corners = [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)];
    for (x, y) in corners {
        let (n_dot_v, roughness) = (centre(x), centre(y));
        let got = table[y * size + x];
        // Smooth: a mirror's, known in closed form; rough: by quadrature.
        let want = if y == 0 {
            mirror(n_dot_v)
        } else {
            quadrature(n_dot_v, roughness)
        };
        assert!(
            (got[0] - want[0]).abs() <= 0.01 && (got[1] - want[1]).abs() <= 0.01,
            "n·v {n_dot_v}, roughness {roughness}: {got:?}, known {want:?}"
        );
    }
    // Head on and smooth reflects f0: A 1, B 0.
    let head_on = table[size - 1];
    assert!(
        (head_on[0] - 1.0).abs() < 0.01 && head_on[1] < 0.01,
        "{head_on:?}"
    );
}

#[test]
fn the_table_is_within_its_estimator_s_error_inside() {
    for (n_dot_v, roughness) in [(0.5f32, 0.5f32), (0.25, 0.75), (0.8, 0.3)] {
        let got = dfg(n_dot_v, roughness);
        let want = quadrature(n_dot_v, roughness);
        assert!(
            (got[0] - want[0]).abs() < 0.005 && (got[1] - want[1]).abs() < 0.005,
            "{n_dot_v} {roughness}: {got:?} {want:?}"
        );
        // Karis's analytic fit, which stands in without a sky, is near.
        let fit = crate::render3d::surface::brdf::env_brdf(Vec3::ZERO, roughness, n_dot_v).x;
        assert!((fit - got[1]).abs() < 0.03, "{fit} {got:?}");
    }
}

#[test]
fn hammersley_points_are_spread_and_ggx_samples_lean_toward_n() {
    assert_eq!(hammersley(0, 4), (0.0, 0.0));
    assert_eq!(hammersley(1, 4), (0.25, 0.5));
    assert_eq!(hammersley(2, 4), (0.5, 0.25));
    let smooth = importance_sample_ggx(0.3, 0.9, 1.0e-4);
    assert!(smooth.z > 0.9999, "{smooth}");
    let h = importance_sample_ggx(0.3, 0.5, 1.0);
    assert!((h.length() - 1.0).abs() < 1e-6 && h.z > 0.0);
}

#[test]
fn filtered_between_texels_the_table_is_within_a_hundredth_of_the_function() {
    let table = brdf_table();
    let size = BRDF_TABLE_SIZE as usize;
    let at = |x: usize, y: usize| table[y.min(size - 1) * size + x.min(size - 1)];
    let mut worst = 0.0f32;
    // Halfway between four texels: the bilinear filter's worst.
    for y in (0..size - 1).step_by(3) {
        for x in (2..size - 1).step_by(3) {
            let n_dot_v = (x as f32 + 1.0) / size as f32;
            let roughness = (y as f32 + 1.0) / size as f32;
            let corners = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            let want = dfg(n_dot_v, roughness);
            for c in 0..2 {
                let filtered = corners.iter().map(|t| t[c]).sum::<f32>() / 4.0;
                worst = worst.max((filtered - want[c]).abs());
            }
        }
    }
    assert!(worst < 0.01, "{worst}");
}
