//! What surrounds the 3D world: its ambient light, the background drawn
//! where nothing else is, and the fog.

mod background;
mod fog;
#[cfg(test)]
mod tests;

pub use background::Background3D;
pub use fog::Fog3D;

use serde::{Deserialize, Serialize};

/// The 3D world's surroundings: Godot's `WorldEnvironment`. On a camera's
/// entity it is that camera's; on any other entity it is the world's, used
/// by every camera without its own — with several, the one on the lowest
/// entity index, the rest warned about once. With none, the default.
///
/// Stage 141 adds a sky that lights (a panorama, and an ambient taken from
/// it).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Environment3D {
    /// A uniform sky's light, linear RGB in the light units' energy: the
    /// diffuse it gives a white surface, before occlusion. Lights a surface
    /// facing away from every light. The default, a dim grey of 0.1, is not
    /// written.
    #[serde(default = "dim", skip_serializing_if = "is_dim")]
    pub ambient: [f32; 3],
    /// What `ambient` is multiplied by — Godot's `ambient_light_energy`. 1,
    /// the default, is not written.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub ambient_energy: f32,
    /// What is drawn where no mesh is. `Clear`, the default and not
    /// written, is the camera's clear colour, as before there was a sky.
    #[serde(default, skip_serializing_if = "Background3D::is_clear")]
    pub background: Background3D,
    /// Fog between the eye and what it sees; `None`, the default and not
    /// written, is clear air.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fog: Option<Fog3D>,
}

fn dim() -> [f32; 3] {
    [Environment3D::DEFAULT_AMBIENT; 3]
}

fn is_dim(ambient: &[f32; 3]) -> bool {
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
            ambient,
            ..Self::default()
        }
    }

    /// The ambient the renderer lights with: the colour times its energy.
    pub fn ambient_light(&self) -> [f32; 3] {
        self.ambient.map(|c| c * self.ambient_energy)
    }

    /// What a number of it the renderer cannot draw makes of it, if
    /// anything: the inspector shows it, the frame warns about it once.
    pub fn problem(&self) -> Option<&'static str> {
        let ambient = self.ambient_light();
        if !ambient.iter().all(|c| c.is_finite() && *c >= 0.0) {
            return Some("the ambient is negative or not a number; drawn as none");
        }
        self.background
            .problem()
            .or_else(|| self.fog.and_then(|fog| fog.problem()))
    }
}
