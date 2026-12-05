//! How heavy a body is, and how it resists turning, from its colliders —
//! every solid one of its compound, summed.

use fanalor_render::glam::{Mat3, Vec3};
use fanalor_scene::BodyMass3D;

use crate::colliders::Placed;

/// A body's mass properties, in its own frame: its translation and
/// rotation, unscaled (a collider's scale is already in its geometry).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mass {
    /// `1 / mass`, or zero for a body nothing can push.
    pub inverse_mass: f32,
    /// The centre of mass, relative to the entity's origin.
    pub local_centre: Vec3,
    /// The inverse inertia tensor about the centre of mass, in the
    /// entity's axes. Zero for a body nothing can turn.
    pub inverse_inertia_local: Mat3,
}

impl Mass {
    /// Nothing moves it and nothing turns it.
    pub const IMMOVABLE: Self = Self {
        inverse_mass: 0.0,
        local_centre: Vec3::ZERO,
        inverse_inertia_local: Mat3::ZERO,
    };
}

/// The mass properties of a dynamic body weighing `mass`, shaped by its
/// solid `colliders` — the compound: every collider on its entity and on
/// its descendants, each placed in the body's frame ([`Placed::local`]).
///
/// parry gives each shape's volume and inertia at a density of one. A
/// total mass is spread at one density over the whole compound's volume —
/// a crate of two boxes, one twice the size of the other, weighs two
/// thirds in the big one — and a density is used as it is. The
/// compound's centre is the colliders' centres weighted by mass, and its
/// inertia their tensors turned into the body's axes and moved to that
/// centre (the parallel axis theorem), summed: Rapier's and Avian's
/// compound, which Unity and Godot compute the same way.
///
/// A body with no collider has no shape to turn about: it keeps a total
/// mass and never rotates, as a 2D body with no collider does, and a
/// density with no volume weighs nothing and cannot be pushed. A mass or
/// density of zero or less, or one that is not finite, cannot be pushed
/// rather than being infinitely light: an infinite inverse mass sends the
/// body out of the world on its first contact.
pub fn of(mass: BodyMass3D, colliders: &[&Placed]) -> Mass {
    if colliders.is_empty() {
        return match mass {
            BodyMass3D::Total(total) if total.is_finite() && total > 0.0 => Mass {
                inverse_mass: 1.0 / total,
                ..Mass::IMMOVABLE
            },
            _ => Mass::IMMOVABLE,
        };
    }
    // One pass at density one, no allocation: every sum below is linear
    // in the density, so it is applied once at the end. The inertia is
    // summed about the body's origin and moved to the centre after.
    let mut volume = 0.0;
    let mut moment = Vec3::ZERO;
    let mut about_origin = Mat3::ZERO;
    for collider in colliders {
        let unit = collider.shape.mass_properties(1.0);
        let principal =
            unit.inv_principal_inertia
                .map(|inverse| if inverse > 0.0 { 1.0 / inverse } else { 0.0 });
        let axes = Mat3::from_quat(collider.local.rotation * unit.principal_inertia_local_frame);
        let centre = collider.local * unit.local_com;
        volume += unit.mass();
        moment += centre * unit.mass();
        about_origin +=
            axes * Mat3::from_diagonal(principal) * axes.transpose() + shifted(unit.mass(), centre);
    }
    if !(volume.is_finite() && volume > 0.0) {
        return Mass::IMMOVABLE;
    }
    let density = match mass {
        BodyMass3D::Total(total) => total / volume,
        BodyMass3D::Density(density) => density,
    };
    if !(density.is_finite() && density > 0.0) {
        return Mass::IMMOVABLE;
    }
    let centre = moment / volume;
    // The parallel axis theorem backwards: from the origin to the centre.
    let inertia = (about_origin - shifted(volume, centre)) * density;
    let inverse = inertia.inverse();
    Mass {
        inverse_mass: 1.0 / (volume * density),
        local_centre: centre,
        // A compound too thin to turn about some axis — or a sum gone
        // non-finite — does not turn at all rather than spin at infinity.
        inverse_inertia_local: if inertia.determinant() > 0.0 && inverse.is_finite() {
            inverse
        } else {
            Mat3::ZERO
        },
    }
}

/// What a point `mass` at `offset` from the centre adds to the inertia:
/// `m (|d|² I − d dᵀ)`.
fn shifted(mass: f32, offset: Vec3) -> Mat3 {
    let outer = Mat3::from_cols(offset * offset.x, offset * offset.y, offset * offset.z);
    (Mat3::from_diagonal(Vec3::splat(offset.length_squared())) - outer) * mass
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_ecs::World;
    use fanalor_scene::CollisionLayers;
    use parry3d::math::Pose;
    use parry3d::shape::SharedShape;

    fn placed(shape: SharedShape, offset: Vec3) -> Placed {
        let mut world = World::new();
        let entity = world.spawn();
        let local = Pose::from_translation(offset);
        Placed {
            entity,
            owner: entity,
            aabb: shape.compute_aabb(&local),
            shape,
            pose: local,
            frame: Pose::IDENTITY,
            local,
            dynamic: true,
            sensor: false,
            layers: CollisionLayers::default(),
            material: None,
        }
    }

    #[test]
    fn a_total_mass_weighs_the_body_whatever_its_size() {
        let cube = placed(SharedShape::cuboid(1.0, 1.0, 1.0), Vec3::ZERO);

        let mass = of(BodyMass3D::Total(4.0), &[&cube]);

        assert!((mass.inverse_mass - 0.25).abs() < 1e-6, "{mass:?}");
        // A solid cube of side 2 and mass 4: I = m·(2² + 2²)/12 = 8/3.
        let inertia = mass.inverse_inertia_local.inverse();
        assert!((inertia.x_axis.x - 8.0 / 3.0).abs() < 1e-4, "{inertia:?}");
    }

    #[test]
    fn a_density_weighs_by_volume() {
        let cube = placed(SharedShape::cuboid(0.5, 0.5, 0.5), Vec3::ZERO);

        let mass = of(BodyMass3D::Density(600.0), &[&cube]);

        assert!((1.0 / mass.inverse_mass - 600.0).abs() < 1e-2, "{mass:?}");
    }

    #[test]
    fn an_offset_moves_the_centre_of_mass() {
        let ball = placed(SharedShape::ball(0.5), Vec3::new(0.0, 1.0, 0.0));

        let mass = of(BodyMass3D::Total(1.0), &[&ball]);

        assert!((mass.local_centre - Vec3::Y).length() < 1e-6);
    }

    #[test]
    fn nonsense_masses_cannot_be_pushed() {
        let cube = placed(SharedShape::cuboid(0.5, 0.5, 0.5), Vec3::ZERO);

        for mass in [
            BodyMass3D::Total(0.0),
            BodyMass3D::Total(-1.0),
            BodyMass3D::Density(f32::NAN),
        ] {
            assert_eq!(of(mass, &[&cube]), Mass::IMMOVABLE, "{mass:?}");
        }
        assert_eq!(of(BodyMass3D::Density(1.0), &[]), Mass::IMMOVABLE);
        assert_eq!(of(BodyMass3D::Total(2.0), &[]).inverse_mass, 0.5);
    }

    #[test]
    fn a_point_mass_off_centre_adds_its_parallel_axis_term() {
        // 2 kg one metre along x: nothing about x, 2 kg·m² about y and z.
        let shifted = shifted(2.0, Vec3::X);

        assert_eq!(shifted.x_axis.x, 0.0);
        assert_eq!(shifted.y_axis.y, 2.0);
        assert_eq!(shifted.z_axis.z, 2.0);
    }
}
