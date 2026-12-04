//! A 3D point light, and the fields it shares with a spot light.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::{LightUnits, Photometric, PointLight3D};

use super::mixed::{self, Fields};
use super::{active, light_energy};

/// The light's colour (linear, picked in sRGB), energy, range and layers;
/// what it cannot draw with, under them. A field the selection differs
/// on shows `—` or a marked label.
pub(super) fn show(
    ui: &mut Ui,
    light: &mut PointLight3D,
    units: LightUnits,
    fields: Fields<'_>,
) -> Option<&'static str> {
    ui.label(RichText::new(PointLight3D::NAME).strong())
        .on_hover_text(
            "lights the 3D world from the entity's position, every way, by the inverse square to \
         nothing at its range; a mesh is lit by the eight lights that matter most to it",
        );
    let mut claim = None;
    egui::Grid::new("point_light3d")
        .num_columns(2)
        .show(ui, |ui| {
            claim = shared(
                ui,
                (&mut light.color, &mut light.energy, &mut light.range),
                units,
                Photometric::PointLumens,
                fields,
            );
        });
    claim = claim.or(super::light_layers::show(
        ui,
        "point_light3d_layers",
        "lights these layers",
        "lights only meshes on one of these",
        &mut light.layers,
    ));
    problem(ui, light.problem());
    claim
}

/// The colour, energy and range rows of a point or spot light, in a grid:
/// the energy as it is stored in simple `units`; in physical ones its flux
/// in lumens (`lumens`: all round for a point, a spot's for a spot) and
/// its intensity in candela, either typed.
/// Each shows whether `fields` differ on it.
pub(super) fn shared(
    ui: &mut Ui,
    (color, energy, range): (&mut [f32; 3], &mut f32, &mut f32),
    units: LightUnits,
    lumens: Photometric,
    fields: Fields<'_>,
) -> Option<&'static str> {
    let mut claim = None;
    mixed::label(ui, "colour", fields.field("color"));
    let popup = ui.auto_id_with("popup");
    let response = crate::panels::colour_edit::rgb(ui, color);
    if fields.field("color") {
        crate::panels::colour_edit::mark_mixed(ui, &response);
    }
    if egui::Popup::is_id_open(ui.ctx(), popup) || response.changed() {
        claim = Some("Set light colour");
    }
    ui.end_row();

    match units {
        LightUnits::Simple => {
            ui.label("energy").on_hover_text(
                "at 1 m, 1 lights as a sun of 1 does (simple units: the intensity over K = \
                 1.2·2¹⁵ cd)",
            );
            claim = claim.or(light_energy::light_field(
                ui,
                energy,
                units,
                Photometric::Candela,
                fields,
                "Set light energy",
            ));
            ui.end_row();
        }
        LightUnits::Physical => {
            let spot = lumens == Photometric::SpotLumens;
            ui.label(if spot { "flux (decoupled)" } else { "flux" })
                .on_hover_text(if spot {
                    "lumens decoupled from the cone: π times its candela whatever its angle, so \
                 narrowing the cone keeps it as bright (Unreal's and Godot's spot lumens); \
                 not the light that leaves through the cone"
                } else {
                    "lumens, all round: 4π times its candela — a 60 W bulb's 800"
                });
            claim = claim.or(light_energy::light_field(
                ui,
                energy,
                units,
                lumens,
                fields,
                "Set light energy",
            ));
            ui.end_row();
            ui.label("intensity")
                .on_hover_text("candela: the light along any one ray (stored as cd over K)");
            claim = claim.or(light_energy::light_field(
                ui,
                energy,
                units,
                Photometric::Candela,
                fields,
                "Set light energy",
            ));
            ui.end_row();
        }
    }

    ui.label("range")
        .on_hover_text("metres to where it gives nothing; not scaled with the entity");
    let drag = DragValue::new(range)
        .speed(0.05)
        .range(0.0..=f32::MAX)
        .suffix(" m");
    let response = mixed::drag(ui, drag, fields, vec![Step::Field("range")]);
    claim = claim.or(active(&response, "Set light range"));
    ui.end_row();
    claim
}

/// What a light cannot draw with, in the error colour.
pub(super) fn problem(ui: &mut Ui, problem: Option<&'static str>) {
    if let Some(problem) = problem {
        ui.label(
            RichText::new(problem)
                .color(ui.visuals().error_fg_color)
                .small(),
        );
    }
}
