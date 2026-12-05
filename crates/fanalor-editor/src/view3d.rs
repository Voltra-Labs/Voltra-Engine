//! The viewport's 3D view: the 3D world through the editor's own camera,
//! a grid on the ground, a preview sun and sky where the scene has none.
//!
//! The 2D view's twin (docs/decisions/3d-overview.md, "The editor in 3D"): the viewport
//! shows one or the other, by [`dimension`]. Navigation is
//! [`camera::ViewportCamera3D`]'s, scoped to the view the way the 2D
//! camera's is ([`navigate`]); what the frame draws is asked of the core
//! as an [`EditorView3D`] every frame the view is up, so nothing of it —
//! the camera, the grid, the preview light — is ever in the world or in a
//! saved file. A click picks through the GPU's ID pass ([`picking`]) —
//! the icons of lights, cameras and sounds first ([`icons`]) — a box
//! selects on the CPU ([`marquee`]), a prefab dropped from the browser
//! lands on what is under the pointer ([`drop`]), and the selection is
//! outlined, and the gizmo (stage 147, [`crate::gizmo::update3d`]) moves,
//! turns and scales it.

pub mod axis_view;
pub mod axis_widget;
pub mod bounds;
pub mod camera;
pub mod colliders;
pub mod dimension;
pub mod drop;
pub mod grid;
pub mod icons;
pub mod inset;
pub mod lines3d;
pub mod marquee;
pub mod navigate;
pub mod outline;
pub mod overlays;
pub mod picking;
pub mod user_state;

use fanalor_core::egui::{Response, Ui};
use fanalor_core::{EditorView3D, Selection3D, UiFrame};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_render::render3d::{Overlay3D, View3D};
use fanalor_scene::lighting3d::Preview3D;

use crate::editor::Editor;
use crate::gizmo::handle3d::{HandlePivot, HandleSpace};
use crate::gizmo::screen3d::Screen3D;
use crate::gizmo::update3d::Stance3D;
use crate::selection::Click;
use camera::ViewportCamera3D;
use marquee::Marquee3D;
use navigate::NavInput;
use outline::{outline, outlined};
use picking::{Asked3D, Picking3D};

/// The 3D view's state between frames: its camera and its toggles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport3D {
    /// Where the view looks from.
    pub camera: ViewportCamera3D,
    /// Whether the preview sun and sky light a scene with no light or
    /// environment of its own (the toolbar's sun button). On by default,
    /// as Godot's is.
    pub preview: bool,
    /// Whether lit surfaces are tinted by the shadow cascade they read
    /// (View ▸ Cascade debug view).
    pub cascade_tint: bool,
    /// Which way the move and rotate handles point (the toolbar's
    /// Global / Local).
    pub space: HandleSpace,
    /// Where the gizmo stands over a selection (the toolbar's Pivot /
    /// Centre).
    pub pivot: HandlePivot,
}

impl Default for Viewport3D {
    fn default() -> Self {
        Self {
            camera: ViewportCamera3D::default(),
            preview: true,
            cascade_tint: false,
            space: HandleSpace::default(),
            pivot: HandlePivot::default(),
        }
    }
}

impl Viewport3D {
    /// What the frame draws for `world`: this camera, the preview where
    /// the world has no light or environment of its own, the grid (`grid`
    /// with the snap `step`) and the cascade tint — no pick, nothing
    /// outlined.
    pub fn request(&self, world: &World, step: f32, grid: bool) -> EditorView3D {
        EditorView3D {
            placement: self.camera.placement(),
            projection: self.camera.projection(),
            preview: Preview3D::for_world(world, self.preview),
            overlay: Overlay3D {
                grid: grid.then(|| grid::grid_for(&self.camera, step)),
                cascade_tint: self.cascade_tint,
            },
            picks: Vec::new(),
            selection: Selection3D::empty(outline()),
            inset: None,
        }
    }

    /// How the gizmo stands with `tool` active: this view's switches.
    pub fn stance(&self, tool: crate::tool::Tool) -> Stance3D {
        Stance3D {
            tool,
            space: self.space,
            pivot: self.pivot,
        }
    }

    /// The camera's view of a picture `size` points across.
    pub fn view(&self, size: Vec2) -> View3D {
        let aspect = size.x.max(1.0) / size.y.max(1.0);
        self.camera
            .projection()
            .view(self.camera.placement(), aspect)
    }
}

/// What the 3D view's tools hold between frames: the pick waited for and
/// the box being drawn.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tools3D {
    /// The pick asked of the GPU, and what for.
    pub picking: Picking3D,
    /// The box being drawn, if any.
    pub marquee: Marquee3D,
}

impl Tools3D {
    /// Lets go of the box and of the pick waited for: the world or the
    /// view they were made against is gone.
    pub fn cancel(&mut self) {
        self.picking.cancel();
        self.marquee.cancel();
    }
}

