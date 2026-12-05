//! A panorama on the GPU and the light it gives: its image with a chain of
//! mips (what the sky draws and the prefilter reads), its specular cube
//! prefiltered by roughness, and its diffuse harmonics.

use std::sync::atomic::{AtomicU64, Ordering};

use super::half::to_f16;
use super::irradiance::{SkyIrradiance, PROJECTION_WIDTH};
use super::layouts::{panorama_group, SkyLayouts};
use super::panorama::Panorama;
use super::prefilter::{cube_mips, Prefilter};

/// The panorama's format: linear, past one, filterable on every backend
/// (WebGL2 included), and uploaded rather than drawn into.
pub const PANORAMA_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// What each map is told apart by: the frame's group is made again when
/// another is bound.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A sky that lights, ready to draw: made when a panorama is first drawn
/// (and again on a hot reload or a new cube size), or when a gradient
/// that lights changes — each frame, while one is animated — the
/// panorama uploaded with its mips, its irradiance projected from the
/// first of them [`PROJECTION_WIDTH`] wide or less (what
/// `SkyIrradiance::of` answers), and its cube prefiltered on the GPU in
/// the same submit.
#[derive(Debug)]
pub struct EnvironmentMap3D {
    id: u64,
    panorama: wgpu::Texture,
    cube: wgpu::Texture,
    cube_view: wgpu::TextureView,
    size: u32,
    mips: u32,
    irradiance: SkyIrradiance,
    sky_group: wgpu::BindGroup,
    downsampled: Option<(u32, u32)>,
}

impl EnvironmentMap3D {
    /// `panorama` made into a sky: halved first if a side is past the
    /// device's `max_texture_dimension_2d`, uploaded with its mips, its
    /// diffuse projected, its `size`² cube (cut to the device's limit too)
    /// prefiltered by `prefilter` into [`cube_mips`] levels, the cube in
    /// `prefilter`'s format. Submitted through `queue` before it returns.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &SkyLayouts,
        prefilter: &Prefilter,
        panorama: &Panorama,
        size: u32,
    ) -> Self {
        let limit = device.limits().max_texture_dimension_2d;
        let original = (panorama.width(), panorama.height());
        let panorama = panorama.fit_within(limit);
        let downsampled = (original != (panorama.width(), panorama.height())).then_some(original);
        let (source, source_mips, irradiance) = upload(device, queue, &panorama);
        let source_view = source.create_view(&wgpu::TextureViewDescriptor::default());

        let size = size.clamp(1, limit.max(1));
        let mips = cube_mips(size);
        let cube = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sky-cube-3d"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: prefilter.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sky-prefilter-3d"),
        });
        prefilter.record(
            device,
            queue,
            &mut encoder,
            &cube,
            (size, mips),
            &source_view,
            ((panorama.width() * panorama.height()) as f32, source_mips),
            &layouts.panorama_sampler,
        );
        queue.submit([encoder.finish()]);
        let cube_view = cube.create_view(&wgpu::TextureViewDescriptor {
            label: Some("sky-cube-3d"),
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        });
        let sky_group = panorama_group(
            device,
            &layouts.panorama,
            &source_view,
            &layouts.panorama_sampler,
        );
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            panorama: source,
            cube,
            cube_view,
            size,
            mips,
            irradiance,
            sky_group,
            downsampled,
        }
    }

    /// What tells it from every other map made this session.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The prefiltered cube, as the surfaces sample it.
    pub fn cube_view(&self) -> &wgpu::TextureView {
        &self.cube_view
    }

    /// The cube: for a test or a debug view reading a face back.
    pub fn cube(&self) -> &wgpu::Texture {
        &self.cube
    }

    /// The panorama as uploaded (after any halving), level 0 first.
    pub fn panorama(&self) -> &wgpu::Texture {
        &self.panorama
    }

    /// The cube's side, in texels, at its first level.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// How many levels the cube was prefiltered into: level `m` holds
    /// perceptual roughness `m / (mips − 1)`.
    pub fn mips(&self) -> u32 {
        self.mips
    }

    /// The cube's last level, as the shader reads `roughness · last`.
    pub fn last_level(&self) -> f32 {
        self.mips.saturating_sub(1) as f32
    }

    /// The panorama's diffuse light.
    pub fn irradiance(&self) -> &SkyIrradiance {
        &self.irradiance
    }

    /// Group 1 of the sky pipeline: the panorama it draws.
    pub fn sky_group(&self) -> &wgpu::BindGroup {
        &self.sky_group
    }

    /// The size the panorama was before it was halved to fit the device,
    /// if it was.
    pub fn downsampled_from(&self) -> Option<(u32, u32)> {
        self.downsampled
    }

    /// What it holds on the GPU, in bytes: the panorama and the cube, each
    /// with its mips — what a cache of maps budgets by.
    pub fn bytes(&self) -> u64 {
        texture_bytes(&self.panorama) + texture_bytes(&self.cube)
    }
}

/// `texture`'s texels over every mip and layer, in bytes.
fn texture_bytes(texture: &wgpu::Texture) -> u64 {
    let texel = u64::from(texture.format().block_copy_size(None).unwrap_or(8));
    let layers = u64::from(texture.depth_or_array_layers());
    (0..texture.mip_level_count())
        .map(|mip| {
            let width = u64::from((texture.width() >> mip).max(1));
            let height = u64::from((texture.height() >> mip).max(1));
            width * height * layers * texel
        })
        .sum()
}

/// `panorama` as an [`PANORAMA_FORMAT`] texture with every mip down to
/// 1 × 1, each made on the CPU by [`Panorama::halved`]; its level count;
/// and its irradiance, projected from the first level no wider than
/// [`PROJECTION_WIDTH`] — the chain is made once, for both.
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    panorama: &Panorama,
) -> (wgpu::Texture, u32, SkyIrradiance) {
    let (width, height) = (panorama.width(), panorama.height());
    let mips = width.max(height).ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sky-panorama-3d"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: PANORAMA_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut level = std::borrow::Cow::Borrowed(panorama);
    let mut irradiance = None;
    for mip in 0..mips {
        if mip > 0 {
            level = std::borrow::Cow::Owned(level.halved());
        }
        if irradiance.is_none() && level.width() <= PROJECTION_WIDTH {
            irradiance = Some(SkyIrradiance::project(&level));
        }
        let halves: Vec<u16> = level
            .texels()
            .iter()
            .flat_map(|[r, g, b]| [to_f16(*r), to_f16(*g), to_f16(*b), to_f16(1.0)])
            .collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&halves),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(level.width() * 8),
                rows_per_image: Some(level.height()),
            },
            wgpu::Extent3d {
                width: level.width(),
                height: level.height(),
                depth_or_array_layers: 1,
            },
        );
    }
    // The last level is 1 wide, so the projection has been made; the
    // fallback only spells that out.
    let irradiance = irradiance.unwrap_or_else(|| SkyIrradiance::of(panorama));
    (texture, mips, irradiance)
}
