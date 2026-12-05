//! A stored `energy` edited in the project's light units: as it is in
//! simple units, as lux, lumens, candela or nits in physical ones.

use fanalor_core::egui::{DragValue, Ui};
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::{LightUnits, Photometric};

use super::active;
use super::mixed::{self, Fields};

/// A drag field over `energy`, shown in `units`: the stored value in
/// simple units, `quantity` in physical ones. Written only when dragged or
/// typed — switching units, or looking, never rewrites the stored number.
/// `action` names the edit.
pub(super) fn field(
    ui: &mut Ui,
    energy: &mut f32,
    units: LightUnits,
    quantity: Photometric,
    action: &'static str,
) -> Option<&'static str> {
    shown_field(ui, energy, (units, quantity), None, action)
}

/// [`field`] for a light's `energy` field, shown `—` when `fields` differ
/// on it ([`mixed::drag`]).
pub(super) fn light_field(
    ui: &mut Ui,
    energy: &mut f32,
    units: LightUnits,
    quantity: Photometric,
    fields: Fields<'_>,
    action: &'static str,
) -> Option<&'static str> {
    shown_field(ui, energy, (units, quantity), Some(fields), action)
}

/// [`field`], through [`mixed::drag`] at the field `energy` when `fields`
/// are given.
fn shown_field(
    ui: &mut Ui,
    energy: &mut f32,
    (units, quantity): (LightUnits, Photometric),
    fields: Option<Fields<'_>>,
    action: &'static str,
) -> Option<&'static str> {
    let add = |ui: &mut Ui, drag: DragValue<'_>| match fields {
        Some(fields) => mixed::drag(ui, drag, fields, vec![Step::Field("energy")]),
        None => ui.add(drag),
    };
    match units {
        LightUnits::Simple => {
            let drag = DragValue::new(energy).speed(0.01).range(0.0..=f32::MAX);
            active(&add(ui, drag), action)
        }
        LightUnits::Physical => {
            let mut shown = quantity.from_energy(*energy);
            // A hundredth of the value a pixel, at least a hundredth of a
            // unit: a lamp's 800 lm and the sun's 100 000 lx both drag.
            let speed = (shown.abs() * 0.01).max(0.01);
            let drag = DragValue::new(&mut shown)
                .speed(speed)
                .range(0.0..=f64::MAX)
                .max_decimals(3)
                .suffix(format!(" {}", quantity.unit()));
            let response = add(ui, drag);
            if response.changed() {
                *energy = stored(quantity, shown, *energy);
            }
            active(&response, action)
        }
    }
}

/// The energy stored for `shown` of `quantity`; `was` when the shown value
/// is what `was` already shows — a click that moves nothing writes
/// nothing.
fn stored(quantity: Photometric, shown: f64, was: f32) -> f32 {
    if quantity.from_energy(was) == shown {
        was
    } else {
        quantity.to_energy(shown)
    }
}

/// The hover text of an energy field: what the number means in `units`.
pub(super) fn hint(
    units: LightUnits,
    simple: &'static str,
    physical: &'static str,
) -> &'static str {
    match units {
        LightUnits::Simple => simple,
        LightUnits::Physical => physical,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showing_a_value_again_stores_the_same_bits() {
        for energy in [0.0f32, 0.1, 1.0, 2.543_43, 7.25e-3] {
            for quantity in [
                Photometric::Lux,
                Photometric::PointLumens,
                Photometric::Nits,
            ] {
                let shown = quantity.from_energy(energy);
                assert_eq!(stored(quantity, shown, energy).to_bits(), energy.to_bits());
            }
        }
        let sun = stored(Photometric::Lux, 100_000.0, 1.0);
        assert!((sun - 2.543).abs() < 1e-3, "{sun}");
    }
}
