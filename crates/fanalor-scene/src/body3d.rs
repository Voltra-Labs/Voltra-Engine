//! What moves in the 3D world, and how much it resists being moved.

use fanalor_render::glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::BodyType;

/// How a 3D body's mass is given: outright, or from its collider's volume.
///
/// Both, because both are what an author knows at different times: a
/// character is "80 kg" whatever its capsule, while a crate is "wood" and
/// should weigh twice as much when it is made twice as big. Godot gives a
/// mass, Unity a mass with an "automatic" switch, Avian and Rapier either —
/// the last shape is the one that serves both cases.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum BodyMass3D {
    /// The whole body's mass, in kilograms, whatever its size.
    Total(f32),
    /// Kilograms per cubic metre of the collider: the mass grows with the
    /// shape and its scale. Water is 1000, wood about 600.
    Density(f32),
}

impl Default for BodyMass3D {
    /// One kilogram, as Godot's and Unity's default body weighs.
    fn default() -> Self {
        Self::Total(1.0)
    }
}

/// A body in the 3D simulation.
///
/// The twin of [`RigidBody2D`](crate::RigidBody2D), with the same
/// [`BodyType`] and the same names where the meaning is the same. The
/// differences are the dimension's: velocities are vectors, the mass is
/// given rather than stored inverted (a 3D body's inertia is a tensor from
/// its shape, so a mass alone is not what the solver reads anyway), and a
/// lock is per world axis, as Godot's `axis_lock_*` and Unity's
/// `RigidbodyConstraints` are.
///
/// The solver reads and writes the entity's `Transform3D` as world space,
/// which is why a body is always a root of the hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RigidBody3D {
    /// How the body moves, if at all.
    pub body_type: BodyType,
    /// How heavy it is. Read only for a dynamic body; static and kinematic
    /// bodies cannot be pushed.
    #[serde(default)]
    pub mass: BodyMass3D,
    /// Metres per second, in world space.
    #[serde(default)]
    pub velocity: Vec3,
    /// Radians per second about each world axis (right-handed).
    #[serde(default)]
    pub angular_velocity: Vec3,
    /// Multiplier on the world's gravity. `0.0` for a floating body.
    #[serde(default = "one")]
    pub gravity_scale: f32,
    /// Fraction of speed shed per second. `0.0` keeps all of it.
    #[serde(default)]
    pub linear_damping: f32,
    /// Fraction of spin shed per second. `0.0` keeps all of it.
    #[serde(default)]
    pub angular_damping: f32,
    /// World axes (x, y, z) along which the body never moves: a contact or
    /// gravity along a locked axis does nothing to it.
    #[serde(default)]
    pub lock_translation: [bool; 3],
    /// World axes (x, y, z) about which the body never turns. All three for
    /// a character that must stay upright; `y` alone for a crate that may
    /// tip but not spin.
    #[serde(default)]
    pub lock_rotation: [bool; 3],
    /// Whether the body may fall asleep once it and everything it rests on
    /// have been still for a while: left out of the step until something
    /// touches or moves it. Off for a body a game drives in ways the
    /// simulation cannot see. On by default, as 2D's.
    #[serde(default = "yes")]
    pub can_sleep: bool,
}

fn one() -> f32 {
    1.0
}

fn yes() -> bool {
    true
}

impl Default for RigidBody3D {
    /// Static, for the reason [`BodyType`]'s default is: a body added from
    /// the inspector must not fall before anyone has asked it to.
    fn default() -> Self {
        Self {
            body_type: BodyType::Static,
            mass: BodyMass3D::default(),
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            gravity_scale: 1.0,
            linear_damping: 0.0,
            angular_damping: 0.0,
            lock_translation: [false; 3],
            lock_rotation: [false; 3],
            can_sleep: true,
        }
    }
}

impl RigidBody3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "RigidBody3D";

    /// A dynamic body weighing `mass` kilograms. A mass of zero or less
    /// cannot be pushed, as for [`RigidBody2D::new_dynamic`].
    ///
    /// [`RigidBody2D::new_dynamic`]: crate::RigidBody2D::new_dynamic
    pub fn new_dynamic(mass: f32) -> Self {
        Self {
            body_type: BodyType::Dynamic,
            mass: BodyMass3D::Total(mass),
            ..Default::default()
        }
    }

    /// A dynamic body of `density` kilograms per cubic metre of its collider.
    pub fn with_density(density: f32) -> Self {
        Self {
            body_type: BodyType::Dynamic,
            mass: BodyMass3D::Density(density),
            ..Default::default()
        }
    }

    /// A body that never moves.
    pub fn new_static() -> Self {
        Self::default()
    }

    /// A body moved only by its own velocity: a platform, a door.
    pub fn new_kinematic() -> Self {
        Self {
            body_type: BodyType::Kinematic,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_body_is_static_and_still() {
        let body = RigidBody3D::default();

        assert_eq!(body.body_type, BodyType::Static);
        assert_eq!(body.velocity, Vec3::ZERO);
        assert_eq!(body.gravity_scale, 1.0);
        assert_eq!(body.lock_rotation, [false; 3]);
    }

    #[test]
    fn a_body_round_trips_through_ron() {
        let body = RigidBody3D {
            velocity: Vec3::new(1.0, -2.0, 0.5),
            angular_velocity: Vec3::new(0.0, 3.0, 0.0),
            linear_damping: 0.1,
            angular_damping: 0.2,
            gravity_scale: 0.5,
            lock_translation: [false, false, true],
            lock_rotation: [true, false, true],
            can_sleep: false,
            ..RigidBody3D::with_density(600.0)
        };

        let text = ron::to_string(&body).expect("serialise");
        let back: RigidBody3D = ron::from_str(&text).expect("deserialise");

        assert_eq!(back, body);
    }

    #[test]
    fn a_body_written_with_only_its_type_reads_with_the_defaults() {
        let body: RigidBody3D = ron::from_str("(body_type: Dynamic)").expect("reads");

        assert_eq!(body.mass, BodyMass3D::Total(1.0));
        assert_eq!(body.gravity_scale, 1.0);
        assert!(body.can_sleep, "a 0.5 file's body may sleep");
    }
}
