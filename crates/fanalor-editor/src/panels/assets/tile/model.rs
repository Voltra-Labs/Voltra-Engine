//! A glTF model's tile: the model drawn whole, and Instantiate.

use fanalor_assets::browse::Entry;
use fanalor_core::egui::{self, Color32, Rect, Ui};
use fanalor_core::UiFrame;

use super::{paint_block, picture};
use crate::editor::Editor;

/// The model lit and framed whole, drawn offscreen once and again only
/// after a model reloads ([`UiFrame::model_preview`]); a badge until the
/// asset root's materials are known or for the frame it is first drawn.
///
/// Double-clicked, or Instantiate in its menu, it is placed at the world
/// origin as a prefab instance of the file, one undo entry. Not dragged:
/// a drop onto a surface under the cursor is stage 146's.
pub(super) fn tile(
    editor: &mut Editor,
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    entry: &Entry,
    response: &egui::Response,
) {
    let rect = picture(response.rect);
    let pixels = (rect.width() * ui.ctx().pixels_per_point()).round() as u32;
    let key = format!("browser/{}", entry.path.as_str());
    let preview = frame
        .materials
        .is_some()
        .then(|| frame.model_preview(&key, pixels, &entry.path))
        .flatten();
    match preview {
        Some(id) => {
            paint_block(ui, rect, ui.visuals().extreme_bg_color);
            ui.painter().image(
                id,
                rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        // Not `badge_tile`, which arms a drag: a model has no drop yet.
        None => {
            paint_block(ui, rect, ui.visuals().widgets.active.bg_fill);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "3D",
                egui::TextStyle::Heading.resolve(ui.style()),
                ui.visuals().strong_text_color(),
            );
        }
    }

    if response.double_clicked() {
        instantiate(editor, frame, entry);
    }
    response.context_menu(|ui| {
        if ui
            .button("Instantiate")
            .on_hover_text("an instance of the model at the origin, following its file")
            .clicked()
        {
            instantiate(editor, frame, entry);
            ui.close();
        }
    });
}

/// Places an instance of the model at the origin, selected, as one entry.
fn instantiate(editor: &mut Editor, frame: &mut UiFrame<'_>, entry: &Entry) {
    let path = entry.path.clone();
    crate::spawn::record_all(editor, frame, "Instantiate model", |frame, registry| {
        crate::spawn::model(
            frame,
            registry,
            fanalor_scene::Transform3D::default(),
            &path,
        )
    });
}
