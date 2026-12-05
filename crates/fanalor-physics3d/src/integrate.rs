//! Moving bodies forward by one sub-step, in two halves the solve runs
//! between — semi-implicit Euler, as in 2D: velocities first, then
//! positions from the new velocities.

use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::BodyType;

use crate::body::SolverBodies;

/// Applies gravity and damping to every dynamic body, and caps its spin.
///
/// Gravity acts through the centre of mass, so it never turns a body. A
/// locked axis takes none of it. A kinematic body moves exactly as told.
pub fn integrate_velocities(bodies: &mut SolverBodies, gravity: Vec3, h: f32, max_rotation: f32) {
    for body in bodies.iter_mut() {
        if body.body_type != BodyType::Dynamic || body.is_immovable() || body.asleep {
            continue;
        }
        let accelerated = body.velocity + gravity * body.gravity_scale * h;
        // Clamped at zero: `1 − damping·h` below zero turns a brake into a
        // catapult, and a scene file can hold any number.
        let retained = (1.0 - body.linear_damping * h).max(0.0);
        body.velocity = accelerated * retained * body.linear_mask;

        let retained = (1.0 - body.angular_damping * h).max(0.0);
        body.angular_velocity = clamp_spin(
            body.angular_velocity * retained * body.angular_mask,
            h,
            max_rotation,
        );
    }
}

/// Caps a spin at `max_rotation` radians per sub-step, keeping its axis:
/// past it the body has turned its face out from under the normal the step
/// is solved against.
fn clamp_spin(angular_velocity: Vec3, h: f32, max_rotation: f32) -> Vec3 {
    if h <= 0.0 || max_rotation <= 0.0 {
        return angular_velocity;
    }
    angular_velocity.clamp_length_max(max_rotation / h)
}

/// Accumulates each moving body's travel and turn for this sub-step.
///
/// The turn is the quaternion derivative `q̇ = ½ (ω, 0) q`, integrated and
/// renormalised — first order, as Box2D's 2D `b2IntegrateRotation` is; the
/// sub-steps keep each increment small.
pub fn integrate_positions(bodies: &mut SolverBodies, h: f32) {
    for body in bodies.iter_mut() {
        if body.body_type == BodyType::Static || body.asleep {
            continue;
        }
        body.delta_position += body.velocity * h;
        let spin = Quat::from_xyzw(
            body.angular_velocity.x,
            body.angular_velocity.y,
            body.angular_velocity.z,
            0.0,
        );
        let turned = body.delta_rotation + spin * body.delta_rotation * (0.5 * h);
        body.delta_rotation = turned.normalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spin_past_the_cap_keeps_its_axis() {
        let spin = Vec3::new(0.0, 300.0, 400.0);

        let capped = clamp_spin(spin, 0.01, 1.0);

        assert!((capped.length() - 100.0).abs() < 1e-3);
        assert!((capped.normalize() - spin.normalize()).length() < 1e-6);
    }
}
