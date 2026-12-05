//! The shadow pass: each cascade's layer cleared and its casters drawn
//! from the light, before the main pass reads them.

use super::cascades::ShadowCascades3D;
use super::casters::ShadowCasters3D;
use super::map::{ShadowMap3D, SHADOW_CLEAR};
use super::settings::MAX_CASCADES;
use crate::render3d::instance::Instance3D;
use crate::render3d::instance_buffer::upload_instances;
use crate::render3d::lighting::FrameUniform3D;
use crate::render3d::surface::{
    AlphaClass, SurfaceBank, SurfaceKey, SurfaceLayouts, SurfacePass, SurfaceVertex,
};

/// How many shots in a row may draw no shadow before the map is let go:
/// a game that turns its shadows off gives its memory back, one that has a
/// shot without them now and then (an overlay of another world) keeps it.
pub const KEEP_IDLE_SHOTS: u32 = 120;

/// What [`ShadowPass3D::record`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowDrawn {
    /// Whether the cascades were drawn: the main pass may read them.
    pub drawn: bool,
    /// Whether the map was made, made again or let go: the frame's group
    /// binding it must be made again.
    pub remade: bool,
}

/// Draws a frame's cascades into its shadow map: owns the map, the shadow
/// pipelines, a frame uniform per cascade and the casters' instances.
#[derive(Debug)]
pub struct ShadowPass3D {
    bank: SurfaceBank,
    /// A frame uniform and its group per cascade.
    frames: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    instances: Option<wgpu::Buffer>,
    map: Option<ShadowMap3D>,
    /// Shots since one last drew a shadow.
    idle: u32,
    /// Whether a map past the device's limit was asked for and said.
    oversized: bool,
}

impl ShadowPass3D {
    /// A pass drawing against `layouts`.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        let frames = (0..MAX_CASCADES)
            .map(|_| {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow-frame-3d"),
                    size: size_of::<FrameUniform3D>() as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shadow-frame-3d"),
                    layout: &layouts.shadow_frame,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                });
                (buffer, group)
            })
            .collect();
        Self {
            bank: SurfaceBank::shadow(device, layouts),
            frames,
            instances: None,
            map: None,
            idle: 0,
            oversized: false,
        }
    }

    /// The map the last shadow was drawn into, while it is kept.
    pub fn map(&self) -> Option<&ShadowMap3D> {
        self.map.as_ref()
    }

    /// Draws `shadow`'s cascades — each layer cleared to the far face,
    /// then its casters from `casters` — at `time` seconds (what a
    /// cut-out's `surface()` reads). With no shadow, draws nothing, and
    /// lets the map go after [`KEEP_IDLE_SHOTS`] such shots. A map of
    /// another size, or too few layers, is made anew; cascades fitted for
    /// a map past the device's limit draw nothing, said once.
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        shadow: Option<&ShadowCascades3D>,
        casters: &ShadowCasters3D<'_>,
        time: f32,
    ) -> ShadowDrawn {
        let Some(shadow) = shadow.filter(|s| !s.cascades.is_empty()) else {
            self.idle = self.idle.saturating_add(1);
            let release = self.idle >= KEEP_IDLE_SHOTS && self.map.is_some();
            if release {
                self.map = None;
            }
            return ShadowDrawn {
                drawn: false,
                remade: release,
            };
        };
        self.idle = 0;
        let limit = device.limits().max_texture_dimension_2d;
        if shadow.resolution > limit {
            if !self.oversized {
                self.oversized = true;
                log::error!(
                    "cascades fitted for a {}² shadow map, past this device's {limit}²; no \
                     shadow drawn (fit them to `Renderer::shadow_resolution`; a caller bug)",
                    shadow.resolution
                );
            }
            return ShadowDrawn {
                drawn: false,
                remade: false,
            };
        }
        let count = shadow.cascades.len().min(MAX_CASCADES);
        let fits = self
            .map
            .as_ref()
            .is_some_and(|m| m.resolution() == shadow.resolution && m.layers() >= count);
        let changed = !fits;
        if changed {
            self.map = Some(ShadowMap3D::new(device, shadow.resolution, count as u32));
        }
        let map = self
            .map
            .as_ref()
            .expect("made just above when it did not fit");
        for (cascade, (buffer, _)) in shadow.cascades.iter().zip(&self.frames) {
            let frame = FrameUniform3D::shadow(cascade.view_proj, shadow.direction, time);
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(&frame));
        }
        let instances = upload_instances(
            "shadow-casters-3d",
            device,
            queue,
            &mut self.instances,
            casters.instances,
        );
        self.bank.begin();
        for draw in casters.draws {
            if let Some(key) = key(draw) {
                self.bank.prepare(device, key, draw.material.shader());
            }
        }
        let stride = size_of::<Instance3D>() as wgpu::BufferAddress;
        let total = casters.instances.len() as u32;
        for (at, (_, group)) in self.frames.iter().enumerate().take(count) {
            let Some(layer) = map.layer(at) else {
                continue;
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow-cascade-3d"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: layer,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(SHADOW_CLEAR),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let Some(instances) = instances else {
                continue;
            };
            pass.set_bind_group(0, group, &[]);
            let range = casters.cascades[at].clone();
            let draws = casters
                .draws
                .get(range.start as usize..range.end as usize)
                .unwrap_or_else(|| {
                    log::error!(
                        "cascade {at} names caster draws {range:?} of {}; skipped (a draw list \
                         bug)",
                        casters.draws.len()
                    );
                    &[]
                });
            let mut bound = None;
            for draw in draws {
                let Some(key) = key(draw) else {
                    continue;
                };
                let run = &draw.instances;
                if run.start >= run.end {
                    continue;
                }
                if run.end > total {
                    log::error!(
                        "a caster draw names instances {run:?} of {total}; skipped (a draw list \
                         bug)"
                    );
                    continue;
                }
                if bound != Some(key) {
                    let Some(pipeline) = self.bank.pipeline(key) else {
                        continue;
                    };
                    pass.set_pipeline(pipeline);
                    bound = Some(key);
                }
                pass.set_bind_group(1, draw.material.bind_group(), &[]);
                pass.set_vertex_buffer(0, draw.mesh.vertices().slice(..));
                pass.set_vertex_buffer(
                    1,
                    instances.slice(u64::from(run.start) * stride..u64::from(run.end) * stride),
                );
                pass.set_index_buffer(draw.mesh.indices().slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..draw.mesh.index_count(), 0, 0..run.end - run.start);
            }
        }
        ShadowDrawn {
            drawn: true,
            remade: changed,
        }
    }
}

/// The shadow pipeline `draw` casts through; `None` for a blended surface,
/// which casts nothing (the scene side leaves it out; said if it does not).
fn key(draw: &crate::render3d::MeshDraw3D<'_>) -> Option<SurfaceKey> {
    let alpha = draw.material.alpha();
    if alpha == AlphaClass::Blend {
        log::error!("a blended surface among the shadow casters; skipped (a draw list bug)");
        return None;
    }
    Some(SurfaceKey {
        shader: draw.material.shader().revision(),
        vertex: SurfaceVertex::Plain,
        alpha,
        double_sided: draw.material.double_sided(),
        winding: draw.winding,
        pass: SurfacePass::Shadow,
    })
}
