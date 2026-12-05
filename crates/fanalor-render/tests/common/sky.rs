//! What the sky tests share: panoramas made by hand, an environment map,
//! a texture's texels read back as floats.

use fanalor_render::glam::Vec3;
use fanalor_render::render3d::{half, EnvironmentMap3D, Panorama};
use fanalor_render::wgpu;

use super::Gpu;

/// A `width` × `height` panorama, each texel `radiance` along its
/// centre's direction.
pub fn panorama(width: u32, height: u32, radiance: impl Fn(Vec3) -> [f32; 3]) -> Panorama {
    let texels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| {
            let u = (x as f32 + 0.5) / width as f32;
            let v = (y as f32 + 0.5) / height as f32;
            radiance(Panorama::direction(u, v))
        })
        .collect();
    Panorama::new(width, height, texels).expect("a panorama")
}

/// Red toward +X, blue toward −X: which side a reflection shows.
pub fn red_blue() -> Panorama {
    panorama(128, 64, |d| {
        if d.x >= 0.0 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        }
    })
}

/// `panorama` made into an environment map with a `size`² cube.
pub fn map(gpu: &mut Gpu, panorama: Panorama, size: u32) -> EnvironmentMap3D {
    gpu.renderer.environment_map(&panorama, size)
}

/// The texels of `layer` at `level` of `texture` (`width` × `height` at
/// that level), `channels` half floats each, as floats.
pub fn read_halves(
    gpu: &Gpu,
    texture: &wgpu::Texture,
    (level, layer): (u32, u32),
    (width, height): (u32, u32),
    channels: u32,
) -> Vec<Vec<f32>> {
    let texel = channels * 2;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = (width * texel).div_ceil(align) * align;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read-halves"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("mapped"));
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("polled");
    let bytes = slice.get_mapped_range().expect("the range was mapped");
    let mut out = Vec::new();
    for row in 0..height {
        let start = (row * padded) as usize;
        for x in 0..width {
            let at = start + (x * texel) as usize;
            out.push(
                (0..channels as usize)
                    .map(|c| {
                        half::from_f16(u16::from_le_bytes([
                            bytes[at + c * 2],
                            bytes[at + c * 2 + 1],
                        ]))
                    })
                    .collect(),
            );
        }
    }
    out
}
