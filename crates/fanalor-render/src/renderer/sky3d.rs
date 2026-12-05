//! A 3D sky that lights, as the renderer makes it: an environment map from
//! a panorama, its cube's size within what the device can do.

use std::collections::HashSet;

use super::Renderer;
use crate::context::TargetSupport;
use crate::render3d::{EnvironmentMap3D, Panorama, Prefilter};

/// The cube side a sky is prefiltered into natively when the project does
/// not say (`default.render.ron`'s `radiance_size`): Godot's default.
pub const DEFAULT_RADIANCE_SIZE: u32 = 256;

/// The same on a device short of WebGPU's — WebGL2 — where 128² keeps the
/// load-time prefilter and the memory a quarter of it.
pub const DOWNLEVEL_RADIANCE_SIZE: u32 = 128;

impl Renderer {
    /// The cube side a sky is prefiltered into for `asked`: the project's
    /// size, or with none [`DEFAULT_RADIANCE_SIZE`] —
    /// [`DOWNLEVEL_RADIANCE_SIZE`] on a device that is not WebGPU-compliant
    /// (WebGL2) — within the device's `max_texture_dimension_2d`, the cut
    /// said once a size.
    pub fn radiance_size(&mut self, asked: Option<u32>) -> u32 {
        let limit = self.ctx.device().limits().max_texture_dimension_2d;
        let choice = choose_radiance_size(asked, self.ctx.downlevel(), limit);
        warn_cut(&mut self.state3d.radiance_warned, choice, limit);
        choice.drawn
    }

    /// `panorama` made into an environment map with a `size`² specular
    /// cube ([`radiance_size`](Self::radiance_size)): uploaded — halved
    /// first if past the device's limit — its diffuse projected, its cube
    /// prefiltered and submitted: a frame's worth of work, so a caller
    /// keeps the map while its sky is drawn. Borrowed, so a panorama kept
    /// by an asset store is not copied. The cube is `Rgba16Float` where the device can draw it;
    /// where it cannot (WebGL2 without `EXT_color_buffer_float`), 8 bits,
    /// reflections clipped at 1 — said once.
    pub fn environment_map(&mut self, panorama: &Panorama, size: u32) -> EnvironmentMap3D {
        let format = if TargetSupport::renders(&self.ctx.target_support().float) {
            wgpu::TextureFormat::Rgba16Float
        } else {
            if !self.state3d.cube_degraded_warned {
                self.state3d.cube_degraded_warned = true;
                log::warn!(
                    "this device cannot draw into Rgba16Float; a sky's reflections are made in 8 \
                     bits and clip at 1"
                );
            }
            wgpu::TextureFormat::Rgba8Unorm
        };
        let device = self.ctx.device().clone();
        let queue = self.ctx.queue().clone();
        if self
            .state3d
            .prefilter
            .as_ref()
            .is_none_or(|p| p.format() != format)
        {
            self.state3d.prefilter = Some(Prefilter::new(&device, format));
        }
        let layouts = self.surface_layouts().sky.clone();
        let prefilter = self
            .state3d
            .prefilter
            .as_ref()
            .expect("made just above when missing");
        let map = EnvironmentMap3D::new(&device, &queue, &layouts, prefilter, panorama, size);
        if let Some((width, height)) = map.downsampled_from() {
            log::info!(
                "a {width} × {height} sky panorama is past this device's {}² texture limit; \
                 halved to fit",
                device.limits().max_texture_dimension_2d
            );
        }
        map
    }
}

/// A cube side chosen: the one wanted, and the one made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RadianceChoice {
    /// The project's size, or the device's default.
    wanted: u32,
    /// `wanted` within the device's texture limit.
    drawn: u32,
}

/// The cube side for `asked` on a device of `downlevel` capabilities and a
/// `limit`² texture limit: the project's size, else
/// [`DEFAULT_RADIANCE_SIZE`] when the device is WebGPU-compliant and
/// [`DOWNLEVEL_RADIANCE_SIZE`] when not — cut to `limit` (at least 1).
fn choose_radiance_size(
    asked: Option<u32>,
    downlevel: wgpu::DownlevelFlags,
    limit: u32,
) -> RadianceChoice {
    let compliant = downlevel.contains(wgpu::DownlevelFlags::compliant());
    let wanted = asked.unwrap_or(if compliant {
        DEFAULT_RADIANCE_SIZE
    } else {
        DOWNLEVEL_RADIANCE_SIZE
    });
    RadianceChoice {
        wanted,
        drawn: wanted.clamp(1, limit.max(1)),
    }
}

/// Says that `choice` was cut to `limit`, once per size wanted (`warned`
/// keeps those said); whether it said so now.
fn warn_cut(warned: &mut HashSet<u32>, choice: RadianceChoice, limit: u32) -> bool {
    if choice.drawn == choice.wanted || !warned.insert(choice.wanted) {
        return false;
    }
    log::warn!(
        "a {}² sky cube is past this device's {limit}² texture limit; made at {}²",
        choice.wanted,
        choice.drawn
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compliant_device_defaults_to_256_and_a_downlevel_one_to_128() {
        let compliant = wgpu::DownlevelFlags::compliant();
        assert_eq!(choose_radiance_size(None, compliant, 8192).drawn, 256);
        let webgl2 = compliant - wgpu::DownlevelFlags::COMPUTE_SHADERS;
        assert_eq!(choose_radiance_size(None, webgl2, 2048).drawn, 128);
        assert_eq!(
            choose_radiance_size(Some(512), webgl2, 2048).drawn,
            512,
            "the project's size wins"
        );
    }

    #[test]
    fn a_size_past_the_limit_is_cut_and_said_once() {
        let compliant = wgpu::DownlevelFlags::compliant();
        let choice = choose_radiance_size(Some(4096), compliant, 2048);
        assert_eq!(
            choice,
            RadianceChoice {
                wanted: 4096,
                drawn: 2048
            }
        );
        let mut warned = HashSet::new();
        assert!(warn_cut(&mut warned, choice, 2048), "said the first time");
        assert!(!warn_cut(&mut warned, choice, 2048), "not again");
        let within = choose_radiance_size(Some(1024), compliant, 2048);
        assert_eq!(within.drawn, 1024);
        assert!(
            !warn_cut(&mut warned, within, 2048),
            "nothing cut, nothing said"
        );
        assert_eq!(choose_radiance_size(Some(64), compliant, 0).drawn, 1);
    }
}
