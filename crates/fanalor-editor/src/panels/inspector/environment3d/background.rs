//! An environment's background in the inspector: its kind, a panorama's
//! path, and a colour's or a gradient's colours.

use fanalor_core::egui::{self, Ui};
use fanalor_ecs::Entity;
use fanalor_scene::Background3D;

use super::super::path_field::{self, PathEdit};
use super::colour;

/// The background's kind: the camera's clear, a colour, a gradient — a
/// new gradient starting from a daylight sky — or a panorama, which is
/// set once its path is (the row [`panorama`] shows on choosing it).
pub(super) fn background(
    ui: &mut Ui,
    entity: Entity,
    background: &mut Background3D,
) -> Option<&'static str> {
    let pending = panorama_pending(entity);
    let shown = match background {
        Background3D::Clear => "the camera's clear",
        Background3D::Color(_) => "colour",
        Background3D::Gradient { .. } => "gradient sky",
        Background3D::Panorama { .. } => "panorama",
    };
    let mut claim = None;
    egui::ComboBox::from_id_salt("environment3d_background")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            let choices = [
                ("the camera's clear", Background3D::Clear),
                ("colour", Background3D::Color([0.05, 0.05, 0.07])),
                ("gradient sky", Background3D::DAYLIGHT),
            ];
            for (label, choice) in choices {
                let chosen = std::mem::discriminant(background) == std::mem::discriminant(&choice);
                if ui.selectable_label(chosen, label).clicked() && !chosen {
                    *background = choice;
                    claim = Some("Set background");
                    ui.ctx().data_mut(|data| data.remove::<bool>(pending));
                }
            }
            let chosen = matches!(background, Background3D::Panorama { .. });
            if ui
                .selectable_label(chosen, "panorama")
                .on_hover_text(
                    "an equirectangular .hdr, drawn as the sky; it lights with ambient \
                     from the sky",
                )
                .clicked()
                && !chosen
            {
                ui.ctx().data_mut(|data| data.insert_temp(pending, true));
            }
        });
    claim
}

/// The panorama's path, a row: typed, or a `.hdr` dropped from the
/// browser. Shown for a panorama, and once one is chosen before it has a
/// path — the background stays what it was until one is given.
pub(super) fn panorama(
    ui: &mut Ui,
    entity: Entity,
    background: &mut Background3D,
) -> Option<&'static str> {
    let pending = panorama_pending(entity);
    let committed = match background {
        Background3D::Panorama { path } => path.as_str().to_owned(),
        _ if ui.ctx().data(|data| data.get_temp::<bool>(pending)) == Some(true) => String::new(),
        _ => return None,
    };
    ui.label("  panorama")
        .on_hover_text("an equirectangular Radiance .hdr under the asset root");
    let edit = path_field::show(ui, "environment3d_panorama", "path/to/sky.hdr", &committed);
    ui.end_row();
    let path = match edit? {
        PathEdit::Set(path) if fanalor_assets::watch::is_panorama(path.as_str()) => path,
        PathEdit::Set(path) => {
            log::warn!("{} is not a panorama (*.hdr)", path.as_str());
            return None;
        }
        PathEdit::Cleared => {
            ui.ctx().data_mut(|data| data.remove::<bool>(pending));
            if committed.is_empty() {
                return None;
            }
            *background = Background3D::Clear;
            return Some("Set background");
        }
    };
    ui.ctx().data_mut(|data| data.remove::<bool>(pending));
    *background = Background3D::Panorama { path };
    Some("Set background")
}

/// Where whether `entity`'s environment has a panorama chosen and no path
/// yet is kept: by the entity, so another entity's section — or this one
/// drawn under another parent id — never reads it.
fn panorama_pending(entity: Entity) -> egui::Id {
    egui::Id::new(("environment3d_panorama_pending", entity))
}

/// The background's colours, a row each.
pub(super) fn background_colours(
    ui: &mut Ui,
    background: &mut Background3D,
) -> Option<&'static str> {
    let mut claim = None;
    let mut row = |ui: &mut Ui, label: &str, color: &mut [f32; 3]| {
        ui.label(format!("  {label}"));
        claim = claim.or(colour(ui, color, "Set background"));
        ui.end_row();
    };
    match background {
        Background3D::Clear | Background3D::Panorama { .. } => {}
        Background3D::Color(color) => row(ui, "colour", color),
        Background3D::Gradient {
            top,
            horizon,
            bottom,
        } => {
            row(ui, "top", top);
            row(ui, "horizon", horizon);
            row(ui, "bottom", bottom);
        }
    }
    claim
}
