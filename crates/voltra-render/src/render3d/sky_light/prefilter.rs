//! The specular cube's prefilter: each face of each mip drawn by a
//! fragment pass from the panorama — a separate source texture — into the
//! cube, a separate target. WebGL2 has no compute, and GL cannot sample a
//! texture it is drawing into.

use glam::Vec3;

use super::brdf_table::{hammersley, importance_sample_ggx};
use crate::render3d::surface::brdf::MIN_ROUGHNESS;

/// GGX samples a texel of a rough mip: few, as each reads the panorama at
/// the level its share of the lobe covers (Křivánek and Colbert's filtered
/// importance sampling), so 128 blur smoothly where a sharp read would need
/// thousands. 64 left roughness 1 4.5 % off the exact irradiance of a
/// smooth sky; 128 leave 1.9 % (pinned under 5 %).
pub const PREFILTER_SAMPLES: usize = 128;

/// Bytes of one pass's uniform: its numbers, then the samples.
const UNIFORM_SIZE: u64 = 16 + 16 * PREFILTER_SAMPLES as u64;

/// How many mips a `size`² cube is prefiltered into: down to 8² — a
/// rough enough lobe holds nothing finer — and at least one. A mip's
/// perceptual roughness is its level over the last
/// ([`mip_roughness`]).
pub fn cube_mips(size: u32) -> u32 {
    (size.max(1).ilog2().saturating_sub(2)).max(1)
}

/// The perceptual roughness mip `level` of `mips` holds: 0 at the first,
/// 1 at the last, linear between — what the shader's
/// `roughness · (mips − 1)` reads back.
pub fn mip_roughness(level: u32, mips: u32) -> f32 {
    if mips <= 1 {
        0.0
    } else {
        level as f32 / (mips - 1) as f32
    }
}

/// One pass's uniform: the face, how many samples (0 a plain copy), the
/// copy's source level; then each sample's half vector about the normal
/// (xyz) and the panorama level it reads (w).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct PrefilterUniform {
    params: [f32; 4],
    samples: [[f32; 4]; PREFILTER_SAMPLES],
}

impl PrefilterUniform {
    /// Face `face` of a `size`² mip of `roughness`, read from a panorama
    /// whose level 0 has `source_texels` texels and `source_mips` levels.
    pub(super) fn new(
        face: u32,
        size: u32,
        roughness: f32,
        source_texels: f32,
        source_mips: u32,
    ) -> Self {
        let max_level = source_mips.saturating_sub(1) as f32;
        // The mean solid angle of a panorama texel; equirectangular texels
        // shrink toward the poles, so it reads them a little sharp there.
        let source_angle = 4.0 * std::f32::consts::PI / source_texels.max(1.0);
        let level =
            |solid_angle: f32| (0.5 * (solid_angle / source_angle).log2()).clamp(0.0, max_level);
        let mut uniform = Self {
            params: [face as f32, 0.0, 0.0, 0.0],
            samples: [[0.0; 4]; PREFILTER_SAMPLES],
        };
        if roughness <= 0.0 {
            // A mirror: the texel's own share of the sphere, read once.
            let texel = 4.0 * std::f32::consts::PI / (6.0 * (size.max(1) as f32).powi(2));
            uniform.params[2] = level(texel);
            return uniform;
        }
        uniform.params[1] = PREFILTER_SAMPLES as f32;
        let a = roughness.max(MIN_ROUGHNESS).powi(2);
        for (i, sample) in uniform.samples.iter_mut().enumerate() {
            let (u1, u2) = hammersley(i as u32, PREFILTER_SAMPLES as u32);
            let h = importance_sample_ggx(u1, u2, a);
            // With v = n, the pdf of l is D(h) / 4; the sample stands for
            // 1 / (count · pdf) of the sphere — read at that footprint.
            // Not a level up, Colbert's bias: box-filtered equirectangular
            // levels lose a smooth sky's contrast as they grow, and +1 left
            // roughness 1 16 % off the irradiance (+½ 7 %, none 1.9 %).
            let pdf = d_ggx(h.z, a) / 4.0;
            let solid_angle = 1.0 / (PREFILTER_SAMPLES as f32 * pdf.max(1.0e-8));
            let read = level(solid_angle).min(max_level);
            *sample = [h.x, h.y, h.z, read];
        }
        uniform
    }
}

/// GGX's distribution at `n_dot_h` for `a`, roughness squared.
fn d_ggx(n_dot_h: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    a2 / (std::f32::consts::PI * d * d)
}

/// The world direction texel `(s, t)` (each `−1..=1`, `t` down) of cube
/// face `face` faces: the cube lookup's table — +X, −X, +Y, −Y, +Z, −Z —
/// `prefilter3d.wgsl`'s `face_direction`.
pub fn face_direction(face: u32, s: f32, t: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -t, -s),
        1 => Vec3::new(-1.0, -t, s),
        2 => Vec3::new(s, 1.0, t),
        3 => Vec3::new(s, -1.0, -t),
        4 => Vec3::new(s, -t, 1.0),
        _ => Vec3::new(-s, -t, -1.0),
    }
    .normalize()
}

/// The prefilter's pipeline into one cube format, and the group layout
/// its passes bind.
#[derive(Debug)]
pub struct Prefilter {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
}

