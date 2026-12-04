//! A model's import settings, on an instance's root: the scale, the
//! colliders to make, the materials used instead of the file's — edited
//! as a draft, saved beside the model, and every instance re-synced.

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AssetPath, ModelColliders, ModelImport};
use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_core::UiFrame;

use super::path_field::{self, PathEdit};
use crate::editor::Editor;

/// What the section is editing for one model: the settings as typed, as
/// last read or saved, and the file's material names. Kept in egui's
/// per-id storage, keyed by the model, so selecting another instance of
/// it shows the same draft.
#[derive(Debug, Clone)]
struct Draft {
    settings: ModelImport,
    saved: ModelImport,
    materials: Vec<String>,
    /// Why the settings file or the model would not read, if either did not.
    problem: Option<String>,
}

impl Draft {
    /// The settings and material names of `model`, read from disk.
    fn read(frame: &UiFrame<'_>, model: &AssetPath) -> Self {
        let root = frame.prefabs.root();
        let mut problems = Vec::new();
        let saved = ModelImport::read(root, model).unwrap_or_else(|e| {
            problems.push(format!("{}: {e}", ModelImport::path_for(model).as_str()));
            ModelImport::default()
        });
        let materials = match fanalor_assets::read_outline(root, model, &Limits::DEFAULT) {
            Ok(outline) => outline.materials.into_iter().flatten().collect(),
            Err(e) => {
                problems.push(format!("{}: {e}", model.as_str()));
                Vec::new()
            }
        };
        Self {
            settings: saved.clone(),
            saved,
            materials,
            problem: (!problems.is_empty()).then(|| problems.join("; ")),
        }
    }
}

/// The section for the model at `model`.
pub(super) fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>, model: &AssetPath) {
    let id = egui::Id::new(("model-import", model.as_str()));
    let mut draft = match ui.ctx().data(|d| d.get_temp::<Draft>(id)) {
        Some(draft) => draft,
        None => Draft::read(frame, model),
    };

    ui.label(RichText::new("Import settings").strong())
        .on_hover_text(format!(
            "{}: how every instance of the model is made",
            ModelImport::path_for(model).as_str()
        ));
    if let Some(problem) = &draft.problem {
        ui.colored_label(ui.visuals().warn_fg_color, problem);
    }
    ui.horizontal(|ui| {
        ui.label("Scale");
        ui.add(
            DragValue::new(&mut draft.settings.scale)
                .speed(0.01)
                .range(0.0001..=10_000.0),
        )
        .on_hover_text("the model's top nodes multiplied by it: 0.01 for centimetres");
    });
    ui.horizontal(|ui| {
        ui.label("Colliders");
        egui::ComboBox::from_id_salt("model_colliders")
            .selected_text(draft.settings.colliders.label())
            .show_ui(ui, |ui| {
                for choice in ModelColliders::ALL {
                    ui.selectable_value(&mut draft.settings.colliders, choice, choice.label());
                }
            })
            .response
            .on_hover_text("stored now; made by the 3D physics (stage 149)");
    });
    if draft.materials.is_empty() {
        ui.label(RichText::new("no named materials to replace").weak());
    }
    for name in draft.materials.clone() {
        ui.push_id(&name, |ui| {
            ui.label(format!("Material {name}"));
            let committed = draft
                .settings
                .materials
                .get(&name)
                .map(|p| p.as_str().to_owned())
                .unwrap_or_default();
            match path_field::show(ui, "material", "the file's own", &committed) {
                Some(PathEdit::Set(path)) => {
                    draft.settings.materials.insert(name.clone(), path);
                }
                Some(PathEdit::Cleared) => {
                    draft.settings.materials.remove(&name);
                }
                None => {}
            }
        });
    }

    let changed = draft.settings != draft.saved;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(changed, egui::Button::new("Save import settings"))
            .on_hover_text(
                "written beside the model; every instance follows, keeping its overrides",
            )
            .clicked()
        {
            match fanalor_scene::model::write_import(frame.prefabs.root(), model, &draft.settings) {
                Ok(()) => {
                    draft.saved = draft.settings.clone();
                    draft.problem = None;
                    crate::instance::reimport(editor, frame, model);
                }
                Err(e) => {
                    log::error!(
                        "could not save the import settings of {}: {e}",
                        model.as_str()
                    );
                    draft.problem = Some(e);
                }
            }
        }
        if ui
            .add_enabled(changed, egui::Button::new("Discard"))
            .clicked()
        {
            draft.settings = draft.saved.clone();
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, draft));
}
