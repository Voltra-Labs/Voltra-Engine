//! The viewport's tool keys: `W`, `E` and `R` pick the transform tool in
//! either view.
//!
//! Scoped the way the cameras scope their own keys — the view hovered, and
//! egui not wanting the keyboard — so typing a `w` into the inspector
//! cannot switch tools; and not while the right button is held, which is
//! the WASD fly chord (and `E` its up key in 3D).

use fanalor_core::egui::{Response, Ui};

use crate::editor::Editor;
use crate::tool::Tool;

/// Whether keys pressed now are the view's.
pub(super) fn scoped(ui: &Ui, scene: &Response) -> bool {
    scene.hovered()
        && !ui.ctx().egui_wants_keyboard_input()
        && !ui.input(|i| i.pointer.secondary_down())
}

/// Picks the transform tool whose key was pressed, if the keys are the
/// view's; a tool picked disarms painting and shape editing.
pub(super) fn transform_tools(editor: &mut Editor, ui: &Ui, scene: &Response) {
    if !scoped(ui, scene) {
        return;
    }
    let pressed = ui.input(|i| Tool::ALL.into_iter().find(|tool| i.key_pressed(tool.key())));
    if let Some(tool) = pressed {
        editor.tool = tool;
        editor.paint.set_tool(None);
        editor.shape.set_editing(None);
    }
}
