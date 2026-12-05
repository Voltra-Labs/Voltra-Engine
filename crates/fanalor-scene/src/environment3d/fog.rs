//! Fog between the eye and what it sees.

use fanalor_render::render3d::Fog;
use serde::{Deserialize, Serialize};

/// Fog: one medium filling the world, denser below `height` — Filament's
/// height fog, integrated exactly from the eye to each point (see
/// [`Fog`](fanalor_render::render3d::Fog)). `height_falloff` 0 is plain
/// distance fog; `sky_tint` lets the sky behind a distant thing colour the
/// fog it fades into (Godot's aerial perspective).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fog3D {
    /// What a distant thing fades to, linear RGB in the light units'
    /// energy. Godot's default fog colour.
    pub color: [f32; 3],
    /// How thick it is at `height`, per metre: at 0.01, the default
    /// (Godot's), half the light is gone in some 69 m.
    pub density: f32,
    /// The height, in metres, at which it is `density` thick.
    pub height: f32,
    /// How fast it thins with height, per metre: 0, the default, the same
    /// everywhere.
    pub height_falloff: f32,
    /// How much of the sky's colour, along the way the eye looks, replaces
    /// `color`: 0 (the default) none, 1 all — distant things fade into the
    /// sky behind them.
    pub sky_tint: f32,
}

impl Default for Fog3D {
    fn default() -> Self {
        Self {
            color: [0.518, 0.553, 0.608],
            density: 0.01,
            height: 0.0,
            height_falloff: 0.0,
            sky_tint: 0.0,
        }
    }
}

impl Fog3D {
    /// The fog the renderer draws.
    pub fn fog(&self) -> Fog {
        Fog {
            color: self.color,
            density: self.density,
            height: self.height,
            height_falloff: self.height_falloff,
            sky_tint: self.sky_tint,
        }
    }

    /// What a number of it the renderer cannot draw makes of it, if
    /// anything: drawn as none of that number.
    pub fn problem(&self) -> Option<&'static str> {
        let all = [
            self.color[0],
            self.color[1],
            self.color[2],
            self.density,
            self.height_falloff,
            self.sky_tint,
        ];
        (!all.iter().all(|v| v.is_finite() && *v >= 0.0) || !self.height.is_finite())
            .then_some("a fog number is negative or not a number; drawn as 0")
    }
}
