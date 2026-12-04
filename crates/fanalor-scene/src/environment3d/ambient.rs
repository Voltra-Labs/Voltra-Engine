//! Where a 3D world's ambient light comes from: a colour, or the sky.

use serde::{Deserialize, Deserializer, Serialize};

/// The light a surface facing away from every light is lit by — Godot's
/// `ambient_light_source`, its Color and Sky modes. Written as a colour
/// tuple, `(0.1, 0.1, 0.1)`, as every file before stage 141 has it, or as
/// `FromSky`; anything else is refused as "expected (r, g, b) or
/// FromSky", not serde's word for an untagged enum.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(into = "AmbientFile")]
pub enum Ambient3D {
    /// A uniform sky's light, linear RGB in the light units' energy: the
    /// diffuse it gives a white surface, before occlusion.
    Color([f32; 3]),
    /// The background's own light. A panorama — or a gradient — lights
    /// with its irradiance and its reflections (image-based light); a
    /// colour background with its colour; the camera's clear with the
    /// renderer's background colour.
    FromSky,
}

impl Ambient3D {
    /// The colour, if it is one.
    pub fn color(&self) -> Option<[f32; 3]> {
        match *self {
            Self::Color(c) => Some(c),
            Self::FromSky => None,
        }
    }
}

impl<'de> Deserialize<'de> for Ambient3D {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // An untagged enum's own error names neither form: say both.
        AmbientFile::deserialize(deserializer)
            .map(Self::from)
            .map_err(|_| serde::de::Error::custom("an ambient: expected (r, g, b) or FromSky"))
    }
}

/// How it is written: a bare tuple for a colour, so a file from before
/// `FromSky` reads unchanged, and the word for the sky.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum AmbientFile {
    Color([f32; 3]),
    Sky(SkyWord),
}

#[derive(Serialize, Deserialize)]
enum SkyWord {
    FromSky,
}

impl From<AmbientFile> for Ambient3D {
    fn from(file: AmbientFile) -> Self {
        match file {
            AmbientFile::Color(c) => Self::Color(c),
            AmbientFile::Sky(SkyWord::FromSky) => Self::FromSky,
        }
    }
}

impl From<Ambient3D> for AmbientFile {
    fn from(ambient: Ambient3D) -> Self {
        match ambient {
            Ambient3D::Color(c) => Self::Color(c),
            Ambient3D::FromSky => Self::Sky(SkyWord::FromSky),
        }
    }
}
