//! What a 3D frame shows behind everything, and the light a sky gives.

use super::environment::SkyGradient;
use crate::render3d::sky_light::SkyIrradiance;

/// The sky drawn where nothing else is: a gradient, or the panorama of the
/// frame's [`EnvironmentMap3D`](crate::render3d::EnvironmentMap3D).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sky3D {
    /// Three colours by elevation.
    Gradient(SkyGradient),
    /// The scene's environment map's panorama, times `energy` — drawn
    /// only with a map ([`Scene3D::environment`](crate::render3d::Scene3D::environment)).
    Panorama {
        /// What the panorama's radiance is multiplied by.
        energy: f32,
    },
}

impl From<SkyGradient> for Sky3D {
    fn from(gradient: SkyGradient) -> Self {
        Self::Gradient(gradient)
    }
}

impl Sky3D {
    /// The gradient, if it is one.
    pub fn gradient(&self) -> Option<SkyGradient> {
        match self {
            Self::Gradient(gradient) => Some(*gradient),
            Self::Panorama { .. } => None,
        }
    }
}

/// The ambient taken from a sky: its diffuse harmonics and the energy its
/// light — diffuse and the specular cube alike — is multiplied by. With
/// the scene's [`EnvironmentMap3D`](crate::render3d::EnvironmentMap3D) the
/// cube lights the specular; without, the harmonics along the reflection
/// do, through Karis's fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyLight3D {
    /// The sky's diffuse light at energy 1.
    pub irradiance: SkyIrradiance,
    /// What its light is multiplied by: the environment's
    /// `ambient_energy`, as `ambient: FromSky` lights by it (core passes
    /// `Environment3D::sky_ambient()`). The background is drawn at the
    /// file's radiance; a sky has no energy of its own yet.
    pub energy: f32,
}

impl SkyLight3D {
    /// The energy, made 0 if negative or not a number.
    pub fn sane_energy(&self) -> f32 {
        if self.energy.is_finite() {
            self.energy.max(0.0)
        } else {
            0.0
        }
    }
}