/// One frame of the 3D view over the picture `scene` answered for: the
/// axis widget, navigation, the icons, the click, the box and the drop,
/// and the frame asked for — with the pick and the outline.
pub fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>, scene: &Response) {
    // Before navigation reads the pointer: a click on a tip is the
    // widget's, not a drag of the view.
    if let Some(view) = axis_widget::show(ui, scene.rect, &editor.view3d.camera) {
        editor.view3d.camera.set_axis_view(view);
    }
    let input = NavInput::read(ui, scene);
    let target = if input.frame {
        bounds::framed(frame.world, editor.selection.iter(), &|path| {
            frame.meshes().and_then(|meshes| meshes.bounds_of(path))
        })
    } else {
        None
    };
    let size = Vec2::new(scene.rect.width(), scene.rect.height());
    editor.view3d.camera.navigate(&input, size, target);
    let view = editor.view3d.view(size);
    for picked in frame.take_picked_3d() {
        answered(editor, frame, &picked);
    }
    let marks = icons::icons(frame.world, &view, scene.rect);
    let screen = Screen3D::new(view, size);
    let stance = editor.view3d.stance(editor.tool);
    // The gizmo gets first refusal, as in 2D: a handle over a mesh has to
    // be grabbable, and a drag on one must not also draw a box.
    let outcome = match &screen {
        Some(screen) => editor.gizmo.update_3d(
            scene,
            frame.world,
            &editor.selection,
            screen,
            stance,
            &editor.snap,
            &mut editor.euler_hints,
        ),
        None => {
            editor.gizmo.cancel_3d_drag();
            Default::default()
        }
    };
    // One history entry for the whole drag, named after the drag's own
    // tool, as in 2D.
    if outcome.dragging.is_some() {
        let tool = editor.gizmo.active_tool().unwrap_or(editor.tool);
        editor.history.claim(tool.label());
    }
    let mut picks = Vec::new();
    if outcome.consumed {
        editor.tools3d.marquee.cancel();
    } else {
        let taken = editor
            .tools3d
            .marquee
            .update(scene, frame.world, &view, &|path| {
                frame.meshes().and_then(|meshes| meshes.bounds_of(path))
            });
        if let Some(taken) = taken {
            editor.selection.take(&taken.entities, taken.extend);
        }
    }
    let modifiers = ui.input(|i| i.modifiers);
    if scene.clicked() && !modifiers.alt && !outcome.consumed {
        if let Some(pointer) = scene.interact_pointer_pos() {
            let click = Click::from_modifiers(modifiers);
            match icons::icon_at(&marks, pointer) {
                Some(entity) => editor.selection.click(entity, click, &[]),
                None => {
                    let share = icons::share(scene.rect, pointer);
                    picks.push(editor.tools3d.picking.ask(share, Asked3D::Click(click)));
                }
            }
        }
    }
    // A release carrying an asset is a drop, not a click.
    if let Some(asset) = drop::released(editor, ui, scene) {
        match ui.ctx().pointer_interact_pos() {
            Some(pointer) => {
                let share = icons::share(scene.rect, pointer);
                picks.push(editor.tools3d.picking.ask(share, Asked3D::Drop(asset)));
            }
            None => log::warn!(
                "{} was released over the 3D view with no pointer position; not dropped",
                asset.path().as_str()
            ),
        }
    }
    let selection = &editor.selection;
    let aspect = size.x / size.y.max(1.0);
    let painter = ui.painter_at(scene.rect);
    for entity in selection.iter().filter(|&e| frame.world.is_alive(e)) {
        let segments = overlays::segments(frame.world, entity, aspect);
        lines3d::draw(&painter, &view, scene.rect, &segments);
    }
    let wires = editor
        .collider_wires
        .segments(frame.world, selection.iter(), frame.meshes());
    lines3d::draw(&painter, &view, scene.rect, &wires);
    icons::draw(ui, scene.rect, &marks, |e| selection.contains(e));
    if let Some(screen) = &screen {
        editor
            .gizmo
            .draw_3d(ui, scene, frame.world, selection, screen, stance);
    }
    editor.tools3d.marquee.draw(ui, scene.rect);
    let mut asked = editor
        .view3d
        .request(frame.world, editor.snap.step, editor.snap.show_grid);
    asked.picks = picks;
    let (primary, others) = outlined(frame.world, &editor.selection);
    asked.selection.primary = primary;
    asked.selection.others = others;
    let pixels = size * ui.ctx().pixels_per_point();
    asked.inset = inset::asked(frame.world, &editor.selection, pixels);
    if let Some(camera) = asked.inset.map(|inset| inset.camera) {
        inset::draw(ui, scene.rect, frame.view_3d_inset(), camera);
    }
    frame.show_view_3d(asked);
}

/// Acts on a pick's answer: a click selects what it landed on (or clears,
/// with no key, over nothing); a drop lands its prefab.
fn answered(editor: &mut Editor, frame: &mut UiFrame<'_>, picked: &fanalor_core::Picked3D) {
    match editor.tools3d.picking.answer(picked) {
        Some(Asked3D::Click(click)) => match picked.entity {
            Some(entity) => editor.selection.click(entity, click, &[]),
            None if click == Click::Replace => editor.selection.clear(),
            None => {}
        },
        Some(Asked3D::Drop(dropped)) => {
            let at = drop::landing(picked, editor.view3d.camera.distance());
            drop::land(editor, frame, &dropped, at);
        }
        None => {}
    }
}

#[cfg(test)]
mod tests;
