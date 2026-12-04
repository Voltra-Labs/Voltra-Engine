//! The 3D world's surroundings: its ambient light, background and fog.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_ecs::Entity;
use fanalor_scene::{Ambient3D, Environment3D, Fog3D, LightUnits, Photometric};

use super::{active, light_energy};

mod background;

use background::{background, background_colours, panorama};

/// The ambient light — a colour (linear, picked in sRGB) or the sky's own
/// — and its energy, the background — the camera's clear, a colour, a
/// gradient sky or a panorama (a `.hdr` typed or dropped) — and the fog,
/// on or off; what cannot be drawn, under them. `entity` is the one it is
/// on, which a panorama chosen before its path is remembered by.
pub(super) fn show(
    ui: &mut Ui,
    entity: Entity,
    environment: &mut Environment3D,
    units: LightUnits,
) -> Option<&'static str> {
    ui.label(RichText::new(Environment3D::NAME).strong()).on_hover_text(
        "on a camera, that camera's; on any other entity, the world's, for every camera without one",
    );
    let mut claim = None;
    egui::Grid::new("environment3d")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("ambient").on_hover_text(
                "what lights a surface facing away from every light: a uniform colour, or the \
                 background's own light — a panorama's or a gradient's irradiance and reflections",
            );
            claim = claim.or(ambient(ui, &mut environment.ambient));
            ui.end_row();

            claim = claim.or(ambient_energy(ui, environment, units));

            ui.label("background")
                .on_hover_text("what is drawn where no mesh is");
            claim = claim.or(background(ui, entity, &mut environment.background));
            ui.end_row();
            claim = claim.or(background_colours(ui, &mut environment.background));
            claim = claim.or(panorama(ui, entity, &mut environment.background));

            ui.label("fog").on_hover_text(
                "a medium filling the world, denser below its height: distant things fade into it",
            );
            let mut on = environment.fog.is_some();
            if ui.checkbox(&mut on, "").changed() {
                environment.fog = on.then(Fog3D::default);
                claim = claim.or(Some("Set fog"));
            }
            ui.end_row();
            if let Some(fog) = &mut environment.fog {
                claim = claim.or(fog_fields(ui, fog));
            }
        });
    if let Some(problem) = environment.problem() {
        ui.label(
            RichText::new(problem)
                .color(ui.visuals().error_fg_color)
                .small(),
        );
    }
    claim
}

/// The ambient energy row: under physical `units` a colour's ambient as
/// the luminance, in nits, of a white sky lighting that much; the sky's own
/// light is in its file, so with `FromSky` it stays a multiplier.
fn ambient_energy(
    ui: &mut Ui,
    environment: &mut Environment3D,
    units: LightUnits,
) -> Option<&'static str> {
    let from_sky = environment.ambient == Ambient3D::FromSky;
    let claim = if units == LightUnits::Physical && !from_sky {
        ui.label("ambient luminance").on_hover_text(
            "nits of a uniform sky giving the ambient colour (stored as nits over K = 1.2·2¹⁵)",
        );
        light_energy::field(
            ui,
            &mut environment.ambient_energy,
            units,
            Photometric::Nits,
            "Set ambient",
        )
    } else {
        ui.label("ambient energy").on_hover_text(if from_sky {
            "what the sky's light is multiplied by: a panorama's texel of 1 is K = 1.2·2¹⁵ nits"
        } else {
            "what the ambient colour is multiplied by"
        });
        active(
            &ui.add(
                DragValue::new(&mut environment.ambient_energy)
                    .speed(0.01)
                    .range(0.0..=f32::MAX)
                    .suffix(if from_sky { "×" } else { "" }),
            ),
            "Set ambient",
        )
    };
    ui.end_row();
    claim
}

/// A colour field, linear, picked in sRGB: written only when changed.
pub(super) fn colour(
    ui: &mut Ui,
    color: &mut [f32; 3],
    label: &'static str,
) -> Option<&'static str> {
    // A popup, as every colour field is: see `sprite::show`.
    let popup = ui.auto_id_with("popup");
    let response = crate::panels::colour_edit::rgb(ui, color);
    (egui::Popup::is_id_open(ui.ctx(), popup) || response.changed()).then_some(label)
}

/// Where the ambient comes from — a colour, or the sky — and the colour's
/// field when it is one.
fn ambient(ui: &mut Ui, ambient: &mut Ambient3D) -> Option<&'static str> {
    let mut claim = None;
    ui.horizontal(|ui| {
        let shown = match ambient {
            Ambient3D::Color(_) => "colour",
            Ambient3D::FromSky => "from the sky",
        };
        egui::ComboBox::from_id_salt("environment3d_ambient")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                let choices = [
                    (
                        "colour",
                        Ambient3D::Color([Environment3D::DEFAULT_AMBIENT; 3]),
                    ),
                    ("from the sky", Ambient3D::FromSky),
                ];
                for (label, choice) in choices {
                    let chosen = std::mem::discriminant(ambient) == std::mem::discriminant(&choice);
                    if ui.selectable_label(chosen, label).clicked() && !chosen {
                        *ambient = choice;
                        claim = Some("Set ambient");
                    }
                }
            });
        if let Ambient3D::Color(color) = ambient {
            claim = claim.or(colour(ui, color, "Set ambient"));
        }
    });
    claim
}

/// The fog's colour, density, height, falloff and sky tint, a row each.
fn fog_fields(ui: &mut Ui, fog: &mut Fog3D) -> Option<&'static str> {
    let mut claim = None;
    ui.label("  colour");
    claim = claim.or(colour(ui, &mut fog.color, "Set fog"));
    ui.end_row();
    let rows: [(&str, &mut f32, f64, &str); 4] = [
        (
            "  density",
            &mut fog.density,
            0.0005,
            "per metre at its height; at 0.01 half the light is gone in some 69 m",
        ),
        (
            "  height",
            &mut fog.height,
            0.05,
            "metres: where it is as dense as said",
        ),
        (
            "  height falloff",
            &mut fog.height_falloff,
            0.005,
            "how fast it thins upward, per metre; 0 the same everywhere",
        ),
        (
            "  sky tint",
            &mut fog.sky_tint,
            0.01,
            "how much the sky behind replaces the fog's colour: 0 none, 1 all",
        ),
    ];
    for (label, value, speed, hint) in rows {
        ui.label(label).on_hover_text(hint);
        let mut drag = DragValue::new(value).speed(speed);
        drag = match label.trim() {
            "height" => drag,
            "sky tint" => drag.range(0.0..=1.0),
            _ => drag.range(0.0..=f32::MAX),
        };
        claim = claim.or(active(&ui.add(drag), "Set fog"));
        ui.end_row();
    }
    claim
}
