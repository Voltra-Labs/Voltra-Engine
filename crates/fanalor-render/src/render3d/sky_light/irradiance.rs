//! A sky's diffuse light as nine spherical-harmonic coefficients:
//! projected on the CPU from a downsampled copy of its panorama, read by
//! `sky_light3d.wgsl`'s `sky_irradiance`, number for number.

use glam::Vec3;

use super::panorama::Panorama;

/// The widest copy of a panorama projected: halved down to this first.
/// Nine coefficients hold nothing a 128 × 64 image does not — Ramamoorthi
/// and Hanrahan's band limit — and the projection stays a millisecond.
pub const PROJECTION_WIDTH: u32 = 128;

/// Each basis function's constant, `Y_i(n) = BASIS[i] · poly_i(n)`, in the
/// order the shader reads: l = 0; l = 1 by y, z, x; l = 2 by xy, yz,
/// 3z² − 1, xz, x² − y².
const BASIS: [f32; 9] = [
    0.282_095, 0.488_603, 0.488_603, 0.488_603, 1.092_548, 1.092_548, 0.315_392, 1.092_548,
    0.546_274,
];

/// What convolving with the cosine lobe does to each band, over π:
/// Ramamoorthi and Hanrahan's Â₀ = π, Â₁ = 2π/3, Â₂ = π/4.
const BAND: [f32; 9] = [
    1.0,
    2.0 / 3.0,
    2.0 / 3.0,
    2.0 / 3.0,
    0.25,
    0.25,
    0.25,
    0.25,
    0.25,
];

/// The diffuse light a sky gives, by the way a surface faces: its
/// irradiance over π, so a uniform sky of radiance L gives L — what the
/// uniform ambient gives (stage 137's `diffuse_color · L`) and what
/// Lambert's `albedo / π` turns irradiance into.
///
/// Nine coefficients a colour channel, the cosine convolution and the
/// basis constants folded in, so a point reads as a quadratic in the
/// normal ([`at`](Self::at)). Clamped at 0 where the band limit rings
/// negative under a small, bright sun.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyIrradiance {
    coefficients: [[f32; 3]; 9],
}

impl SkyIrradiance {
    /// The diffuse light of a sky of one radiance every way.
    pub fn uniform(radiance: [f32; 3]) -> Self {
        let mut coefficients = [[0.0; 3]; 9];
        coefficients[0] = radiance;
        Self { coefficients }
    }

    /// `panorama`'s diffuse light: a copy halved to at most
    /// [`PROJECTION_WIDTH`] wide, projected onto the nine basis functions
    /// by each texel's solid angle, then convolved with the cosine lobe.
    pub fn of(panorama: &Panorama) -> Self {
        if panorama.width() <= PROJECTION_WIDTH {
            return Self::project(panorama);
        }
        let mut small = panorama.halved();
        while small.width() > PROJECTION_WIDTH {
            small = small.halved();
        }
        Self::project(&small)
    }

    /// The projection of every texel of `panorama`, weighted by its solid
    /// angle `sin θ · Δθ · Δφ` — the weights scaled to sum to exactly 4π,
    /// so a uniform sky's constant term carries no discretisation error.
    /// As it is, however wide: [`of`](Self::of) halves it first.
    pub(super) fn project(panorama: &Panorama) -> Self {
        let (width, height) = (panorama.width(), panorama.height());
        let mut sums = [[0.0f64; 3]; 9];
        let mut total = 0.0f64;
        for y in 0..height {
            let v = (y as f32 + 0.5) / height as f32;
            let weight = f64::from((v * std::f32::consts::PI).sin());
            for x in 0..width {
                let u = (x as f32 + 0.5) / width as f32;
                let direction = Panorama::direction(u, v);
                let radiance = panorama.texels()[(y * width + x) as usize];
                for (sum, basis) in sums.iter_mut().zip(basis(direction)) {
                    for (s, c) in sum.iter_mut().zip(radiance) {
                        *s += weight * f64::from(basis * c);
                    }
                }
                total += weight;
            }
        }
        let solid_angle = 4.0 * std::f64::consts::PI / total.max(f64::MIN_POSITIVE);
        let mut coefficients = [[0.0; 3]; 9];
        for (i, (out, sum)) in coefficients.iter_mut().zip(sums).enumerate() {
            let fold = f64::from(BAND[i] * BASIS[i]) * solid_angle;
            *out = sum.map(|s| (s * fold) as f32);
        }
        Self { coefficients }
    }

