//! The selection outline: the selected instances drawn through the ID
//! pass into a mask the size of the view, then an edge drawn over the
//! view's picture wherever the mask ends.

use super::ids::IdBuffers;
use super::scene::IdScene3D;
use super::PICK_FORMAT;
use crate::render3d::depth::{DepthTarget, DEPTH_CLEAR};
use crate::render3d::surface::{SurfaceBank, SurfaceLayouts};

mod style;

pub use style::Outline3D;
use style::OutlineUniform;

/// How many uses in a row may outline nothing before the mask is let go:
/// a view with nothing selected gives its memory back.
pub const KEEP_IDLE_OUTLINES: u32 = 120;

/// The mask and its depth, the size of the view they were made for.
#[derive(Debug)]
struct Mask {
    view: wgpu::TextureView,
    depth: DepthTarget,
    size: (u32, u32),
    group: wgpu::BindGroup,
}

/// Draws a selection outline over a 3D view's picture: owns the mask
/// (remade at a new size, let go after [`KEEP_IDLE_OUTLINES`] uses with
/// nothing to outline), the edge pipeline for one picture format, and the
/// ID pass's buffers.
///
/// The mask has a depth of its own, not the view's: a selected mesh behind
/// another is outlined whole, as Unity and Godot outline it, so what is
/// selected is found even when it is hidden.
#[derive(Debug)]
pub struct OutlinePass3D {
    buffers: IdBuffers,
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    mask: Option<Mask>,
    idle: u32,
}

impl OutlinePass3D {
    /// An outline pass drawing over pictures of `format`, its ID pass
    /// bound against `layouts`.
    pub fn new(
        device: &wgpu::Device,
        layouts: &SurfaceLayouts,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("outline-3d-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("outline-3d"),
            source: wgpu::ShaderSource::Wgsl(crate::shader::OUTLINE_3D.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("outline-3d-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("outline-3d"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_outline"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_outline"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline-3d"),
            size: size_of::<OutlineUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffers: IdBuffers::new(device, layouts, "outline-3d-frame"),
            format,
            layout,
            pipeline,
            uniform,
            mask: None,
            idle: 0,
        }
    }

    /// The picture format its edge is drawn into.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Whether its mask is kept: for a test of letting it go.
    pub fn holds_mask(&self) -> bool {
        self.mask.is_some()
    }

    /// Records `scene` — the selected instances, each id
    /// [`Outline3D::PRIMARY`] or [`Outline3D::OTHER`] — into the mask, and
    /// the edge `outline` describes over `output`, `size` pixels, into
    /// `encoder` through `bank` (the ID pass's). With nothing to outline,
    /// draws nothing and counts toward letting the mask go. `false` when
    /// nothing was drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        bank: &mut SurfaceBank,
        scene: &IdScene3D<'_>,
        outline: &Outline3D,
        output: &wgpu::TextureView,
        size: (u32, u32),
    ) -> bool {
        if scene.draws.is_empty() || scene.instances.is_empty() {
            self.idle = self.idle.saturating_add(1);
            if self.idle >= KEEP_IDLE_OUTLINES {
                self.mask = None;
            }
            return false;
        }
        if !scene.is_consistent() {
            log::error!(
                "an outline of {} instances with {} ids; skipped (a caller bug)",
                scene.instances.len(),
                scene.ids.len()
            );
            return false;
        }
        self.idle = 0;
        let size = (size.0.max(1), size.1.max(1));
        if self.mask.as_ref().is_none_or(|m| m.size != size) {
            self.mask = Some(self.make_mask(device, size));
        }
        let mask = self.mask.as_ref().expect("made just above when missing");
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&OutlineUniform::new(outline)),
        );
        self.buffers
            .prepare(device, queue, bank, scene, &scene.view);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("outline-3d-mask"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &mask.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: mask.depth.view(),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.buffers.draw(&mut pass, bank, scene);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("outline-3d-edge"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &mask.group, &[]);
        pass.draw(0..3, 0..1);
        true
    }

    fn make_mask(&self, device: &wgpu::Device, (width, height): (u32, u32)) -> Mask {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("outline-3d-mask"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICK_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("outline-3d"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.uniform.as_entire_binding(),
                },
            ],
        });
        Mask {
            view,
            depth: DepthTarget::new(device, width, height),
            size: (width, height),
            group,
        }
    }
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    #[test]
    fn the_edge_shader_validates_and_writes_as_webgl2_s_glsl() {
        let source = crate::shader::OUTLINE_3D;
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        crate::shader_check::webgl2(&module, &info).expect("WebGL2 runs it");
    }
}
