//! The automatic exposure's passes: meter the picture, reduce the meter to
//! one texel, adapt the eye's exposure towards it.

use wgpu::util::DeviceExt;

use super::adapted::{AdaptedExposure3D, EXPOSURE_FORMAT};
use super::uniform::ExposureUniform;
use super::AutoSettings;
use crate::shader;

/// The side of the meter's first level, in texels: each texel meters four
/// taps of its share of the picture; four reductions by four take it to
/// one.
pub const LUMINANCE_SIZE: u32 = 256;

/// The meter's levels after the first: a quarter on each side each.
const REDUCED: [u32; 4] = [64, 16, 4, 1];

/// The pipelines, the meter's levels and what they bind: one per renderer,
/// made with the first automatically exposed shot.
#[derive(Debug)]
pub struct AutoExposurePass {
    luminance: wgpu::RenderPipeline,
    reduce: wgpu::RenderPipeline,
    adapt: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// 256², 64², 16², 4², 1²: every shot meters through the same levels,
    /// one after another in the queue.
    levels: Vec<(wgpu::Texture, wgpu::TextureView)>,
}

impl AutoExposurePass {
    /// Builds the passes and the meter's levels on `device`.
    pub fn new(device: &wgpu::Device) -> Self {
        let module = shader::create_module(device, "exposure3d", shader::EXPOSURE_3D);
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("exposure-layout"),
            entries: &[
                texture(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture(3),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("exposure-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: EXPOSURE_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("exposure-uniform"),
            contents: bytemuck::bytes_of(&ExposureUniform::new(&AutoSettings::DEFAULT, 0.0, true)),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("exposure-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let levels = std::iter::once(LUMINANCE_SIZE)
            .chain(REDUCED)
            .map(|side| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("exposure-meter"),
                    size: wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: EXPOSURE_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                (texture, view)
            })
            .collect();
        Self {
            luminance: pipeline("fs_luminance"),
            reduce: pipeline("fs_reduce"),
            adapt: pipeline("fs_adapt"),
            layout,
            uniform,
            sampler,
            levels,
        }
    }

    /// Meters `picture` — a 3D shot's resolved linear HDR picture — and
    /// walks `eye`'s exposure `seconds` towards it as `settings` say, or
    /// starts it at the metered exposure when `reset`. Afterwards
    /// [`eye.latest()`](AdaptedExposure3D::latest) holds this frame's
    /// exposure.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        picture: &wgpu::TextureView,
        eye: &mut AdaptedExposure3D,
        settings: &AutoSettings,
        seconds: f32,
        reset: bool,
    ) {
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&ExposureUniform::new(settings, seconds, reset)),
        );
        let (previous, next) = eye.pair();
        let mut source = picture;
        for (i, (_, level)) in self.levels.iter().enumerate() {
            let pipeline = if i == 0 {
                &self.luminance
            } else {
                &self.reduce
            };
            self.draw(device, encoder, pipeline, source, previous, level);
            source = level;
        }
        self.draw(device, encoder, &self.adapt, source, previous, next);
        eye.swap();
    }

    fn draw(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        source: &wgpu::TextureView,
        previous: &wgpu::TextureView,
        target: &wgpu::TextureView,
    ) {
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exposure-bind-group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(previous),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("exposure-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
