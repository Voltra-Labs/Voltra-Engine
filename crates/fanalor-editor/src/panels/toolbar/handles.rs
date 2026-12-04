//! The 3D gizmo's two switches, beside the preview sun: Global / Local
//! and Pivot / Centre (Unity's pair, in Unity's place by the tools).

use fanalor_core::egui::{self, Ui};

use crate::editor::Editor;

/// The two switches, each a button that names what it is and flips on a
/// click. Added right to left, so the row reads `Global  Pivot`.
pub(super) fn show(editor: &mut Editor, ui: &mut Ui) {
    let pivot = editor.view3d.pivot;
    let hint = "Where the gizmo stands over a selection: on the primary's origin (Pivot) or \
                at the middle of the selected origins (Centre). Turns and scales go about it";
    if ui
        .add(egui::Button::new(pivot.label()))
        .on_hover_text(hint)
        .clicked()
    {
        editor.view3d.pivot = pivot.toggled();
    }
    let space = editor.view3d.space;
    let hint = "Which way the move and rotate handles point: the world's axes (Global) or the \
                primary's own (Local). Scale always follows the primary's own axes";
    if ui
        .add(egui::Button::new(space.label()))
        .on_hover_text(hint)
        .clicked()
    {
        editor.view3d.space = space.toggled();
    }
}
