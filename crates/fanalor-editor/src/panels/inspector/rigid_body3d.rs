//! A 3D body: how it moves, how heavy it is, and what it may not do.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyMass3D, BodyType, RigidBody3D};

use super::active;

/// The body's type, mass, velocities, gravity, damping and locks.
pub(super) fn show(ui: &mut Ui, body: &mut RigidBody3D) -> Option<&'static str> {
    ui.label(RichText::new(RigidBody3D::NAME).strong())
        .on_hover_text(
            "simulated in the 3D world; the solver moves the entity's Transform3D as world \
             space, so a body is never a child. Its colliders are every Collider3D on it and \
             under it: one compound",
        );
    let mut claim = None;
    egui::Grid::new("rigid_body3d")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("type");
            egui::ComboBox::from_id_salt("rigid_body3d_type")
                .selected_text(format!("{:?}", body.body_type))
                .show_ui(ui, |ui| {
                    for option in [BodyType::Static, BodyType::Kinematic, BodyType::Dynamic] {
                        let label = format!("{option:?}");
                        if ui
                            .selectable_value(&mut body.body_type, option, label)
                            .clicked()
                        {
                            claim = Some("Set body type");
                        }
                    }
                });
            ui.end_row();

            claim = claim.or(mass(ui, &mut body.mass));

            ui.label("velocity")
                .on_hover_text("metres per second, world axes");
            claim = claim.or(vector(ui, &mut body.velocity, 0.05, "Set velocity"));
            ui.end_row();

            ui.label("spin")
                .on_hover_text("radians per second about each world axis");
            claim = claim.or(vector(
                ui,
                &mut body.angular_velocity,
                0.05,
                "Set angular velocity",
            ));
            ui.end_row();

            ui.label("gravity scale");
            claim = claim.or(active(
                &ui.add(DragValue::new(&mut body.gravity_scale).speed(0.01)),
                "Set gravity scale",
            ));
            ui.end_row();

            ui.label("damping")
                .on_hover_text("fraction of speed, then of spin, shed per second");
            ui.horizontal(|ui| {
                for value in [&mut body.linear_damping, &mut body.angular_damping] {
                    claim = claim.or(active(
                        &ui.add(DragValue::new(value).speed(0.01).range(0.0..=f32::MAX)),
                        "Set damping",
                    ));
                }
            });
            ui.end_row();

            claim = claim.or(locks(ui, "lock move", &mut body.lock_translation));
            claim = claim.or(locks(ui, "lock turn", &mut body.lock_rotation));

            ui.label("can sleep").on_hover_text(
                "stop simulating it once it and everything it rests on have been still for a \
                 moment; anything that touches or moves it wakes it",
            );
            if ui.checkbox(&mut body.can_sleep, "").changed() {
                claim = Some("Set can sleep");
            }
            ui.end_row();
        });
    claim
}

/// The mass row: a total in kilograms, or a density from the collider.
fn mass(ui: &mut Ui, mass: &mut BodyMass3D) -> Option<&'static str> {
    let mut claim = None;
    let by_density = matches!(mass, BodyMass3D::Density(_));
    ui.label(if by_density { "density" } else { "mass" })
        .on_hover_text(
            "a total in kilograms, or kilograms per cubic metre of the collider (it grows \
             with the shape); read for a dynamic body only",
        );
    ui.horizontal(|ui| {
        let (value, suffix) = match mass {
            BodyMass3D::Total(value) => (value, " kg"),
            BodyMass3D::Density(value) => (value, " kg/m³"),
        };
        claim = claim.or(active(
            &ui.add(
                DragValue::new(value)
                    .speed(0.05)
                    .range(0.0..=f32::MAX)
                    .suffix(suffix),
            ),
            "Set mass",
        ));
        let mut density = by_density;
        if ui.checkbox(&mut density, "by density").changed() {
            *mass = if density {
                BodyMass3D::Density(1000.0)
            } else {
                BodyMass3D::Total(1.0)
            };
            claim = Some("Set mass");
        }
    });
    ui.end_row();
    claim
}

/// Three drags, one per axis.
fn vector(ui: &mut Ui, value: &mut Vec3, speed: f64, label: &'static str) -> Option<&'static str> {
    let mut claim = None;
    ui.horizontal(|ui| {
        for axis in value.as_mut().iter_mut() {
            claim = claim.or(active(&ui.add(DragValue::new(axis).speed(speed)), label));
        }
    });
    claim
}

/// One checkbox per world axis.
fn locks(ui: &mut Ui, label: &str, locks: &mut [bool; 3]) -> Option<&'static str> {
    let mut claim = None;
    ui.label(label)
        .on_hover_text("world axes the body never moves along, or turns about");
    ui.horizontal(|ui| {
        for (lock, axis) in locks.iter_mut().zip(["x", "y", "z"]) {
            if ui.checkbox(lock, axis).changed() {
                claim = Some("Set body locks");
            }
        }
    });
    ui.end_row();
    claim
}
