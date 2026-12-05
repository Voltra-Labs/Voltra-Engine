//! The ambient an environment's `FromSky` takes from the sky drawn behind.

use fanalor_render::render3d::{EnvironmentMap3D, Lighting3D, SkyLight3D};
use fanalor_render::wgpu;
use fanalor_scene::{Background3D, CameraClear};

/// Lights `lighting` from the sky drawn behind, times `energy` — an
/// environment's `ambient: FromSky`: from the map's irradiance (and so its
/// reflections) for a panorama or a gradient; from the colour behind for
/// the camera's clear — the camera's own colour, else the renderer's
/// `background`. A colour background's colour was taken by the gather.
pub(super) fn light_from_sky(
    lighting: &mut Lighting3D,
    (background, map): (&Background3D, Option<&EnvironmentMap3D>),
    energy: f32,
    camera: CameraClear,
    background_color: wgpu::Color,
) {
    match (background, map) {
        (Background3D::Clear, _) => {
            let behind = match camera {
                CameraClear::Color([r, g, b, _]) => [r, g, b],
                CameraClear::Background => {
                    let c = background_color;
                    [c.r, c.g, c.b].map(|c| c as f32)
                }
            };
            lighting.ambient = behind.map(|c| c * energy);
        }
        (_, Some(map)) => {
            lighting.sky_light = Some(SkyLight3D {
                irradiance: *map.irradiance(),
                energy,
            });
        }
        _ => {}
    }
}
