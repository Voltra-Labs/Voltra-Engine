//! What surrounds the 3D world: its ambient light, the background drawn
//! where nothing else is, and the fog.

mod ambient;
mod background;
mod fog;
#[cfg(test)]
mod tests;

pub use ambient::Ambient3D;
pub use background::Background3D;
pub use fog::Fog3D;

use serde::{Deserialize, Serialize};

/// The 3D world's surroundings: Godot's `WorldEnvironment`. On a camera's
/// entity it is that camera's; on any other entity it is the world's, used
/// by every camera without its own — with several, the one on the lowest
/// entity index, the rest warned about once. With none, the default.
///
/// A panorama background with `ambient: FromSky` is a sky that lights:
/// image-based light from an HDR file (stage 141).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Environment3D {
    /// What lights a surface facing away from every light: a uniform
    /// colour, linear RGB in the light units' energy — the diffuse it gives
    /// a white surface, before occlusion — or the background's own light.
    /// The default, a dim grey of 0.1, is not written.
    #[serde(default = "dim", skip_serializing_if = "is_dim")]
    pub ambient: Ambient3D,
    /// What the ambient is multiplied by, a colour's or the sky's — Godot's
    /// `ambient_light_energy`. 1, the default, is not written.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub ambient_energy: f32,
    /// What is drawn where no mesh is. `Clear`, the default and not
    /// written, is the camera's clear colour, as before there was a sky. A
    /// `Panorama` that will not load is drawn as [`Background3D::DAYLIGHT`],
    /// said once.
    #[serde(default, skip_serializing_if = "Background3D::is_clear")]
    pub background: Background3D,
    /// Fog between the eye and what it sees; `None`, the default and not
    /// written, is clear air.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fog: Option<Fog3D>,
}

fn dim() -> Ambient3D {
    Ambient3D::Color([Environment3D::DEFAULT_AMBIENT; 3])
}

fn is_dim(ambient: &Ambient3D) -> bool {
    *ambient == dim()
}

fn one() -> f32 {
    1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

impl Default for Environment3D {
    fn default() -> Self {
        Self {
            ambient: dim(),
            ambient_energy: one(),
            background: Background3D::Clear,
            fog: None,
        }
    }
}

impl Environment3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Environment3D";

    /// The ambient of a world with no environment: a dim grey, so a mesh
    /// with no light is still seen (Godot's default environment lights by
    /// its clear colour, Bevy's `AmbientLight` by a dim white); an
    /// `Environment3D` with black ambient makes the dark.
    pub const DEFAULT_AMBIENT: f32 = 0.1;

    /// An environment of `ambient`, the rest the default's.
    pub fn with_ambient(ambient: [f32; 3]) -> Self {
        Self {
            ambient: Ambient3D::Color(ambient),
            ..Self::default()
        }
    }

    /// The uniform ambient the renderer lights with: the colour times its
    /// energy — for `FromSky`, a colour background's colour times it.
    /// `None` when the sky lights, or the camera's clear: what only the
    /// frame knows.
    pub fn ambient_light(&self) -> Option<[f32; 3]> {
        let color = match (&self.ambient, &self.background) {
            (Ambient3D::Color(c), _) | (Ambient3D::FromSky, Background3D::Color(c)) => *c,
            (Ambient3D::FromSky, _) => return None,
        };
        Some(color.map(|c| c * self.ambient_energy))
    }

    /// What the sky's light is multiplied by when it lights — the ambient
    /// energy with `FromSky` and a gradient, panorama or the camera's clear
    /// behind; `None` when a colour lights.
    pub fn sky_ambient(&self) -> Option<f32> {
        match (self.ambient, &self.background) {
            (Ambient3D::FromSky, Background3D::Color(_)) | (Ambient3D::Color(_), _) => None,
            (Ambient3D::FromSky, _) => Some(self.ambient_energy),
        }
    }

    /// What a number of it the renderer cannot draw makes of it, if
    /// anything: the inspector shows it, the frame warns about it once.
    pub fn problem(&self) -> Option<&'static str> {
        let ambient = self.ambient_light().unwrap_or([self.ambient_energy; 3]);
        if !ambient.iter().all(|c| c.is_finite() && *c >= 0.0) {
            return Some("the ambient is negative or not a number; drawn as none");
        }
        self.background
            .problem()
            .or_else(|| self.fog.and_then(|fog| fog.problem()))
    }
}
