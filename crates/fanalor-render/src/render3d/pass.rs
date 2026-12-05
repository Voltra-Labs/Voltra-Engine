//! The 3D pass: one depth-tested, instanced draw of a [`Scene3D`] into a
//! shot's [`Targets3D`].

use super::depth::DEPTH_CLEAR;
use super::frame_group::frame_group;
use super::grid::{GridPipeline, GridUniform};
use super::hdr::Hdr3D;
use super::instance_buffer::upload_instances;
use super::lighting::{FrameUniform3D, Lighting3D, LightsUniform3D, Sky3D};
use super::scene::Scene3D;
use super::shadow::{ShadowMap3D, ShadowPass3D};
use super::sky::SkyPipeline;
use super::sky_light::EnvironmentMap3D;
use super::surface::{SurfaceBank, SurfaceLayouts};
use super::targets::Targets3D;

mod draws;

use draws::{draw_meshes, key, Between};

/// Records a [`Scene3D`]: its shadow's cascades first ([`ShadowPass3D`]),
/// then clears colour and depth, uploads the view, the lights and the
/// instances, then one instanced draw per [`MeshDraw3D`], each through its
/// material's pipeline variant — the sky, when there is one, after the
/// opaque and masked and before the blended, and the editor's grid after
/// it — lit by the scene's environment map when it has one.
///
/// Owns what persists between frames — the surface pipelines, the sky's,
/// the shadow pass and its map, the frame's uniforms and the instance
/// buffer (grown, never shrunk); the targets are
/// the shot's, the materials and the environment map the caller's. Every call writes its buffers
/// before its own submit, so one pass serves one shot per submit
/// (`Queue::write_buffer` lands at the next submit, for every draw of it).
#[derive(Debug)]
pub struct Pass3D {
    bank: SurfaceBank,
    frame_buffer: wgpu::Buffer,
    lights_buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    /// The environment map `frame_group` binds, by id.
    bound_sky: Option<u64>,
    /// The group bound before, by its map's id, kept so two shots a frame
    /// on two maps swap groups instead of making one each; dropped with
    /// the shadow map it binds.
    spare_group: Option<(Option<u64>, wgpu::BindGroup)>,
    /// Whether a panorama sky with no environment map was said.
    panorama_warned: bool,
    /// What group 0 and the shadow pass are made against: the frame's
    /// layout the sky is built with too, the shadow sampler, the map bound
    /// when there is no shadow.
    layouts: SurfaceLayouts,
    shadow: ShadowPass3D,
    /// Made the first time a scene has a sky.
    sky: Option<SkyPipeline>,
    /// Made the first time a scene has a grid.
    grid: Option<GridPipeline>,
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
        let frame_group = frame_group(device, layouts, &frame_buffer, &lights_buffer, None, None);
        Self {
            bank,
            frame_buffer,
            lights_buffer,
            frame_group,
            bound_sky: None,
            spare_group: None,
            panorama_warned: false,
            layouts: layouts.clone(),
            shadow: ShadowPass3D::new(device, layouts),
            sky: None,
            grid: None,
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
        let environment = scene.environment;
        let sky_id = environment.map(EnvironmentMap3D::id);
        if shadow.remade {
            self.spare_group = None;
        }
        if shadow.remade || sky_id != self.bound_sky {
            let group = match self.spare_group.take() {
                Some((id, group)) if id == sky_id && !shadow.remade => group,
                _ => frame_group(
                    device,
                    &self.layouts,
                    &self.frame_buffer,
                    &self.lights_buffer,
                    self.shadow.map(),
                    environment,
                ),
            };
            let previous = std::mem::replace(&mut self.frame_group, group);
            if !shadow.remade {
                self.spare_group = Some((self.bound_sky, previous));
            }
            self.bound_sky = sky_id;
        }
        // A panorama is drawn from the map; with none there is nothing to
        // draw (a caller bug, said once).
        let unmapped =
            matches!(scene.lighting.sky, Some(Sky3D::Panorama { .. })) && environment.is_none();
        if unmapped && !self.panorama_warned {
            self.panorama_warned = true;
            log::error!("a panorama sky with no environment map; no sky drawn (a caller bug)");
        }
        let last_level = environment.map(EnvironmentMap3D::last_level);
        let clear = [scene.clear.r, scene.clear.g, scene.clear.b, scene.clear.a].map(|c| c as f32);
        let frame = FrameUniform3D::new(&scene.view, &scene.lighting, clear, scene.time)
            .with_sky_cube(last_level.unwrap_or(0.0));
        queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame));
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
        let lights = lights
            .with_sky_cube(last_level)
            .with_cascade_tint(scene.overlay.cascade_tint);
        queue.write_buffer(&self.lights_buffer, 0, bytemuck::bytes_of(&lights));
        let drawn_sky = scene.lighting.sky.filter(|_| !unmapped);
        if drawn_sky.is_some() && self.sky.is_none() {
            let hdr = self.hdr();
            self.sky = Some(SkyPipeline::new(
                device,
                (&self.layouts.frame, &self.layouts.sky.panorama),
                hdr.format,
                hdr.samples,
            ));
        }
        let grid = scene
            .overlay
            .grid
            .map(|grid| GridUniform::new(&grid))
            .filter(GridUniform::draws);
        if let Some(uniform) = &grid {
            let hdr = self.hdr();
            let pipeline = self.grid.get_or_insert_with(|| {
                GridPipeline::new(device, &self.layouts.frame, hdr.format, hdr.samples)
            });
            pipeline.write(queue, uniform);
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
        let panorama = match (drawn_sky, environment) {
            (Some(Sky3D::Panorama { .. }), Some(map)) => map.sky_group(),
            _ => &self.layouts.sky.no_panorama,
        };
        let sky = drawn_sky
            .and(self.sky.as_ref())
            .map(|pipeline| (pipeline, panorama));
        let between = Between {
            sky,
            grid: grid.and(self.grid.as_ref()),
        };
        draw_meshes(&mut pass, &self.bank, scene, instances, &between);
    }
}
