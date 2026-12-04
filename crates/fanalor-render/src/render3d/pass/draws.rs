//! The main pass's draws: each mesh draw through its material's pipeline,
//! the sky and the editor's grid between the opaque and the blended.

use super::super::grid::GridPipeline;
use super::super::instance::Instance3D;
use super::super::scene::Scene3D;
use super::super::sky::SkyPipeline;
use super::super::surface::{AlphaClass, SurfaceBank, SurfaceKey, SurfacePass, SurfaceVertex};
use super::super::MeshDraw3D;

/// What is drawn between the opaque and masked draws and the blended:
/// the sky (its pipeline and its panorama group), then the grid — each
/// when there is one.
pub(super) struct Between<'a> {
    pub sky: Option<(&'a SkyPipeline, &'a wgpu::BindGroup)>,
    pub grid: Option<&'a GridPipeline>,
}

impl Between<'_> {
    /// Records what there is into `pass`, group 0 already bound; whether
    /// anything was, so the caller binds its pipeline again.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((sky, panorama)) = self.sky {
            sky.draw(pass, panorama);
        }
        if let Some(grid) = self.grid {
            grid.draw(pass);
        }
        self.sky.is_some() || self.grid.is_some()
    }
}

/// Records `scene`'s draws into `pass`, group 0 already bound, through
/// `bank`'s pipelines (prepared for them) over `instances` (the scene's,
/// uploaded; `None` when there are none) — `between` after the opaque and
/// masked and before the blended.
pub(super) fn draw_meshes(
    pass: &mut wgpu::RenderPass<'_>,
    bank: &SurfaceBank,
    scene: &Scene3D<'_>,
    instances: Option<&wgpu::Buffer>,
    between: &Between<'_>,
) {
    // The sky goes in before the first blended draw: the draws are in
    // order, the blended last.
    let blended_from = scene
        .draws
        .iter()
        .position(|draw| draw.material.alpha() == AlphaClass::Blend)
        .unwrap_or(scene.draws.len());
    let Some(instances) = instances else {
        between.draw(pass);
        return;
    };
    let mut bound_pipeline = None;
    let mut bound_material: Option<&super::super::SurfaceMaterial3D> = None;
    let stride = size_of::<Instance3D>() as wgpu::BufferAddress;
    let count = scene.instances.len() as u32;
    for (at, draw) in scene.draws.iter().enumerate() {
        if at == blended_from && between.draw(pass) {
            bound_pipeline = None;
            bound_material = None;
        }
        let range = &draw.instances;
        if range.start >= range.end {
            continue;
        }
        if range.end > count {
            log::error!(
                "a 3D draw names instances {range:?} of {count}; skipped (a draw list bug)"
            );
            continue;
        }
        let key = key(draw);
        if bound_pipeline != Some(key) {
            let Some(pipeline) = bank.pipeline(key) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            bound_pipeline = Some(key);
        }
        if !bound_material.is_some_and(|bound| std::ptr::eq(bound, draw.material)) {
            pass.set_bind_group(1, draw.material.bind_group(), &[]);
            bound_material = Some(draw.material);
        }
        pass.set_vertex_buffer(0, draw.mesh.vertices().slice(..));
        // Bound at the run's first instance rather than drawn with a
        // first instance: the same on every backend, WebGL2 included.
        pass.set_vertex_buffer(
            1,
            instances.slice(u64::from(range.start) * stride..u64::from(range.end) * stride),
        );
        pass.set_index_buffer(draw.mesh.indices().slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..draw.mesh.index_count(), 0, 0..range.end - range.start);
    }
    if blended_from == scene.draws.len() {
        between.draw(pass);
    }
}

/// The pipeline variant `draw` is drawn with.
pub(super) fn key(draw: &MeshDraw3D<'_>) -> SurfaceKey {
    SurfaceKey {
        shader: draw.material.shader().revision(),
        vertex: SurfaceVertex::Plain,
        alpha: draw.material.alpha(),
        double_sided: draw.material.double_sided(),
        winding: draw.winding,
        pass: SurfacePass::Main,
    }
}
