//! The editor's ground grid, drawn in the 3D pass: a square on y = 0 whose
//! lines are found per pixel, fading with distance.
//!
//! Per pixel rather than as line geometry, as Blender's and Godot's 3D
//! grids are: a line is a pixel wide at any distance and any angle, the
//! lines too dense to tell apart thin out instead of shimmering, and the
//! grid costs one quad whatever its spacing. Depth-tested against the
//! scene and not written, so a mesh standing on the ground hides the
//! grid behind it and nothing drawn later is hidden by the grid.

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::depth::{DEPTH_COMPARE, DEPTH_FORMAT};

/// A ground grid, as the editor's 3D view asks for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid3D {
    /// Metres between two minor lines.
    pub spacing: f32,
    /// How many minor lines a major one spans.
    pub major_every: u32,
    /// The square's centre on the ground, (x, z) metres: where the fade
    /// is measured from.
    pub center: Vec2,
    /// Metres from the centre where the grid has faded to nothing; the
    /// square's half size.
    pub extent: f32,
    /// The lines' colour, linear, straight alpha.
    pub color: [f32; 4],
}

impl Grid3D {
    /// Where the fade starts, as a share of the extent: the inner half is
    /// drawn whole.
    pub const FADE_FROM: f32 = 0.5;
}

/// `grid3d.wgsl`'s `Grid3D`: 48 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct GridUniform {
    params: [f32; 4],
    center: [f32; 4],
    color: [f32; 4],
}

impl GridUniform {
    /// The uniform for `grid`, every number made drawable: a spacing or an
    /// extent that is not positive, or not a number, draws nothing rather
    /// than garbage.
    pub fn new(grid: &Grid3D) -> Self {
        let positive = |v: f32| if v.is_finite() && v > 0.0 { v } else { 0.0 };
        let extent = positive(grid.extent);
        let center = if grid.center.is_finite() {
            grid.center
        } else {
            Vec2::ZERO
        };
        // The lines are found from a major crossing near the centre, so a
        // fragment's distance to them is a small number however far out
        // the grid is.
        let major = positive(grid.spacing) * grid.major_every.max(1) as f32;
        let origin = if major > 0.0 && (center / major).is_finite() {
            (center / major).floor() * major
        } else {
            Vec2::ZERO
        };
        let color = grid
            .color
            .map(|c| if c.is_finite() { c.max(0.0) } else { 0.0 });
        Self {
            params: [
                positive(grid.spacing),
                grid.major_every.max(1) as f32,
                extent * Grid3D::FADE_FROM,
                extent,
            ],
            center: [center.x, center.y, origin.x, origin.y],
            color: [color[0], color[1], color[2], color[3].min(1.0)],
        }
    }

    /// Whether there is anything to draw.
    pub fn draws(&self) -> bool {
        self.params[0] > 0.0 && self.params[3] > 0.0 && self.color[3] > 0.0
    }
}

/// The grid's pipeline and its uniform, made the first time a scene has a
/// grid.
#[derive(Debug)]
pub(super) struct GridPipeline {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl GridPipeline {
    /// The pipeline into `format` at `samples`, its group 0 `frame`.
    pub fn new(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("grid-3d"),
            source: wgpu::ShaderSource::Wgsl(crate::shader::GRID_3D.into()),
        });
        let layout_1 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grid-3d-uniform"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grid-3d"),
            size: size_of::<GridUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grid-3d"),
            layout: &layout_1,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grid-3d-layout"),
            bind_group_layouts: &[Some(frame), Some(&layout_1)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grid-3d"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_grid"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_grid"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // Seen from above and below alike.
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            buffer,
            group,
        }
    }

    /// Writes `uniform` for the next submit.
    pub fn write(&self, queue: &wgpu::Queue, uniform: &GridUniform) {
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(uniform));
    }

    /// Records the grid into `pass`, its group 0 already bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..6, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    use super::*;

    #[test]
    fn the_grid_shader_validates_and_writes_as_webgl2_s_glsl() {
        let source = crate::shader::GRID_3D;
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

    #[test]
    fn the_uniform_is_48_bytes_and_draws_nothing_from_broken_numbers() {
        assert_eq!(size_of::<GridUniform>(), 48);
        let grid = Grid3D {
            spacing: 1.0,
            major_every: 10,
            center: Vec2::new(2.0, -3.0),
            extent: 80.0,
            color: [0.5, 0.5, 0.5, 0.6],
        };
        let uniform = GridUniform::new(&grid);
        assert!(uniform.draws());
        assert_eq!(uniform.params, [1.0, 10.0, 40.0, 80.0]);
        // The origin: the major crossing at or below the centre.
        assert_eq!(uniform.center, [2.0, -3.0, 0.0, -10.0]);
        let far = GridUniform::new(&Grid3D {
            center: Vec2::new(1.0e6 + 3.5, -2.0e6 - 12.0),
            ..grid
        });
        assert_eq!(far.center[2..], [1.0e6, -2.0e6 - 20.0]);
        let offset = Vec2::new(far.center[0] - far.center[2], far.center[1] - far.center[3]);
        assert!(offset.cmpge(Vec2::ZERO).all() && offset.cmplt(Vec2::splat(10.0)).all());
        for broken in [
            Grid3D {
                spacing: f32::NAN,
                ..grid
            },
            Grid3D {
                extent: -1.0,
                ..grid
            },
            Grid3D {
                color: [1.0, 1.0, 1.0, 0.0],
                ..grid
            },
        ] {
            assert!(!GridUniform::new(&broken).draws(), "{broken:?}");
        }
        let odd = GridUniform::new(&Grid3D {
            center: Vec2::INFINITY,
            major_every: 0,
            ..grid
        });
        assert_eq!(odd.center, [0.0; 4]);
        assert_eq!(odd.params[1], 1.0);
    }
}
