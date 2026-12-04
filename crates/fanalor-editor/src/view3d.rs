//! The viewport's 3D view: the 3D world through the editor's own camera,
//! a grid on the ground, a preview sun and sky where the scene has none.
//!
//! The 2D view's twin (ARCHITECTURE "The editor in 3D"): the viewport
//! shows one or the other, by [`dimension`]. Navigation is
//! [`camera::ViewportCamera3D`]'s, scoped to the view the way the 2D
//! camera's is ([`navigate`]); what the frame draws is asked of the core
//! as an [`EditorView3D`] every frame the view is up, so nothing of it —
//! the camera, the grid, the preview light — is ever in the world or in a
//! saved file. A click picks through the GPU's ID pass ([`picking`]) —
//! the icons of lights, cameras and sounds first ([`icons`]) — a box
//! selects on the CPU ([`marquee`]), a prefab dropped from the browser
//! lands on what is under the pointer ([`drop`]), and the selection is
//! outlined. Gizmos in 3D are stage 147.

pub mod axis_view;
pub mod axis_widget;
pub mod bounds;
pub mod camera;
pub mod dimension;
pub mod drop;
pub mod grid;
pub mod icons;
pub mod marquee;
pub mod navigate;
pub mod picking;
pub mod user_state;

use fanalor_core::egui::{Response, Ui};
use fanalor_core::{EditorView3D, Selection3D, UiFrame};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_render::render3d::{Outline3D, Overlay3D, View3D};
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::{hierarchy, Transform3D};

use crate::editor::Editor;
use crate::selection::{Click, Selection};
use camera::ViewportCamera3D;
use marquee::Marquee3D;
use navigate::NavInput;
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
}

impl Default for Viewport3D {
    fn default() -> Self {
        Self {
            camera: ViewportCamera3D::default(),
            preview: true,
            cascade_tint: false,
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
            frame.mesh_bounds(path)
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
    let mut picks = Vec::new();
    let taken = editor
        .tools3d
        .marquee
        .update(scene, frame.world, &view, &|path| frame.mesh_bounds(path));
    if let Some(taken) = taken {
        editor.selection.take(&taken.entities, taken.extend);
    }
    let modifiers = ui.input(|i| i.modifiers);
    if scene.clicked() && !modifiers.alt {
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
    icons::draw(ui, scene.rect, &marks, |e| selection.contains(e));
    editor.tools3d.marquee.draw(ui, scene.rect);
    let mut asked = editor
        .view3d
        .request(frame.world, editor.snap.step, editor.snap.show_grid);
    asked.picks = picks;
    let (primary, others) = outlined(frame.world, &editor.selection);
    asked.selection.primary = primary;
    asked.selection.others = others;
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

/// The 3D outline: the 2D view's selection colours
/// ([`view::selection`](crate::view::selection)), a little wider, since
/// it edges a silhouette rather than a box.
pub fn outline() -> Outline3D {
    Outline3D {
        primary: crate::view::selection::PRIMARY,
        other: crate::view::selection::OTHER,
        width: OUTLINE_WIDTH,
    }
}

/// The 3D outline's width, in pixels.
pub const OUTLINE_WIDTH: f32 = 2.0;

/// What the view outlines: the primary and its 3D descendants, then every
/// other selected entity and theirs.
fn outlined(world: &World, selection: &Selection) -> (Vec<Entity>, Vec<Entity>) {
    let with_descendants = |entity: Entity| {
        let mut all = vec![entity];
        all.extend(hierarchy::descendants(world, entity));
        all.retain(|&e| world.is_alive(e) && world.get::<Transform3D>(e).is_some());
        all
    };
    let primary = selection.primary();
    let others = selection
        .iter()
        .filter(|&e| Some(e) != primary)
        .flat_map(with_descendants)
        .collect();
    (primary.map(with_descendants).unwrap_or_default(), others)
}

#[cfg(test)]
mod tests {
    use fanalor_scene::{DirectionalLight3D, SceneId};

    use super::*;

    #[test]
    fn the_outline_holds_the_primary_and_the_rest_with_what_hangs_under_them() {
        let mut world = World::new();
        let spawn = |world: &mut World| {
            let e = world.spawn();
            world.insert(e, SceneId::new());
            world.insert(e, Transform3D::default());
            e
        };
        let (a, child, b) = (spawn(&mut world), spawn(&mut world), spawn(&mut world));
        hierarchy::set_parent(&mut world, child, a).expect("parents");
        let flat = world.spawn();
        world.insert(flat, SceneId::new());
        let mut selection = Selection::default();
        selection.add(b);
        selection.add(flat);
        selection.add(a);
        let (primary, others) = outlined(&world, &selection);
        assert_eq!(primary, vec![a, child]);
        assert_eq!(others, vec![b], "a 2D entity is not outlined in 3D");
        let none = outlined(&world, &Selection::default());
        assert!(none.0.is_empty() && none.1.is_empty());
    }

    #[test]
    fn the_request_holds_the_preview_only_where_the_scene_has_no_light() {
        let mut world = World::new();
        let view = Viewport3D::default();
        let asked = view.request(&world, 1.0, true);
        assert!(asked.preview.sun && asked.preview.sky);
        assert!(asked.overlay.grid.is_some());
        assert!(!asked.overlay.cascade_tint);
        let sun = world.spawn();
        world.insert(sun, SceneId::new());
        world.insert(sun, DirectionalLight3D::default());
        let lit = view.request(&world, 1.0, false);
        assert!(!lit.preview.sun, "off when the scene has its own light");
        assert!(lit.preview.sky);
        assert_eq!(lit.overlay.grid, None);
        let off = Viewport3D {
            preview: false,
            ..view
        };
        assert_eq!(off.request(&world, 1.0, true).preview, Preview3D::OFF);
    }
}
