//! The 3D sun: its colour, energy, layers and shadow.

use fanalor_core::egui::{self, RichText, Ui};
use fanalor_scene::{DirectionalLight3D, LightUnits, Photometric};

use super::light_energy;

/// The light's colour (linear, picked in sRGB), its energy — the stored
/// value in simple `units`, lux in physical ones — its layers and its
/// shadow; what it cannot draw with, under them.
pub(super) fn show(
    ui: &mut Ui,
    light: &mut DirectionalLight3D,
    units: LightUnits,
) -> Option<&'static str> {
    ui.label(RichText::new(DirectionalLight3D::NAME).strong())
        .on_hover_text(
        "lights the 3D world along the entity's −Z, every ray parallel; up to four light a view",
    );
    let mut claim = None;
    egui::Grid::new("directional_light3d")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("colour");
            // A popup, as every colour field is: see `sprite::show`.
            let popup = ui.auto_id_with("popup");
            let response = crate::panels::colour_edit::rgb(ui, &mut light.color);
            if egui::Popup::is_id_open(ui.ctx(), popup) || response.changed() {
                claim = Some("Set light colour");
            }
            ui.end_row();

            ui.label(light_energy::hint(units, "energy", "illuminance"))
                .on_hover_text(light_energy::hint(
                    units,
                    "1 is a usable sun (simple units: the illuminance over K = 1.2·2¹⁵ lux)",
                    "lux on a surface facing it: 100 000 a clear noon, 400 an office (stored as \
                     lux over K = 1.2·2¹⁵)",
                ));
            claim = claim.or(light_energy::field(
                ui,
                &mut light.energy,
                units,
                Photometric::Lux,
                "Set light energy",
            ));
            ui.end_row();
        });
    claim = claim.or(super::light_layers::show(
        ui,
        "directional_light3d_layers",
        "lights these layers",
        "lights only meshes on one of these",
        &mut light.layers,
    ));
    claim = claim.or(super::shadows3d::show(ui, &mut light.shadows));
    if let Some(problem) = light.problem() {
        ui.label(
            RichText::new(problem)
                .color(ui.visuals().error_fg_color)
                .small(),
        );
    }
    claim
}
