//! The 3D pass: one depth-tested, instanced draw of a [`Scene3D`] into a
//! shot's [`Targets3D`].

use super::depth::DEPTH_CLEAR;
use super::frame_group::frame_group;
use super::hdr::Hdr3D;
use super::instance_buffer::upload_instances;
use super::lighting::{FrameUniform3D, Lighting3D, LightsUniform3D};
use super::scene::Scene3D;
use super::shadow::{ShadowMap3D, ShadowPass3D};
use super::sky::SkyPipeline;
use super::surface::{SurfaceBank, SurfaceLayouts};
use super::targets::Targets3D;

mod draws;

use draws::{draw_meshes, key};

/// Records a [`Scene3D`]: its shadow's cascades first ([`ShadowPass3D`]),
/// then clears colour and depth, uploads the view, the lights and the
/// instances, then one instanced draw per [`MeshDraw3D`], each through its
/// material's pipeline variant — the sky, when there is one, after the
/// opaque and masked and before the blended.
///
/// Owns what persists between frames — the surface pipelines, the sky's,
/// the shadow pass and its map, the frame's uniforms and the instance
/// buffer (grown, never shrunk); the targets are
/// the shot's, the materials the caller's. Every call writes its buffers
/// before its own submit, so one pass serves one shot per submit
/// (`Queue::write_buffer` lands at the next submit, for every draw of it).
#[derive(Debug)]
pub struct Pass3D {
    bank: SurfaceBank,
    frame_buffer: wgpu::Buffer,
    lights_buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    /// What group 0 and the shadow pass are made against: the frame's
    /// layout the sky is built with too, the shadow sampler, the map bound
    /// when there is no shadow.
    layouts: SurfaceLayouts,
    shadow: ShadowPass3D,
    /// Made the first time a scene has a sky.
    sky: Option<SkyPipeline>,
    instances: Option<wgpu::Buffer>,
}

impl Pass3D {
    /// A pass drawing into targets of `hdr`'s format and samples, its
    /// materials bound against `layouts`.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts, hdr: Hdr3D) -> Self {
        let bank = SurfaceBank::new(device, layouts, hdr.format, hdr.samples);
        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame-3d"),
            size: size_of::<FrameUniform3D>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lights_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lights-3d"),
            size: size_of::<LightsUniform3D>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = frame_group(device, layouts, &frame_buffer, &lights_buffer, None);
        Self {
            bank,
            frame_buffer,
            lights_buffer,
            frame_group,
            layouts: layouts.clone(),
            shadow: ShadowPass3D::new(device, layouts),
            sky: None,
            instances: None,
        }
    }

    /// The format and samples it draws.
    pub fn hdr(&self) -> Hdr3D {
        Hdr3D {
            format: self.bank.format(),
            samples: self.bank.samples(),
        }
    }

    /// How many pipeline variants it holds.
    pub fn pipelines(&self) -> usize {
        self.bank.len()
    }

    /// How many surface shaders it holds modules of.
    pub fn shaders(&self) -> usize {
        self.bank.shaders()
    }

    /// The shadow map the last shot's cascades were drawn into, while it
    /// is kept.
    pub fn shadow_map(&self) -> Option<&ShadowMap3D> {
        self.shadow.map()
    }

    /// Records `scene` into `targets`, made for [`hdr`](Self::hdr): colour
    /// cleared to `scene.clear` and resolved when multisampled, depth
    /// cleared to the far plane.
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets3D,
        scene: &Scene3D<'_>,
    ) {
        if targets.hdr() != self.hdr() {
            log::error!(
                "3D targets of {:?} drawn by a pass for {:?}; skipped (a renderer bug)",
                targets.hdr(),
                self.hdr()
            );
            return;
        }
        let shadow = self.shadow.record(
            device,
            queue,
            encoder,
            scene.lighting.shadow.as_ref(),
            &scene.casters,
            scene.time,
        );
        if shadow.remade {
            self.frame_group = frame_group(
                device,
                &self.layouts,
                &self.frame_buffer,
                &self.lights_buffer,
                self.shadow.map(),
            );
        }
        let clear = [scene.clear.r, scene.clear.g, scene.clear.b, scene.clear.a].map(|c| c as f32);
        queue.write_buffer(
            &self.frame_buffer,
            0,
            bytemuck::bytes_of(&FrameUniform3D::new(
                &scene.view,
                &scene.lighting,
                clear,
                scene.time,
            )),
        );
        // Cascades that were not drawn are not read: the map bound may be
        // another shot's.
        let lights = if shadow.drawn || scene.lighting.shadow.is_none() {
            LightsUniform3D::new(&scene.lighting)
        } else {
            LightsUniform3D::new(&Lighting3D {
                shadow: None,
                ..scene.lighting.clone()
            })
        };
        queue.write_buffer(&self.lights_buffer, 0, bytemuck::bytes_of(&lights));
        if scene.lighting.sky.is_some() && self.sky.is_none() {
            let hdr = self.hdr();
            self.sky = Some(SkyPipeline::new(
                device,
                &self.layouts.frame,
                hdr.format,
                hdr.samples,
            ));
        }
        let instances = upload_instances(
            "instances-3d",
            device,
            queue,
            &mut self.instances,
            scene.instances,
        );
        self.bank.begin();
        for draw in scene.draws {
            self.bank.prepare(device, key(draw), draw.material.shader());
        }

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pass-3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.color(),
                depth_slice: None,
                resolve_target: targets.resolve(),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(scene.clear),
                    // Resolved, the samples are read by nothing.
                    store: if targets.resolve().is_some() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: targets.depth(),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                    // Nothing after the pass reads it yet.
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.frame_group, &[]);
        let sky = scene.lighting.sky.and(self.sky.as_ref());
        draw_meshes(&mut pass, &self.bank, scene, instances, sky);
    }
}