    /// The diffuse light toward `normal` (unit length): irradiance over π,
    /// never negative.
    pub fn at(&self, normal: Vec3) -> Vec3 {
        let polys = polynomials(normal);
        let sum = self
            .coefficients
            .iter()
            .zip(polys)
            .fold(Vec3::ZERO, |sum, (c, p)| sum + Vec3::from(*c) * p);
        sum.max(Vec3::ZERO)
    }

    /// Itself times `factor`: an environment's energy.
    pub fn scaled(&self, factor: f32) -> Self {
        let factor = if factor.is_finite() {
            factor.max(0.0)
        } else {
            0.0
        };
        Self {
            coefficients: self.coefficients.map(|c| c.map(|c| c * factor)),
        }
    }

    /// The nine coefficients, the convolution and basis constants folded
    /// in: what the light uniform holds.
    pub fn coefficients(&self) -> &[[f32; 3]; 9] {
        &self.coefficients
    }
}

/// The basis functions' polynomials at `n`, in [`BASIS`]'s order.
fn polynomials(n: Vec3) -> [f32; 9] {
    [
        1.0,
        n.y,
        n.z,
        n.x,
        n.x * n.y,
        n.y * n.z,
        3.0 * n.z * n.z - 1.0,
        n.x * n.z,
        n.x * n.x - n.y * n.y,
    ]
}

/// The nine real spherical harmonics at `n`.
fn basis(n: Vec3) -> [f32; 9] {
    let polys = polynomials(n);
    std::array::from_fn(|i| BASIS[i] * polys[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directions() -> impl Iterator<Item = Vec3> {
        (0..64).map(|i| {
            // A spiral over the sphere.
            let z = 1.0 - (i as f32 + 0.5) / 32.0;
            let angle = i as f32 * 2.399_963;
            let r = (1.0 - z * z).sqrt();
            Vec3::new(r * angle.cos(), z, r * angle.sin())
        })
    }

    #[test]
    fn a_uniform_white_sky_gives_constant_irradiance_within_a_percent() {
        let white = Panorama::uniform([1.0; 3], 512, 256).expect("a panorama");
        let irradiance = SkyIrradiance::of(&white);
        for n in directions() {
            let e = irradiance.at(n);
            assert!(
                (e - Vec3::ONE).abs().max_element() < 0.01,
                "{n}: {e}, not within 1 % of 1"
            );
        }
        assert_eq!(SkyIrradiance::uniform([1.0; 3]).at(Vec3::Y), Vec3::ONE);
    }

    #[test]
    fn a_linear_sky_gives_the_exact_cosine_irradiance() {
        // L(ω) = 1 + 0.5 ω·d is band 1: its irradiance over π is exactly
        // 1 + (0.5 · 2/3) n·d (the cosine lobe's Â₁ / π = 2/3).
        let d = Vec3::new(0.3, 0.8, -0.52).normalize();
        let width = 256;
        let height = 128;
        let texels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let u = (x as f32 + 0.5) / width as f32;
                let v = (y as f32 + 0.5) / height as f32;
                let w = Panorama::direction(u, v);
                [1.0 + 0.5 * w.dot(d); 3]
            })
            .collect();
        let sky = Panorama::new(width, height, texels).expect("a panorama");
        let irradiance = SkyIrradiance::of(&sky);
        for n in directions() {
            let want = 1.0 + 0.5 * (2.0 / 3.0) * n.dot(d);
            let got = irradiance.at(n).x;
            assert!((got - want).abs() < 0.01, "{n}: {got} {want}");
        }
    }

    #[test]
    fn half_a_sky_lights_the_side_facing_it() {
        // White above the horizon, black below: straight up sees all of
        // it (1), level half (½), straight down none (0) — within the band
        // limit's few percent.
        let sky = Panorama::new(
            64,
            32,
            (0..32)
                .flat_map(|y| std::iter::repeat_n(if y < 16 { [1.0; 3] } else { [0.0; 3] }, 64))
                .collect(),
        )
        .expect("a panorama");
        let irradiance = SkyIrradiance::of(&sky);
        assert!((irradiance.at(Vec3::Y).x - 1.0).abs() < 0.08);
        assert!((irradiance.at(Vec3::X).x - 0.5).abs() < 0.02);
        assert!(irradiance.at(Vec3::NEG_Y).x < 0.08);
        assert_eq!(
            irradiance.scaled(2.0).at(Vec3::X),
            irradiance.at(Vec3::X) * 2.0
        );
        assert_eq!(irradiance.scaled(f32::NAN).at(Vec3::Y), Vec3::ZERO);
    }
}
