//! The gizmo in the 3D view: reading the pointer, deciding whether a press
//! grabs a handle, writing the drag to the world, drawing it.
//!
//! The frame around the pure parts, as [`Gizmo::update`] is for 2D:
//! [`Layout3D`] decides which handle is under the pointer, [`Drag3D`] what
//! the drag does, [`Held3D`] writes it to what it carries. A release ends
//! the drag wherever it happens; Escape ends it with everything put back;
//! a primary despawned mid-drag ends it; a
//! click (no drag) is left to the view to select with, so the inside of
//! the rotate gizmo still selects what is under it, as in 2D.

use fanalor_core::egui::{Key, PointerButton, Response, Ui};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::Transform3D;

use super::drag3d::Drag3D;
use super::grip3d::{Basis3D, Grip3D};
use super::handle3d::{HandlePivot, HandleSpace};
use super::held3d::{Carried3D, Held3D};
use super::layout3d::Layout3D;
use super::screen3d::Screen3D;
use super::{draw3d, Gizmo, GizmoOutcome};
use crate::euler_hint::EulerHints;
use crate::selection::Selection;
use crate::snap::Snap;
use crate::tool::Tool;

/// How the 3D gizmo stands: the tool, and the toolbar's two switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stance3D {
    /// The active tool.
    pub tool: Tool,
    /// Global or local axes.
    pub space: HandleSpace,
    /// On the primary or at the selection's centre.
    pub pivot: HandlePivot,
}

impl Gizmo {
    /// Applies one frame of interaction in the 3D view shown by `response`
    /// through `screen`, reporting what it did: grabs a handle on a left
    /// drag's start (not with Alt, which orbits), follows a live drag —
    /// snapped by `snap`, Ctrl flipping it — and ends it on the release.
    /// A turn shows its angles through `hints`.
    #[allow(clippy::too_many_arguments)]
    pub fn update_3d(
        &mut self,
        response: &Response,
        world: &mut World,
        selection: &Selection,
        screen: &Screen3D,
        stance: Stance3D,
        snap: &Snap,
        hints: &mut EulerHints,
    ) -> GizmoOutcome {
        let corner = response.rect.min;
        let local = |p: fanalor_core::egui::Pos2| Vec2::new(p.x - corner.x, p.y - corner.y);
        let pointer = response
            .interact_pointer_pos()
            .or(response.hover_pos())
            .map(local);

        if let Some(held) = self.held3d.as_mut() {
            // Escape: everything back where the drag found it, and no claim
            // this frame, so the history sees no change and records none.
            let escaped = !response.ctx.egui_wants_keyboard_input()
                && response.ctx.input(|input| input.key_pressed(Key::Escape));
            if escaped {
                held.restore(world);
                self.cancel_3d_drag();
                return GizmoOutcome {
                    consumed: true,
                    dragging: None,
                };
            }
            // The release ends the drag wherever it happens — after the
            // pointer's last position is written, so a quick flick lands
            // where it was let go.
            let released = !response.is_pointer_button_down_on();
            let mut live = true;
            if let Some(ray) = pointer.and_then(|p| screen.ray(p)) {
                let invert = response.ctx.input(|input| input.modifiers.command);
                let change = held
                    .drag
                    .change(ray, snap.increment(held.drag.tool, invert));
                live = held.apply(world, change, hints);
            }
            let dragging = Some(held.primary());
            if released || !live {
                self.cancel_3d_drag();
                return GizmoOutcome {
                    consumed: true,
                    dragging: None,
                };
            }
            return GizmoOutcome {
                consumed: true,
                dragging,
            };
        }

        let carried = Carried3D::of(world, selection, stance.tool, stance.space, stance.pivot);
        let layout = carried
            .as_ref()
            .and_then(|carried| Layout3D::new(stance.tool, screen, &carried.frame));
        self.hot3d = match (&layout, pointer) {
            (Some(layout), Some(pointer)) if response.hovered() => layout.handle_at(pointer),
            _ => None,
        };

        let alt = response.ctx.input(|input| input.modifiers.alt);
        if alt || !response.drag_started_by(PointerButton::Primary) {
            return GizmoOutcome::default();
        }
        let (Some(carried), Some(layout)) = (carried, layout) else {
            return GizmoOutcome::default();
        };
        // Where the press was, not where the pointer is once egui calls it
        // a drag a few points later: the handle under the press is the one
        // meant.
        let Some(press) = response
            .ctx
            .input(|input| input.pointer.press_origin())
            .map(local)
            .or(pointer)
        else {
            return GizmoOutcome::default();
        };
        let Some(handle) = layout.handle_at(press) else {
            return GizmoOutcome::default();
        };
        let (Some(ray), Some(basis)) =
            (screen.ray(press), Basis3D::of(screen, carried.frame.origin))
        else {
            return GizmoOutcome::default();
        };
        let grip = Grip3D {
            tool: stance.tool,
            handle,
            frame: carried.frame,
            space: stance.space,
            basis,
            start_scale: world
                .get::<Transform3D>(carried.primary_entity)
                .map_or(carried.primary.scale, |local| local.scale),
        };
        // A plane seen edge-on meets the press nowhere: not a grab.
        let Some(drag) = Drag3D::begin(grip, ray) else {
            return GizmoOutcome::default();
        };
        let held = Held3D::new(drag, carried.primary_entity, carried.entities, world, hints);
        let dragging = Some(held.primary());
        self.hot3d = Some(handle);
        self.held3d = Some(held);
        GizmoOutcome {
            consumed: true,
            dragging,
        }
    }

    /// Draws the gizmo over the selection in the 3D view's `response`
    /// rectangle — a live drag's tool, else `stance`'s.
    pub fn draw_3d(
        &self,
        ui: &Ui,
        response: &Response,
        world: &World,
        selection: &Selection,
        screen: &Screen3D,
        stance: Stance3D,
    ) {
        let tool = self.active_tool().unwrap_or(stance.tool);
        let Some(carried) = Carried3D::of(world, selection, tool, stance.space, stance.pivot)
        else {
            return;
        };
        let Some(layout) = Layout3D::new(tool, screen, &carried.frame) else {
            return;
        };
        draw3d::draw(
            &ui.painter_at(response.rect),
            response.rect.min,
            &layout,
            self.hot3d,
        );
    }
}

#[cfg(test)]
mod tests;
