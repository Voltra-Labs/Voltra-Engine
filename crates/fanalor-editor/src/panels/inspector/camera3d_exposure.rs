//! A 3D camera's exposure: manual or automatic, read under physical light
//! units.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_render::render3d::Exposure3D;
use fanalor_scene::LightUnits;

use super::active;

/// The kinds of exposure, as the dropdown names them.
const KINDS: [&str; 2] = ["Manual", "Auto"];

/// The exposure's kind and numbers. Under simple `units` it is shown but
/// greyed, with why: every camera is then exposed at EV100 15.
pub(super) fn show(
    ui: &mut Ui,
    exposure: &mut Exposure3D,
    units: LightUnits,
) -> Option<&'static str> {
    let mut claim = None;
    ui.add_enabled_ui(units == LightUnits::Physical, |ui| {
        egui::Grid::new("camera3d_exposure")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("exposure").on_hover_text(
                    "EV100: the light is multiplied by 2^(15 − EV100) before the curve — one \
                     more halves it. Auto meters the picture and adapts like an eye.",
                );
                let kind = match exposure {
                    Exposure3D::Manual { .. } => KINDS[0],
                    Exposure3D::Auto { .. } => KINDS[1],
                };
                let mut picked = kind;
                egui::ComboBox::from_id_salt("camera3d_exposure_kind")
                    .selected_text(kind)
                    .show_ui(ui, |ui| {
                        for option in KINDS {
                            ui.selectable_value(&mut picked, option, option);
                        }
                    });
                if picked != kind {
                    *exposure = switched(*exposure);
                    claim = Some("Set exposure");
                }
                ui.end_row();
                claim = claim.or(fields(ui, exposure));
            });
    });
    if units == LightUnits::Simple {
        ui.label(
            RichText::new("simple light units: exposed at EV100 15 (Project Settings → Render)")
                .weak()
                .small(),
        );
    } else if let Some(problem) = exposure.problem() {
        ui.label(
            RichText::new(problem)
                .color(ui.visuals().error_fg_color)
                .small(),
        );
    }
    claim
}

/// The rows of `exposure`'s own numbers.
fn fields(ui: &mut Ui, exposure: &mut Exposure3D) -> Option<&'static str> {
    let mut claim = None;
    // EV100s within what a camera is exposed at; compensation and speeds
    // within what is useful — a typed 1e30 is held, never drawn.
    let ev = Exposure3D::MIN_EV100..=Exposure3D::MAX_EV100;
    let mut row = |ui: &mut Ui,
                   label: &str,
                   hint: &str,
                   value: &mut f32,
                   range: std::ops::RangeInclusive<f32>,
                   suffix: &str| {
        ui.label(label).on_hover_text(hint);
        claim = claim.or(active(
            &ui.add(
                DragValue::new(value)
                    .speed(0.05)
                    .range(range)
                    .suffix(suffix),
            ),
            "Set exposure",
        ));
        ui.end_row();
    };
    match exposure {
        Exposure3D::Manual { ev100 } => row(
            ui,
            "EV100",
            "15 a sunny day, 12 overcast, 7 indoors, 2 a lit street at night",
            ev100,
            ev.clone(),
            "",
        ),
        Exposure3D::Auto {
            min_ev100,
            max_ev100,
            compensation,
            speed_up,
            speed_down,
        } => {
            row(
                ui,
                "min EV100",
                "the darkest scene it adapts to",
                min_ev100,
                ev.clone(),
                "",
            );
            row(
                ui,
                "max EV100",
                "the brightest scene it adapts to",
                max_ev100,
                ev.clone(),
                "",
            );
            row(
                ui,
                "compensation",
                "EV taken off what it meters: positive brightens",
                compensation,
                -20.0..=20.0,
                " EV",
            );
            row(
                ui,
                "speed up",
                "EV a second it rises at when the scene brightens",
                speed_up,
                0.0..=100.0,
                " EV/s",
            );
            row(
                ui,
                "speed down",
                "EV a second it falls at when the scene darkens",
                speed_down,
                0.0..=100.0,
                " EV/s",
            );
        }
    }
    claim
}

/// `exposure` as the other kind: a manual one at EV100 15 (the light as
/// stored), an automatic one with its defaults — which starts at what it
/// meters.
fn switched(exposure: Exposure3D) -> Exposure3D {
    match exposure {
        Exposure3D::Manual { .. } => Exposure3D::AUTO,
        Exposure3D::Auto { .. } => Exposure3D::SIMPLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_kinds_lands_on_the_defaults() {
        assert_eq!(
            switched(Exposure3D::Manual { ev100: 9.0 }),
            Exposure3D::AUTO
        );
        assert_eq!(switched(Exposure3D::AUTO), Exposure3D::SIMPLE);
    }
}
