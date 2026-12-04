//! The editor's ID passes on the renderer: a pick round the pointer, read
//! back a frame later, and the selection's outline over a 3D picture.

use super::Renderer;
use crate::render3d::surface::SurfaceBank;
use crate::render3d::{IdScene3D, Outline3D, OutlinePass3D, PickPass3D, PickPixels, PickWindow};
use crate::target::RenderTarget;

/// What the renderer keeps for the ID passes, each made with its first
/// use: the bank of ID pipelines both draw through, the pick and the
/// outline.
#[derive(Debug, Default)]
pub(super) struct Pick3D {
    bank: Option<SurfaceBank>,
    pick: Option<PickPass3D>,
    outline: Option<OutlinePass3D>,
}

impl Renderer {
    /// Draws a pick of `scene` round `window` — the 3D view's draw list,
    /// each instance named by its id — and copies it for readback, tagged
    /// `tag`; [`picked_3d`](Self::picked_3d) answers it a frame or more
    /// later. `false`, drawing nothing, while another pick is in flight:
    /// ask again next frame.
    pub fn pick_3d(&mut self, scene: &IdScene3D<'_>, window: PickWindow, tag: u64) -> bool {
        if self.pick3d.pick.as_ref().is_some_and(PickPass3D::busy) {
            return false;
        }
        let device = self.ctx.device().clone();
        let queue = self.ctx.queue().clone();
        let layouts = self.surface_layouts().clone();
        let state = &mut self.pick3d;
        let bank = state
            .bank
            .get_or_insert_with(|| SurfaceBank::id(&device, &layouts));
        let pick = state
            .pick
            .get_or_insert_with(|| PickPass3D::new(&device, &layouts));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("pick-3d-encoder"),
        });
        if !pick.record(&device, &queue, &mut encoder, bank, scene, (window, tag)) {
            return false;
        }
        self.ctx.submit(encoder.finish());
        if let Some(pick) = self.pick3d.pick.as_mut() {
            pick.submitted();
        }
        true
    }

    /// The pick [`pick_3d`](Self::pick_3d) drew, once it has come back;
    /// never waits for the GPU. `None` while it is on its way and when
    /// none was asked for.
    pub fn picked_3d(&mut self) -> Option<PickPixels> {
        let device = self.ctx.device().clone();
        self.pick3d.pick.as_mut()?.collect(&device)
    }

    /// Whether a pick is in flight.
    pub fn pick_3d_busy(&self) -> bool {
        self.pick3d.pick.as_ref().is_some_and(PickPass3D::busy)
    }

    /// Draws `outline` round `scene`'s instances — the selected ones,
    /// each [`Outline3D::PRIMARY`] or [`Outline3D::OTHER`] — over
    /// `output`, a 3D picture already drawn. With nothing selected it
    /// draws nothing (the mask is let go after a while).
    pub fn outline_3d(
        &mut self,
        output: &RenderTarget,
        scene: &IdScene3D<'_>,
        outline: &Outline3D,
    ) {
        if self.pick3d.outline.is_none() && scene.draws.is_empty() {
            return;
        }
        let device = self.ctx.device().clone();
        let queue = self.ctx.queue().clone();
        let layouts = self.surface_layouts().clone();
        let state = &mut self.pick3d;
        if state
            .outline
            .as_ref()
            .is_some_and(|pass| pass.format() != output.format())
        {
            state.outline = None;
        }
        let bank = state
            .bank
            .get_or_insert_with(|| SurfaceBank::id(&device, &layouts));
        let pass = state
            .outline
            .get_or_insert_with(|| OutlinePass3D::new(&device, &layouts, output.format()));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("outline-3d-encoder"),
        });
        let size = (output.width(), output.height());
        if pass.record(
            &device,
            &queue,
            &mut encoder,
            bank,
            scene,
            outline,
            output.view(),
            size,
        ) {
            self.ctx.submit(encoder.finish());
        }
    }
}