impl Prefilter {
    /// The pipeline drawing cubes of `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky-prefilter-3d"),
            source: wgpu::ShaderSource::Wgsl(crate::shader::SKY_PREFILTER_3D.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky-prefilter-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky-prefilter-3d"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky-prefilter-3d"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_prefilter"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_prefilter"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            layout,
            format,
        }
    }

    /// The cube format it draws.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Records every face of every mip of `cube` (`size`², `mips` levels,
    /// six layers) from `source` — a panorama of `source_texels` texels at
    /// level 0 and `source_mips` levels — read through `sampler`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        cube: &wgpu::Texture,
        (size, mips): (u32, u32),
        source: &wgpu::TextureView,
        (source_texels, source_mips): (f32, u32),
        sampler: &wgpu::Sampler,
    ) {
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment.max(1));
        let stride = UNIFORM_SIZE.div_ceil(align) * align;
        let passes = u64::from(mips) * 6;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky-prefilter-3d"),
            size: stride * passes,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        for level in 0..mips {
            let roughness = mip_roughness(level, mips);
            let side = (size >> level).max(1);
            for face in 0..6u32 {
                let slot = u64::from(level * 6 + face);
                let uniform =
                    PrefilterUniform::new(face, side, roughness, source_texels, source_mips);
                queue.write_buffer(&buffer, slot * stride, bytemuck::bytes_of(&uniform));
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sky-prefilter-3d"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &buffer,
                                offset: slot * stride,
                                size: wgpu::BufferSize::new(UNIFORM_SIZE),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(source),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(sampler),
                        },
                    ],
                });
                // One face of one level: a 2D view, which GL attaches as
                // that face's own target.
                let target = cube.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("sky-cube-face-3d"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    base_array_layer: face,
                    array_layer_count: Some(1),
                    ..Default::default()
                });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("sky-prefilter-3d"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mips_go_down_to_eight_and_roughness_spans_them() {
        assert_eq!(cube_mips(256), 6);
        assert_eq!(cube_mips(128), 5);
        assert_eq!(cube_mips(16), 2);
        assert_eq!(cube_mips(8), 1);
        assert_eq!(cube_mips(1), 1);
        assert_eq!(mip_roughness(0, 6), 0.0);
        assert_eq!(mip_roughness(5, 6), 1.0);
        assert_eq!(mip_roughness(0, 1), 0.0);
    }

    #[test]
    fn each_face_looks_down_its_axis_with_the_lookup_s_orientation() {
        let axes = [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ];
        for (face, axis) in axes.into_iter().enumerate() {
            assert!(face_direction(face as u32, 0.0, 0.0).abs_diff_eq(axis, 1e-6));
        }
        // +Z's top left (s −1, t −1) is up and to −X; +X's is up and +Z.
        let corner = Vec3::new(-1.0, 1.0, 1.0).normalize();
        assert!(face_direction(4, -1.0, -1.0).abs_diff_eq(corner, 1e-6));
        let corner = Vec3::new(1.0, 1.0, 1.0).normalize();
        assert!(face_direction(0, -1.0, -1.0).abs_diff_eq(corner, 1e-6));
    }

    #[test]
    fn a_mirror_copies_and_a_rough_mip_reads_blurrier_levels() {
        // A 2048 × 1024 panorama into a 256² cube: a mirror texel covers
        // about two panorama texels, a level up.
        let texels = 2048.0 * 1024.0;
        let mirror = PrefilterUniform::new(2, 256, 0.0, texels, 12);
        assert_eq!(mirror.params[0], 2.0);
        assert_eq!(mirror.params[1], 0.0, "no samples: a copy");
        assert!((mirror.params[2] - 0.5 * (texels / (6.0 * 256.0 * 256.0)).log2()).abs() < 1e-4);
        let rough = PrefilterUniform::new(0, 8, 1.0, texels, 12);
        let smooth = PrefilterUniform::new(0, 128, 0.2, texels, 12);
        let mean = |u: &PrefilterUniform| {
            u.samples.iter().map(|s| s[3]).sum::<f32>() / PREFILTER_SAMPLES as f32
        };
        assert!(
            mean(&rough) > mean(&smooth) + 2.0,
            "{} {}",
            mean(&rough),
            mean(&smooth)
        );
        for s in rough.samples.iter().chain(&smooth.samples) {
            assert!((Vec3::new(s[0], s[1], s[2]).length() - 1.0).abs() < 1e-5);
            assert!(s[2] >= 0.0 && (0.0..=11.0).contains(&s[3]), "{s:?}");
        }
        assert_eq!(size_of::<PrefilterUniform>() as u64, UNIFORM_SIZE);
    }

    #[test]
    fn the_prefilter_shader_validates_and_writes_as_webgl2_s_glsl() {
        use wgpu::naga;
        let source = crate::shader::SKY_PREFILTER_3D;
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        crate::shader_check::webgl2(&module, &info).expect("WebGL2 runs it");
        // Its block fits WebGL2's 16 KiB with room to spare.
        let limits = wgpu::Limits::downlevel_webgl2_defaults();
        assert!(UNIFORM_SIZE <= limits.max_uniform_buffer_binding_size);
    }
}
