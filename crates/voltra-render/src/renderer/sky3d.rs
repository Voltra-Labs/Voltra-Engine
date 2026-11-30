//! A 3D sky that lights, as the renderer makes it: an environment map from
//! a panorama, its cube's size within what the device can do.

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
        let compliant = self
            .ctx
            .downlevel()
            .contains(wgpu::DownlevelFlags::compliant());
        let wanted = asked.unwrap_or(if compliant {
            DEFAULT_RADIANCE_SIZE
        } else {
            DOWNLEVEL_RADIANCE_SIZE
        });
        let limit = self.ctx.device().limits().max_texture_dimension_2d;
        let drawn = wanted.clamp(1, limit.max(1));
        if drawn != wanted && self.state3d.radiance_warned.insert(wanted) {
            log::warn!(
                "a {wanted}² sky cube is past this device's {limit}² texture limit; made at \
                 {drawn}²"
            );
        }
        drawn
    }

    /// `panorama` made into an environment map with a `size`² specular
    /// cube ([`radiance_size`](Self::radiance_size)): uploaded — halved
    /// first if past the device's limit — its diffuse projected, its cube
    /// prefiltered and submitted. Made at load and on a hot reload, never
    /// per frame. The cube is `Rgba16Float` where the device can draw it;
    /// where it cannot (WebGL2 without `EXT_color_buffer_float`), 8 bits,
    /// reflections clipped at 1 — said once.
    pub fn environment_map(&mut self, panorama: Panorama, size: u32) -> EnvironmentMap3D {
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
