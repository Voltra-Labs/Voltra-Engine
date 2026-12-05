//! A 3D collider: which kind of shape, its sizes, and its offset.

use fanalor_assets::MeshPath;
use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, ColliderShape3D, RigidBody3D};

use super::active;

/// The kinds offered, in the order the dropdown lists them.
const KINDS: [&str; 6] = ["Sphere", "Box", "Capsule", "Cylinder", "ConvexHull", "Mesh"];

/// The collider's kind, sizes and offset; why it cannot collide on this
/// entity, if it cannot, under them.
pub(super) fn show(
    ui: &mut Ui,
    collider: &mut Collider3D,
    body: Option<&RigidBody3D>,
) -> Option<&'static str> {
    ui.label(RichText::new(Collider3D::NAME).strong())
        .on_hover_text("the shape it collides as, in the entity's space, scaled with it");
    let mut claim = None;
    let mut kind = collider.shape.kind();
    egui::ComboBox::from_id_salt("collider3d_kind")
        .selected_text(kind)
        .show_ui(ui, |ui| {
            for option in KINDS {
                ui.selectable_value(&mut kind, option, option);
            }
        });
    if kind != collider.shape.kind() {
        collider.shape = converted(&collider.shape, kind);
        claim = Some("Change collider shape");
    }
    egui::Grid::new("collider3d").num_columns(2).show(ui, |ui| {
        claim = claim.or(sizes(ui, &mut collider.shape));
        ui.label("offset")
            .on_hover_text("where the shape's centre sits, in the entity's space");
        ui.horizontal(|ui| {
            for axis in collider.offset.as_mut().iter_mut() {
                claim = claim.or(active(
                    &ui.add(DragValue::new(axis).speed(0.01)),
                    "Move collider",
                ));
            }
        });
        ui.end_row();
    });
    if let Some(problem) = collider.problem(body) {
        ui.label(
            RichText::new(problem)
                .color(ui.visuals().error_fg_color)
                .small(),
        );
    }
    claim
}

/// The rows of the shape's own sizes.
fn sizes(ui: &mut Ui, shape: &mut ColliderShape3D) -> Option<&'static str> {
    match shape {
        ColliderShape3D::Sphere { radius } => length(ui, "radius", radius),
        ColliderShape3D::Box { half_extents } => {
            let mut claim = None;
            ui.label("half size")
                .on_hover_text("half the width, height and depth");
            ui.horizontal(|ui| {
                for axis in half_extents.as_mut().iter_mut() {
                    claim = claim.or(drag(ui, axis));
                }
            });
            ui.end_row();
            claim
        }
        ColliderShape3D::Capsule {
            half_height,
            radius,
        }
        | ColliderShape3D::Cylinder {
            half_height,
            radius,
        } => length(ui, "half height", half_height).or(length(ui, "radius", radius)),
        ColliderShape3D::ConvexHull { points } => {
            ui.label("points");
            ui.label(format!("{} (set from a file or a model)", points.len()));
            ui.end_row();
            None
        }
        ColliderShape3D::Mesh { mesh, convex } => {
            ui.label("mesh");
            let mut text = mesh.to_string();
            let response = ui.text_edit_singleline(&mut text);
            let mut claim = None;
            if response.changed() {
                if let Ok(parsed) = MeshPath::parse(&text) {
                    *mesh = parsed;
                    claim = Some("Set collider mesh");
                }
            }
            ui.end_row();
            ui.label("convex").on_hover_text(
                "collide as the hull wrapped round the mesh, which a moving body can use, \
                 rather than as its exact triangles, which only static geometry can",
            );
            if ui.checkbox(convex, "").changed() {
                claim = Some("Set collider convex");
            }
            ui.end_row();
            claim
        }
    }
}

/// One labelled length.
fn length(ui: &mut Ui, label: &str, value: &mut f32) -> Option<&'static str> {
    ui.label(label);
    let claim = drag(ui, value);
    ui.end_row();
    claim
}

/// A metre drag that cannot go below zero.
fn drag(ui: &mut Ui, value: &mut f32) -> Option<&'static str> {
    active(
        &ui.add(
            DragValue::new(value)
                .speed(0.01)
                .range(0.0..=f32::MAX)
                .suffix(" m"),
        ),
        "Resize collider",
    )
}

/// `shape` as `kind`, at about the size it had: a box's largest half
/// extent becomes a radius, and so on, so switching kinds keeps the
/// collider around what it covered.
fn converted(shape: &ColliderShape3D, kind: &str) -> ColliderShape3D {
    let half = match shape {
        ColliderShape3D::Sphere { radius } => Vec3::splat(*radius),
        ColliderShape3D::Box { half_extents } => *half_extents,
        ColliderShape3D::Capsule {
            half_height,
            radius,
        }
        | ColliderShape3D::Cylinder {
            half_height,
            radius,
        } => Vec3::new(*radius, *half_height, *radius),
        ColliderShape3D::ConvexHull { points } => points
            .iter()
            .fold(Vec3::ZERO, |most, point| most.max(point.abs())),
        ColliderShape3D::Mesh { .. } => Vec3::splat(0.5),
    };
    let half = if half.min_element() > 0.0 {
        half
    } else {
        Vec3::splat(0.5)
    };
    match kind {
        "Sphere" => ColliderShape3D::Sphere {
            radius: half.max_element(),
        },
        "Capsule" => ColliderShape3D::Capsule {
            half_height: half.y,
            radius: half.x.max(half.z),
        },
        "Cylinder" => ColliderShape3D::Cylinder {
            half_height: half.y,
            radius: half.x.max(half.z),
        },
        "ConvexHull" => ColliderShape3D::ConvexHull {
            points: [-1.0f32, 1.0]
                .iter()
                .flat_map(|&x| [-1.0f32, 1.0].map(move |y| (x, y)))
                .flat_map(|(x, y)| [-1.0f32, 1.0].map(move |z| Vec3::new(x, y, z) * half))
                .collect(),
        },
        "Mesh" => ColliderShape3D::Mesh {
            mesh: MeshPath::default(),
            convex: false,
        },
        _ => ColliderShape3D::Box { half_extents: half },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_kind_keeps_about_the_size() {
        let shape = ColliderShape3D::Box {
            half_extents: Vec3::new(0.5, 1.0, 0.25),
        };

        assert_eq!(
            converted(&shape, "Capsule"),
            ColliderShape3D::Capsule {
                half_height: 1.0,
                radius: 0.5
            }
        );
        let hull = converted(&shape, "ConvexHull");
        assert_eq!(converted(&hull, "Box"), shape);
    }
}
