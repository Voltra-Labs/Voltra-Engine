//! What a 3D camera shows where no mesh is drawn.

use fanalor_assets::AssetPath;
use fanalor_render::render3d::SkyGradient;
use serde::{Deserialize, Serialize};

/// What a 3D camera shows where no mesh is drawn: Godot's environment
/// background modes. Colours are linear RGB in the light units' energy (a
/// luminance over K), so past 1 is brighter than the default exposure's
/// white.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub enum Background3D {
    /// The camera's clear colour: the renderer's background, or the
    /// camera's own `clear`.
    #[default]
    Clear,
    /// One colour every way.
    Color([f32; 3]),
    /// A sky of three colours by elevation, blended linearly in the angle:
    /// `top` straight up, `horizon` level, `bottom` straight down.
    Gradient {
        /// Straight up.
        top: [f32; 3],
        /// Level with the eye, every way round.
        horizon: [f32; 3],
        /// Straight down.
        bottom: [f32; 3],
    },
    /// An equirectangular Radiance `.hdr` all around — its centre down
    /// −Z, its top straight up — at its own radiance. With the ambient
    /// `FromSky` it lights too: its irradiance and its reflections.
    Panorama {
        /// The file, under the asset root.
        path: AssetPath,
    },
}

impl Background3D {
    /// A daylight sky, Godot's procedural sky's colours: what the inspector
    /// starts a gradient from.
    pub const DAYLIGHT: Self = Self::Gradient {
        top: [0.385, 0.454, 0.55],
        horizon: [0.646, 0.656, 0.67],
        bottom: [0.2, 0.169, 0.133],
    };

    pub(super) fn is_clear(&self) -> bool {
        *self == Self::Clear
    }

    /// The gradient the renderer draws, if it is one.
    pub fn sky(&self) -> Option<SkyGradient> {
        match *self {
            Self::Gradient {
                top,
                horizon,
                bottom,
            } => Some(SkyGradient {
                top,
                horizon,
                bottom,
            }),
            Self::Clear | Self::Color(_) | Self::Panorama { .. } => None,
        }
    }

    /// What a colour of it the renderer cannot draw makes of it, if
    /// anything: drawn as black there.
    pub fn problem(&self) -> Option<&'static str> {
        let bad = |c: &[f32; 3]| !c.iter().all(|c| c.is_finite() && *c >= 0.0);
        let broken = match self {
            Self::Clear | Self::Panorama { .. } => false,
            Self::Color(c) => bad(c),
            Self::Gradient {
                top,
                horizon,
                bottom,
            } => bad(top) || bad(horizon) || bad(bottom),
        };
        broken.then_some("a background colour is negative or not a number; drawn black there")
    }
}
