//! What one ID pass binds and draws: its frame uniform, the instances and
//! their ids on the GPU, and the draw loop through the ID bank.

use super::scene::IdScene3D;
use crate::render3d::instance::Instance3D;
use crate::render3d::instance_buffer::upload_instances;
use crate::render3d::lighting::{FrameUniform3D, Lighting3D};
use crate::render3d::surface::{
    SurfaceBank, SurfaceKey, SurfaceLayouts, SurfacePass, SurfaceVertex,
};
use crate::render3d::{MeshDraw3D, View3D};

/// One ID pass's buffers, kept from use to use: a frame uniform and its
/// group (the shadow frame's layout), the instances and their ids (grown,
/// never shrunk).
#[derive(Debug)]
pub(super) struct IdBuffers {
    label: &'static str,
    frame: wgpu::Buffer,
    group: wgpu::BindGroup,
    instances: Option<wgpu::Buffer>,
    ids: Option<wgpu::Buffer>,
}

impl IdBuffers {
    /// Buffers named `label`, bound against `layouts`.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts, label: &'static str) -> Self {
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size_of::<FrameUniform3D>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &layouts.shadow_frame,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        Self {
            label,
            frame,
            group,
            instances: None,
            ids: None,
        }
    }

    /// Writes `scene` seen through `view` (the scene's, or cropped) and
    /// makes every pipeline its draws need in `bank`: before the render
    /// pass that [`draw`](Self::draw)s it begins.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bank: &mut SurfaceBank,
        scene: &IdScene3D<'_>,
        view: &View3D,
    ) {
        let frame = FrameUniform3D::new(view, &Lighting3D::DARK, [0.0; 4], scene.time);
        queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        upload_instances(
            self.label,
            device,
            queue,
            &mut self.instances,
            scene.instances,
        );
        upload_instances(self.label, device, queue, &mut self.ids, scene.ids);
        bank.begin();
        for draw in scene.draws {
            bank.prepare(device, key(draw), draw.material.shader());
        }
    }

    /// Records `scene`'s draws into `pass` through `bank`'s pipelines, as
    /// [`prepare`](Self::prepare)d. A draw naming instances past the
    /// scene's is skipped and said, as the main pass does.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, bank: &SurfaceBank, scene: &IdScene3D<'_>) {
        let (Some(instances), Some(ids)) = (&self.instances, &self.ids) else {
            return;
        };
        pass.set_bind_group(0, &self.group, &[]);
        let stride = size_of::<Instance3D>() as wgpu::BufferAddress;
        let id_stride = size_of::<u32>() as wgpu::BufferAddress;
        let count = scene.instances.len() as u32;
        let mut bound = None;
        for draw in scene.draws {
            let range = &draw.instances;
            if range.start >= range.end {
                continue;
            }
            if range.end > count {
                log::error!(
                    "an ID pass draw names instances {range:?} of {count}; skipped (a draw list \
                     bug)"
                );
                continue;
            }
            let key = key(draw);
            if bound != Some(key) {
                let Some(pipeline) = bank.pipeline(key) else {
                    continue;
                };
                pass.set_pipeline(pipeline);
                bound = Some(key);
            }
            pass.set_bind_group(1, draw.material.bind_group(), &[]);
            pass.set_vertex_buffer(0, draw.mesh.vertices().slice(..));
            let (start, end) = (u64::from(range.start), u64::from(range.end));
            pass.set_vertex_buffer(1, instances.slice(start * stride..end * stride));
            pass.set_vertex_buffer(2, ids.slice(start * id_stride..end * id_stride));
            pass.set_index_buffer(draw.mesh.indices().slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..draw.mesh.index_count(), 0, 0..range.end - range.start);
        }
    }
}

/// The ID pipeline `draw` is drawn with.
fn key(draw: &MeshDraw3D<'_>) -> SurfaceKey {
    SurfaceKey {
        shader: draw.material.shader().revision(),
        vertex: SurfaceVertex::Plain,
        alpha: draw.material.alpha(),
        double_sided: draw.material.double_sided(),
        winding: draw.winding,
        pass: SurfacePass::Id,
    }
}
