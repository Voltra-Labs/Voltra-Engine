//! The sections of how an entity takes part in the 3D simulation: its body
//! and its collider.

use fanalor_core::egui::Ui;
use fanalor_core::UiFrame;
use fanalor_ecs::Entity;
use fanalor_scene::{Collider3D, RigidBody3D};

use super::super::{collider3d, mixed, rigid_body3d};
use super::gate;
use crate::multi_edit::MultiEdit;

/// The 3D body and collider sections `entity` has; what to call the edit
/// one of them is in the middle of, if any.
pub(super) fn show(
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    entity: Entity,
    multi: &mut MultiEdit,
) -> Option<&'static str> {
    let mut claim = None;
    if let Some(body) = gate(
        frame.world.get_mut::<RigidBody3D>(entity),
        multi,
        RigidBody3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[RigidBody3D::NAME]);
        claim = claim.or(rigid_body3d::show(ui, body));
    }
    // The body is read for the collider's problem line: a mesh on a dynamic
    // body is refused, and says so under the shape.
    let body = frame.world.get::<RigidBody3D>(entity).copied();
    if let Some(collider) = gate(
        frame.world.get_mut::<Collider3D>(entity),
        multi,
        Collider3D::NAME,
    ) {
        ui.separator();
        mixed::marker(ui, multi, &[Collider3D::NAME]);
        claim = claim.or(collider3d::show(ui, collider, body.as_ref()));
    }
    claim
}
