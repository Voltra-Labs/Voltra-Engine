//! What the sky's light binds against, made once per renderer with the
//! surface layouts: the BRDF table, the samplers, the sky pipeline's
//! panorama group, and what stands in when there is no sky.

use super::brdf_table::BrdfTable;

/// The format a cube stands in with where no sky lights a frame.
const STAND_IN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The sky's half of what every 3D frame binds: group 0's cube, table and
/// sampler (bindings 4–6, [`SurfaceLayouts::frame`](crate::render3d::SurfaceLayouts::frame)),
/// and group 1 of the sky pipeline — the panorama it draws.
///
/// Cheap to clone: every field is reference-counted.
#[derive(Debug, Clone)]
pub struct SkyLayouts {
    /// The sky pipeline's group 1: the panorama (binding 0) and its
    /// sampler (binding 1).
    pub panorama: wgpu::BindGroupLayout,
    /// Reads a panorama: linear between texels and levels, repeating
    /// across (longitude wraps), clamped down (the poles do not).
    pub panorama_sampler: wgpu::Sampler,
    /// Reads the prefiltered cube and the BRDF table: linear between
    /// texels and levels, clamped.
    pub sampler: wgpu::Sampler,
    /// The split sum's table, made once per renderer.
    pub table: BrdfTable,
    /// A 1 × 1 black cube, bound when no sky lights the frame (the light
    /// uniform says so, and it is never read as one).
    pub no_cube: wgpu::TextureView,
    /// Group 1 of the sky pipeline when it draws a gradient: a 1 × 1
    /// black panorama, sampled and not used.
    pub no_panorama: wgpu::BindGroup,
}

impl SkyLayouts {
    /// The layouts on `device`, the table and stand-ins uploaded through
    /// `queue`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let panorama = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky-panorama-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let panorama_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky-panorama"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky-light"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let black = |label, layers, dimension| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: STAND_IN_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &vec![0u8; 4 * layers as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: Some(1),
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: layers,
                },
            );
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some(label),
                dimension: Some(dimension),
                ..Default::default()
            })
        };
        let no_cube = black("no-sky-cube", 6, wgpu::TextureViewDimension::Cube);
        let no_panorama_view = black("no-sky-panorama", 1, wgpu::TextureViewDimension::D2);
        let no_panorama = panorama_group(device, &panorama, &no_panorama_view, &panorama_sampler);
        Self {
            panorama,
            panorama_sampler,
            sampler,
            table: BrdfTable::new(device, queue),
            no_cube,
            no_panorama,
        }
    }
}

/// The sky pipeline's group 1 for `view`, a panorama, read through
/// `sampler`.
pub(super) fn panorama_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sky-panorama"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}
