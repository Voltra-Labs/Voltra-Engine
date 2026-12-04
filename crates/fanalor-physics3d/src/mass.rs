//! How heavy a body is, and how it resists turning, from its collider.

use fanalor_render::glam::{Mat3, Vec3};
use fanalor_scene::BodyMass3D;

use crate::colliders::Placed;

/// A body's mass properties, in the entity's own (scaled, unturned) space.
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

/// The mass properties of a dynamic body weighing `mass`, shaped by
/// `collider`.
///
/// parry gives the volume and the inertia of the shape at a density of one;
/// a total mass sets the density that weighs it, a density is used as it
/// is. A body with no collider has no shape to turn about: it keeps a
/// total mass and never rotates, as a 2D body with no collider does, and a
/// density with no volume weighs nothing and cannot be pushed.
///
/// A mass or density of zero or less, or one that is not finite, cannot be
/// pushed rather than being infinitely light: an infinite inverse mass
/// sends the body out of the world on its first contact.
pub fn of(mass: BodyMass3D, collider: Option<&Placed>) -> Mass {
    let Some(collider) = collider else {
        return match mass {
            BodyMass3D::Total(total) if total.is_finite() && total > 0.0 => Mass {
                inverse_mass: 1.0 / total,
                ..Mass::IMMOVABLE
            },
            _ => Mass::IMMOVABLE,
        };
    };
    let unit = collider.shape.mass_properties(1.0);
    let volume = unit.mass();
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
    // At density one the inverse inertia is the unit shape's; a density d
    // multiplies the inertia by d and so divides its inverse.
    let principal = unit.inv_principal_inertia / density;
    let frame = Mat3::from_quat(unit.principal_inertia_local_frame);
    Mass {
        inverse_mass: 1.0 / (volume * density),
        local_centre: collider.offset + unit.local_com,
        inverse_inertia_local: frame * Mat3::from_diagonal(principal) * frame.transpose(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_ecs::World;
    use parry3d::shape::SharedShape;

    fn placed(shape: SharedShape, offset: Vec3) -> Placed {
        let mut world = World::new();
        let pose = parry3d::math::Pose::IDENTITY;
        Placed {
            entity: world.spawn(),
            aabb: shape.compute_aabb(&pose),
            shape,
            pose,
            offset,
            dynamic: true,
        }
    }

    #[test]
    fn a_total_mass_weighs_the_body_whatever_its_size() {
        let cube = placed(SharedShape::cuboid(1.0, 1.0, 1.0), Vec3::ZERO);

        let mass = of(BodyMass3D::Total(4.0), Some(&cube));

        assert!((mass.inverse_mass - 0.25).abs() < 1e-6, "{mass:?}");
        // A solid cube of side 2 and mass 4: I = m·(2² + 2²)/12 = 8/3.
        let inertia = mass.inverse_inertia_local.inverse();
        assert!((inertia.x_axis.x - 8.0 / 3.0).abs() < 1e-4, "{inertia:?}");
    }

    #[test]
    fn a_density_weighs_by_volume() {
        let cube = placed(SharedShape::cuboid(0.5, 0.5, 0.5), Vec3::ZERO);

        let mass = of(BodyMass3D::Density(600.0), Some(&cube));

        assert!((1.0 / mass.inverse_mass - 600.0).abs() < 1e-2, "{mass:?}");
    }

    #[test]
    fn an_offset_moves_the_centre_of_mass() {
        let ball = placed(SharedShape::ball(0.5), Vec3::new(0.0, 1.0, 0.0));

        let mass = of(BodyMass3D::Total(1.0), Some(&ball));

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
            assert_eq!(of(mass, Some(&cube)), Mass::IMMOVABLE, "{mass:?}");
        }
        assert_eq!(of(BodyMass3D::Density(1.0), None), Mass::IMMOVABLE);
        assert_eq!(of(BodyMass3D::Total(2.0), None).inverse_mass, 0.5);
    }
}
