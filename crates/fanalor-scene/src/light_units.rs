//! The two ways a project authors 3D light: unitless energy, or physical
//! units converted through one constant.

use fanalor_render::render3d::PHOTOMETRIC_K;

/// How a project's 3D lights are shown and typed — `default.render.ron`'s
/// `light_units`. **Never what is stored**: every light, environment and
/// material keeps its `energy`, so switching rewrites no file and, at the
/// default exposure, changes no pixel.
///
/// Godot 4's `rendering/lights_and_shadows/use_physical_light_units`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum LightUnits {
    /// `energy` as it is, Godot's unitless default — 1 is a usable light —
    /// and every camera exposed at EV100 15.
    #[default]
    Simple,
    /// Lux, lumens and candela, and nits, each `energy · K`
    /// ([`PHOTOMETRIC_K`]); a camera's [`exposure`](crate::Camera3D::exposure)
    /// is read.
    Physical,
}

impl LightUnits {
    /// Whether it is the default, [`Simple`](Self::Simple).
    pub fn is_simple(&self) -> bool {
        *self == Self::Simple
    }
}

/// A photometric quantity a stored `energy` is shown as in physical units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Photometric {
    /// A directional light's illuminance: `energy · K` lux.
    Lux,
    /// A point or spot light's intensity: `energy · K` candela.
    Candela,
    /// A point light's flux, all round: `4π` times its candela.
    PointLumens,
    /// A spot light's flux, Filament's decoupled spot: `π` times its
    /// candela whatever its cone, so widening it lights more, not dimmer.
    SpotLumens,
    /// A sky's or an emissive surface's luminance: `energy · K` nits.
    Nits,
}

impl Photometric {
    /// What one stored unit of energy is in this quantity.
    pub fn per_energy(self) -> f64 {
        let k = f64::from(PHOTOMETRIC_K);
        match self {
            Self::Lux | Self::Candela | Self::Nits => k,
            Self::PointLumens => k * 4.0 * std::f64::consts::PI,
            Self::SpotLumens => k * std::f64::consts::PI,
        }
    }

    /// `energy` in this quantity.
    pub fn from_energy(self, energy: f32) -> f64 {
        f64::from(energy) * self.per_energy()
    }

    /// The energy stored for `value` of this quantity.
    pub fn to_energy(self, value: f64) -> f32 {
        (value / self.per_energy()) as f32
    }

    /// Its unit, as a field's suffix.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Lux => "lx",
            Self::Candela => "cd",
            Self::PointLumens | Self::SpotLumens => "lm",
            Self::Nits => "nt",
        }
    }

    /// `energy` written in this quantity, for a readout or a tool's
    /// answer: `"100000 lx"`.
    pub fn describe(self, energy: f32) -> String {
        let value = self.from_energy(energy);
        if value.abs() >= 100.0 {
            format!("{value:.0} {}", self.unit())
        } else {
            format!("{value:.3} {}", self.unit())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hundred_thousand_lux_is_an_energy_of_2_54() {
        let energy = Photometric::Lux.to_energy(100_000.0);
        assert!((energy - 2.543).abs() < 1e-3, "{energy}");
        assert!((Photometric::Lux.from_energy(energy) - 100_000.0).abs() < 0.01);
    }

    #[test]
    fn lumens_and_candela_differ_by_four_pi_for_a_point_and_pi_for_a_spot() {
        let energy = 0.01;
        let cd = Photometric::Candela.from_energy(energy);
        let point = Photometric::PointLumens.from_energy(energy);
        let spot = Photometric::SpotLumens.from_energy(energy);
        assert!((point / cd - 4.0 * std::f64::consts::PI).abs() < 1e-9);
        assert!((spot / cd - std::f64::consts::PI).abs() < 1e-9);
        // An 800 lm bulb, all round: 63.66 cd.
        let bulb = Photometric::PointLumens.to_energy(800.0);
        assert!((Photometric::Candela.from_energy(bulb) - 63.662).abs() < 1e-2);
    }

    #[test]
    fn conversions_round_trip_and_describe_themselves() {
        for quantity in [
            Photometric::Lux,
            Photometric::Candela,
            Photometric::PointLumens,
            Photometric::SpotLumens,
            Photometric::Nits,
        ] {
            for energy in [0.0f32, 1e-4, 1.0, 2.5, 300.0] {
                let back = quantity.to_energy(quantity.from_energy(energy));
                assert_eq!(back, energy, "{quantity:?} {energy}");
            }
        }
        assert_eq!(Photometric::Lux.describe(1.0), "39322 lx");
        assert_eq!(Photometric::Nits.describe(0.0), "0.000 nt");
        assert!(LightUnits::default().is_simple());
    }
}
