//! A directional light's shadow: on or off, and its knobs.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_scene::Shadows3D;

use super::active;

/// Whether the light casts, and when it does its cascades, distance,
/// biases and split; what the shadow cannot be drawn with, under them.
pub(super) fn show(ui: &mut Ui, shadows: &mut Option<Shadows3D>) -> Option<&'static str> {
    let mut claim = None;
    let mut on = shadows.is_some();
    if ui
        .checkbox(&mut on, "casts shadows")
        .on_hover_text(
            "one directional light a view casts: the first by entity; a second is drawn unshadowed",
        )
        .changed()
    {
        *shadows = on.then(Shadows3D::default);
        claim = Some(if on {
            "Cast shadows"
        } else {
            "Stop casting shadows"
        });
    }
    let Some(shadows) = shadows else {
        return claim;
    };
    egui::Grid::new("shadows3d").num_columns(2).show(ui, |ui| {
        ui.label("cascades")
            .on_hover_text("slices of the view with a shadow map layer each: sharper near the eye");
        claim = claim.or(active(
            &ui.add(DragValue::new(&mut shadows.cascades).range(1..=4)),
            "Set shadow cascades",
        ));
        ui.end_row();

        ui.label("max distance")
            .on_hover_text("how far from the eye shadows reach, in metres; they fade out before it");
        claim = claim.or(active(
            &ui.add(
                DragValue::new(&mut shadows.max_distance)
                    .speed(0.5)
                    .range(0.1..=f32::MAX)
                    .suffix(" m"),
            ),
            "Set shadow distance",
        ));
        ui.end_row();

        ui.label("bias").on_hover_text(
            "texels a lit point is moved toward the light: more if lit surfaces speckle (acne), \
             less if shadows float off what casts them",
        );
        claim = claim.or(active(
            &ui.add(
                DragValue::new(&mut shadows.bias)
                    .speed(0.01)
                    .range(0.0..=f32::MAX),
            ),
            "Set shadow bias",
        ));
        ui.end_row();

        ui.label("normal bias").on_hover_text(
            "texels a lit point is moved along its normal, times the sine of its angle to the \
             light: the cure for acne where the light grazes",
        );
        claim = claim.or(active(
            &ui.add(
                DragValue::new(&mut shadows.normal_bias)
                    .speed(0.01)
                    .range(0.0..=f32::MAX),
            ),
            "Set shadow normal bias",
        ));
        ui.end_row();

        ui.label("split blend").on_hover_text(
            "0 splits the cascades evenly by distance, 1 by its logarithm: more texels near the eye",
        );
        claim = claim.or(active(
            &ui.add(
                DragValue::new(&mut shadows.split_blend)
                    .speed(0.01)
                    .range(0.0..=1.0),
            ),
            "Set shadow split",
        ));
        ui.end_row();
    });
    if let Some(problem) = shadows.problem() {
        ui.label(
            RichText::new(problem)
                .color(ui.visuals().error_fg_color)
                .small(),
        );
    }
    claim
}
