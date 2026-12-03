//! The split sum's BRDF table: what a surface's GGX lobe reflects of a
//! prefiltered environment, by `n·v` and roughness — Karis's scale A and
//! bias B, `E = f0·A + B`. Made on the CPU once per renderer and uploaded
//! as `Rg16Float`.

use glam::Vec3;

use super::half::to_f16;
use crate::render3d::surface::brdf::{v_smith_ggx_correlated, MIN_ROUGHNESS};

/// Texels a side: `n·v` across, perceptual roughness down, each at its
/// texel's centre. The function is smooth: filtered bilinearly between
/// 32 texels it is within 0.01 of itself above `n·v` 0.05 (pinned), and
/// 1 024 texels of 1 024 samples are made in some 20 ms.
pub const BRDF_TABLE_SIZE: u32 = 32;

/// GGX samples a texel: Hammersley points, importance-sampled, within
/// 0.005 of a brute-force quadrature (pinned); 256 were 0.016 off.
const SAMPLES: u32 = 1024;

/// The format the table is uploaded in. Sampled and filtered on every
/// backend, WebGL2 included — only drawing into it needs
/// `EXT_color_buffer_float`, which a table made on the CPU never asks.
pub const BRDF_TABLE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// Karis's `(A, B)` for a surface seen at `n_dot_v` with perceptual
/// `roughness` (floored at Filament's [`MIN_ROUGHNESS`], as the shader
/// floors it): ∫ GGX · Smith · `n·l` over the hemisphere, split by
/// Schlick's `(1 − v·h)⁵` into what f0 scales and what it does not.
pub fn dfg(n_dot_v: f32, roughness: f32) -> [f32; 2] {
    let n_dot_v = n_dot_v.clamp(1.0e-4, 1.0);
    let roughness = roughness.clamp(MIN_ROUGHNESS, 1.0);
    let a = roughness * roughness;
    // n is +Z; v in the xz plane.
    let v = Vec3::new((1.0 - n_dot_v * n_dot_v).sqrt(), 0.0, n_dot_v);
    let (mut scale, mut bias) = (0.0f32, 0.0f32);
    for i in 0..SAMPLES {
        let (u1, u2) = hammersley(i, SAMPLES);
        let h = importance_sample_ggx(u1, u2, a);
        let v_dot_h = v.dot(h);
        let l = h * (2.0 * v_dot_h) - v;
        let n_dot_l = l.z;
        let n_dot_h = h.z;
        if n_dot_l <= 0.0 || v_dot_h <= 0.0 || n_dot_h <= 0.0 {
            continue;
        }
        // f · n·l / pdf, with pdf = D · n·h / (4 v·h): D cancels.
        let weight =
            v_smith_ggx_correlated(n_dot_v, n_dot_l, a) * 4.0 * n_dot_l * v_dot_h / n_dot_h;
        let fresnel = (1.0 - v_dot_h).powi(5);
        scale += (1.0 - fresnel) * weight;
        bias += fresnel * weight;
    }
    [scale / SAMPLES as f32, bias / SAMPLES as f32]
}

/// The `i`th of `count` Hammersley points: evenly in the first, the
/// radical inverse in base 2 in the second.
pub(crate) fn hammersley(i: u32, count: u32) -> (f32, f32) {
    (
        i as f32 / count as f32,
        i.reverse_bits() as f32 * 2.328_306_4e-10,
    )
}

/// A half vector about +Z drawn from GGX of `a` (roughness squared) by
/// the point `(u1, u2)`: its pdf over `h` is `D(h) · n·h`.
pub(crate) fn importance_sample_ggx(u1: f32, u2: f32, a: f32) -> Vec3 {
    let phi = std::f32::consts::TAU * u1;
    let cos_theta = ((1.0 - u2) / (1.0 + (a * a - 1.0) * u2)).sqrt();
    let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
    Vec3::new(sin_theta * phi.cos(), sin_theta * phi.sin(), cos_theta)
}

/// The table, `n·v` across and roughness down, each texel at its centre's
/// numbers — what the shader samples at `(n·v, roughness)`, clamped.
pub fn brdf_table() -> Vec<[f32; 2]> {
    let size = BRDF_TABLE_SIZE;
    (0..size)
        .flat_map(|y| (0..size).map(move |x| (x, y)))
        .map(|(x, y)| {
            let n_dot_v = (x as f32 + 0.5) / size as f32;
            let roughness = (y as f32 + 0.5) / size as f32;
            dfg(n_dot_v, roughness)
        })
        .collect()
}

/// [`brdf_table`] uploaded: made once per renderer, with the surface
/// layouts, and bound by every frame.
#[derive(Debug, Clone)]
pub struct BrdfTable {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl BrdfTable {
    /// The table computed and uploaded through `queue`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let size = BRDF_TABLE_SIZE;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("brdf-table-3d"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: BRDF_TABLE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let halves: Vec<u16> = brdf_table()
            .iter()
            .flat_map(|[a, b]| [to_f16(*a), to_f16(*b)])
            .collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&halves),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }

    /// The view the surfaces sample.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// The texture: for a test reading it back.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}

#[cfg(test)]
mod tests;
