//! The editor's pick and outline in its 3D view: drawn after the view's
//! picture from the same draw list, so a click selects what is seen and
//! the outline follows what is drawn; each pick is answered a frame or
//! more later, never waited for, and every one asked is answered.

use std::collections::VecDeque;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, UVec2, Vec2};
use fanalor_render::render3d::{
    IdScene3D, Instance3D, MeshDraw3D, PickLost, PickPixels, PickWindow, View3D,
};
use fanalor_render::{RenderTarget, Renderer};

use super::editor_view::{PickRequest3D, Picked3D, Selection3D};
use super::outline::outlined;

mod answer;
#[cfg(test)]
mod tests;

use answer::{answer, nothing};

/// How many picks may wait for the one in flight. Past it the oldest is
/// answered as landing on nothing — a click then selects nothing, a drop
/// still lands along its ray — and said in the log: never lost unsaid.
pub(in crate::app) const MAX_QUEUED_PICKS: usize = 16;

/// What the picker needs of the GPU: the renderer's pick, behind a seam
/// so its queue and its flight are tested without a device.
pub(in crate::app) trait PickGpu {
    /// Whether a pick is in flight.
    fn busy(&self) -> bool;
    /// Draws a pick of `scene` round `window`, tagged `tag`; `false`,
    /// drawing nothing, while another is in flight.
    fn pick(&mut self, scene: &IdScene3D<'_>, window: PickWindow, tag: u64) -> bool;
    /// The pick in flight, once it is back or lost; never waits.
    fn picked(&mut self) -> Option<Result<PickPixels, PickLost>>;
}

impl PickGpu for Renderer {
    fn busy(&self) -> bool {
        self.pick_3d_busy()
    }

    fn pick(&mut self, scene: &IdScene3D<'_>, window: PickWindow, tag: u64) -> bool {
        self.pick_3d(scene, window, tag)
    }

    fn picked(&mut self) -> Option<Result<PickPixels, PickLost>> {
        self.picked_3d()
    }
}

/// What a pick in flight was drawn with: its tag, the entity of each id
/// (id `n` is `entities[n − 1]`) and the view, to turn its pixels into an
/// answer.
#[derive(Debug)]
struct Flight {
    tag: u64,
    entities: Vec<Entity>,
    view_projection: Mat4,
}

/// The editor view's picks and outline, kept from frame to frame.
#[derive(Debug, Default)]
pub(in crate::app) struct Picker3D {
    /// The picks asked for and not drawn yet, oldest first: one is drawn
    /// at a time.
    queued: VecDeque<PickRequest3D>,
    /// What the pick in flight was drawn with.
    flight: Option<Flight>,
    /// Answered, not yet taken by a layout; oldest first.
    answers: Vec<Picked3D>,
    /// The view the last picks were drawn through: the ray of a pick
    /// answered as nothing before it could be drawn.
    last_view: Option<Mat4>,
    /// The ids of the pick's instances; kept for its storage.
    ids: Vec<u32>,
    /// The outlined instances and their ids; kept for their storage.
    outlined: Vec<Instance3D>,
    outlined_ids: Vec<u32>,
}

impl Picker3D {
    /// Queues the picks the editor view asked for, to be drawn one at a
    /// time with the views to come. Past [`MAX_QUEUED_PICKS`] waiting,
    /// the oldest is answered as nothing (said).
    pub fn ask(&mut self, picks: impl IntoIterator<Item = PickRequest3D>) {
        self.queued.extend(picks);
        while self.queued.len() > MAX_QUEUED_PICKS {
            let Some(oldest) = self.queued.pop_front() else {
                break;
            };
            log::warn!(
                "more than {MAX_QUEUED_PICKS} 3D picks waiting; the oldest (tag {}) lands on \
                 nothing",
                oldest.tag
            );
            let view_projection = self.last_view.unwrap_or(Mat4::IDENTITY);
            self.answers.push(nothing(
                oldest.tag,
                view_projection,
                share_ndc(oldest.pointer),
            ));
        }
    }

