//! The toolbar: the transform tools on the left, the transport in the middle,
//! the viewport's camera on the right.
//!
//! Layout and dispatch only. Every transition and every rule about which one is
//! legal lives in [`crate::play`]; this file decides which button is on screen
//! and calls the method behind it, exactly as [`super::menu_bar`] does.
//!
//! Tools left, transport centred, which is where Unity and Godot both put them.
//! The buttons exist for the same reason those editors keep theirs: `W`/`E`/`R`
//! is faster once known and undiscoverable until then, and the pressed button is
//! also the only always-visible answer to "which tool am I in".

use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::paint::PaintTool;
use crate::play::PlayState;
use crate::tool::Tool;
use crate::view::ViewMode;
use crate::view3d::dimension::Dimension;

/// Square transport buttons, in points.
///
/// Fixed rather than measured, so the row's width is known before it is laid
/// out — which is what lets it be centred in a single pass instead of a sizing
/// pass and a layout pass. Every editor draws these as equal squares anyway.
const BUTTON: f32 = 28.0;

/// How many buttons the transport row holds. Three, not four: the first is Play or Pause
/// depending on the state, as every transport control is.
const BUTTONS: f32 = 3.0;

mod handles;

pub fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    egui::Panel::top("transport").show(ui, |ui| {
        ui.horizontal(|ui| {
            let state = editor.play.state();
            // Measured before anything is drawn: the transport is centred in
            // the whole panel, not in what the tools left over. Centring on the
            // remaining width would slide the transport rightwards every time a
            // tool is added.
            let panel = ui.available_width();

            tools(editor, ui, frame);

            let row = BUTTON * BUTTONS + ui.spacing().item_spacing.x * (BUTTONS - 1.0);
            let used = panel - ui.available_width();
            ui.add_space(((panel - row) * 0.5 - used).max(0.0));

            let playing = state == PlayState::Playing;
            let play = ui
                .add(transport(if playing {
                    crate::icons::PAUSE
                } else {
                    crate::icons::PLAY
                }))
                .on_hover_text(if playing {
                    "Pause — stop stepping and leave the scene where it is"
                } else {
                    "Play — simulate the scene. Stop puts it back as it is now"
                });
            if play.clicked() {
                if playing {
                    editor.pause_play(frame);
                } else {
                    editor.start_play(frame);
                }
            }

            // Enabled only while paused. An enabled-but-inert button teaches the
            // wrong thing about what the state means.
            let step = ui
                .add_enabled(state == PlayState::Paused, transport(crate::icons::STEP))
                .on_hover_text("Step — run exactly one fixed physics step");
            if step.clicked() {
                editor.step_play(frame);
            }

            // The destructive one, so its tooltip says what it discards.
            let stop = ui
                .add_enabled(state != PlayState::Editing, transport(crate::icons::STOP))
                .on_hover_text(
                    "Stop — put the scene back as it was when play began, \
                     discarding every change made while playing",
                );
            if stop.clicked() {
                editor.stop_play(frame);
            }

            // Right-aligned, where Unity, Unreal and Godot all put the view
            // switch: it says which picture is on screen rather than doing
            // anything to the scene, so it does not belong beside either the
            // tools or the transport.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                views(editor, ui, frame);
                ui.separator();
                dimensions(editor, ui, frame);
                let three = editor.views.dimension() == Dimension::D3;
                if three {
                    preview(editor, ui);
                    handles::show(editor, ui);
                }
                not_shown(ui, frame, three);
            });
        });
        // A second row in prefab mode: where the author is, and the way
        // back. Inside this panel rather than one of its own, which would
        // shift the ids of every panel after it on the frame it came and
        // went.
        super::prefab_bar::show(editor, ui, frame);
    });
}

/// The transform tools, the active one pressed.
///
/// Enabled in play mode as well as out of it: a gizmo drag during play is a
/// legitimate way to nudge a body and watch what the solver does with it, and
/// Stop puts the scene back regardless.
fn tools(editor: &mut Editor, ui: &mut Ui, frame: &UiFrame<'_>) {
    let painting = editor.paint.tool();
    for tool in Tool::ALL {
        let button =
            egui::Button::selectable(painting.is_none() && editor.tool == tool, tool.glyph())
                .min_size(egui::Vec2::splat(BUTTON));
        if ui.add(button).on_hover_text(tool.hint()).clicked() {
            editor.tool = tool;
            editor.paint.set_tool(None);
            editor.shape.set_editing(None);
        }
    }

    // The paint tools, enabled only with a layer selected: they have nothing
    // to act on otherwise, and a disabled button says so where a hidden one
    // would leave them undiscoverable.
    ui.separator();
    let layer = editor
        .selection
        .primary()
        .is_some_and(|e| frame.world.get::<fanalor_scene::Tilemap>(e).is_some());
    for tool in PaintTool::ALL {
        let button = egui::Button::selectable(painting == Some(tool), tool.glyph())
            .min_size(egui::Vec2::splat(BUTTON));
        let response = ui
            .add_enabled(layer, button)
            .on_hover_text(tool.hint())
            .on_disabled_hover_text("Select a tilemap layer to paint it");
        if response.clicked() {
            editor.paint.set_tool(Some(tool));
            editor.shape.set_editing(None);
        }
    }
}