    /// After the editor view's picture is drawn into `output` through
    /// `view` from `draws` over `instances` (each drawing the entity
    /// beside it in `entities`): the outline of `selection` over it, and
    /// the oldest pick waiting when none is in flight.
    pub fn after_view(
        &mut self,
        renderer: &mut Renderer,
        output: &RenderTarget,
        (view, time): (&View3D, f32),
        (instances, entities): (&[Instance3D], &[Entity]),
        draws: &[MeshDraw3D<'_>],
        selection: &Selection3D,
    ) {
        let outline_draws = outlined(
            instances,
            entities,
            draws,
            selection,
            &mut self.outlined,
            &mut self.outlined_ids,
        );
        renderer.outline_3d(
            output,
            &IdScene3D {
                view: *view,
                instances: &self.outlined,
                ids: &self.outlined_ids,
                draws: &outline_draws,
                time,
            },
            &selection.outline,
        );
        let size = UVec2::new(output.width(), output.height());
        self.send(renderer, size, (view, time), (instances, entities), draws);
    }

    /// Draws the oldest pick waiting, through `view` at `size` pixels, when
    /// `gpu` has none in flight. One off the view by now is answered as
    /// nothing, and the next tried.
    fn send(
        &mut self,
        gpu: &mut dyn PickGpu,
        size: UVec2,
        (view, time): (&View3D, f32),
        (instances, entities): (&[Instance3D], &[Entity]),
        draws: &[MeshDraw3D<'_>],
    ) {
        let view_projection = view.view_projection();
        self.last_view = Some(view_projection);
        if self.flight.is_some() || gpu.busy() {
            return;
        }
        while let Some(&request) = self.queued.front() {
            let pointer = request.pointer * size.as_vec2();
            let Some(window) = PickWindow::new(pointer, size) else {
                // Off the view by the time it was drawn: nothing there.
                self.queued.pop_front();
                self.answers.push(nothing(
                    request.tag,
                    view_projection,
                    share_ndc(request.pointer),
                ));
                continue;
            };
            self.ids.clear();
            self.ids.extend(1..=instances.len() as u32);
            let scene = IdScene3D {
                view: *view,
                instances,
                ids: &self.ids,
                draws,
                time,
            };
            if gpu.pick(&scene, window, request.tag) {
                self.queued.pop_front();
                self.flight = Some(Flight {
                    tag: request.tag,
                    entities: entities.to_vec(),
                    view_projection,
                });
            }
            return;
        }
    }

    /// The pick in flight, once it is back, answered against `world`; a
    /// lost one answered as nothing, along its ray — the flight is cleared
    /// either way, so the next pick is drawn. Never waits.
    pub fn collect(&mut self, gpu: &mut dyn PickGpu, world: &World) {
        let Some(back) = gpu.picked() else {
            return;
        };
        let flight = self.flight.take();
        let picked = match (back, flight) {
            (Ok(pixels), Some(flight)) if flight.tag == pixels.tag => {
                answer(&pixels, &flight.entities, flight.view_projection, world)
            }
            (Ok(pixels), flight) => {
                log::warn!(
                    "a 3D pick (tag {}) came back that was not the one in flight ({:?}); \
                     it lands on nothing",
                    pixels.tag,
                    flight.as_ref().map(|f| f.tag)
                );
                let view_projection = self.view_of(flight);
                nothing(pixels.tag, view_projection, pixels.window.pointer_ndc())
            }
            (Err(lost), flight) => {
                let view_projection = self.view_of(flight);
                nothing(lost.tag, view_projection, lost.window.pointer_ndc())
            }
        };
        self.answers.push(picked);
    }

    /// The answers come back since the last call, oldest first, taken.
    pub fn take(&mut self) -> Vec<Picked3D> {
        std::mem::take(&mut self.answers)
    }

    /// The view `flight` was drawn through, else the last one drawn.
    fn view_of(&self, flight: Option<Flight>) -> Mat4 {
        flight
            .map(|f| f.view_projection)
            .or(self.last_view)
            .unwrap_or(Mat4::IDENTITY)
    }
}

/// A pointer as a share of the view (0 to 1 from its top left) in
/// normalised device coordinates.
fn share_ndc(share: Vec2) -> Vec2 {
    Vec2::new(2.0 * share.x - 1.0, 1.0 - 2.0 * share.y)
}