/// Which camera the viewport draws through, the current one pressed.
///
/// Reversed, because a right-to-left layout adds widgets from the right: the
/// row reads `Scene | Game` on screen either way, and the order of
/// [`ViewMode::ALL`] stays the order they are written in everywhere else.
fn views(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    for mode in ViewMode::ALL.into_iter().rev() {
        let button = egui::Button::selectable(editor.view.mode() == mode, mode.label());
        if ui.add(button).on_hover_text(mode.hint()).clicked() {
            editor.view.set_mode(mode, frame.camera);
        }
    }
}

/// The 2D/3D switch, the view on screen pressed: which world the
/// viewport's scene view shows, remembered for the scene. Reversed for the
/// right-to-left layout, as [`views`] is.
fn dimensions(editor: &mut Editor, ui: &mut Ui, frame: &UiFrame<'_>) {
    for dimension in Dimension::ALL.into_iter().rev() {
        let on = editor.views.dimension() == dimension;
        let button = egui::Button::selectable(on, dimension.label());
        if ui.add(button).on_hover_text(dimension.hint()).clicked() {
            let assets = frame.textures.root().to_path_buf();
            editor.views.set(dimension, editor.document.path(), &assets);
        }
    }
}

/// The 3D view's preview sun and sky, pressed while on.
fn preview(editor: &mut Editor, ui: &mut Ui) {
    let button = egui::Button::selectable(editor.view3d.preview, crate::icons::SUN)
        .min_size(egui::Vec2::splat(BUTTON));
    let hint = "Preview sun and sky — light a scene that has no light or environment of its \
                own, in the editor only; never saved. Each turns off by itself when the scene \
                brings its own";
    if ui.add(button).on_hover_text(hint).clicked() {
        editor.view3d.preview = !editor.view3d.preview;
    }
}

/// Says so when the scene holds entities of the dimension the view does
/// not show — the 2D view neither draws nor picks 3D ones, the 3D view 2D
/// ones — so a scene that looks empty is not taken for one.
fn not_shown(ui: &mut Ui, frame: &UiFrame<'_>, three: bool) {
    let count = hidden(frame.world, three);
    if count == 0 {
        return;
    }
    let noun = if count == 1 { "entity" } else { "entities" };
    let (other, hint) = if three {
        (
            "2D",
            "the 3D view draws 3D entities only: switch to 2D to see the 2D ones, or the \
             Game view for the game's whole frame",
        )
    } else {
        (
            "3D",
            "the 2D view draws and picks 2D entities only: switch to 3D to see the 3D ones",
        )
    };
    ui.label(egui::RichText::new(format!("{count} {other} {noun} not shown")).weak())
        .on_hover_text(hint);
}

/// How many entities of the other dimension the view — 3D when `three` —
/// leaves out. One with both transforms (a file that broke the rule) is
/// drawn by its 2D one, so it is counted as 2D. A 2D camera is not counted
/// from the 3D view: it frames the 2D world rather than being drawn in it,
/// and every scene made in 2D has one.
fn hidden(world: &fanalor_ecs::World, three: bool) -> usize {
    if three {
        world
            .query::<fanalor_scene::Transform2D>()
            .filter(|(entity, _)| world.get::<fanalor_scene::Camera2D>(*entity).is_none())
            .count()
    } else {
        world
            .query::<fanalor_scene::Transform3D>()
            .filter(|(entity, _)| world.get::<fanalor_scene::Transform2D>(*entity).is_none())
            .count()
    }
}

/// One square transport button.
fn transport(glyph: &str) -> egui::Button<'_> {
    egui::Button::new(glyph).min_size(egui::Vec2::splat(BUTTON))
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;
    use fanalor_render::glam::{Vec2, Vec3};
    use fanalor_scene::{Camera2D, Transform2D, Transform3D};

    use super::hidden;

    #[test]
    fn the_3d_view_counts_the_2d_entities_it_leaves_out_but_not_a_2d_camera() {
        let mut world = World::new();
        let camera = world.spawn();
        world.insert(camera, Transform2D::from_translation(Vec2::ZERO));
        world.insert(camera, Camera2D::new(8.0));
        assert_eq!(hidden(&world, true), 0, "a camera is not left out");
        let sprite = world.spawn();
        world.insert(sprite, Transform2D::from_translation(Vec2::ONE));
        assert_eq!(hidden(&world, true), 1);
        let both = world.spawn();
        world.insert(both, Transform2D::from_translation(Vec2::ONE));
        world.insert(both, Transform3D::from_translation(Vec3::ONE));
        let cube = world.spawn();
        world.insert(cube, Transform3D::from_translation(Vec3::ONE));
        assert_eq!(hidden(&world, false), 1, "both transforms count as 2D");
        assert_eq!(hidden(&world, true), 2);
    }
}
