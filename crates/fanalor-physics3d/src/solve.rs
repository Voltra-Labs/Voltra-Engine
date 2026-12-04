//! The contact solve: warm start, the biased and relaxed passes, and
//! restitution — 2D's TGS Soft (`fanalor-physics2d`'s `solver::contact`),
//! with vectors for scalars and two tangents for one.

use fanalor_render::glam::{Vec2, Vec3A};

use crate::body::{SolverBodies, SolverBody};
use crate::cache::{CachedImpulse, ImpulseCache};
use crate::constraint::{ConstraintPoint, ContactConstraint, Row};

/// Applies every point's carried-over impulse; runs at the start of every
/// sub-step, as Box2D v3's TGS Soft does.
pub fn warm_start(constraints: &[ContactConstraint], bodies: &mut SolverBodies) {
    for constraint in constraints {
        let (body_a, body_b) = bodies.pair_mut(constraint.a, constraint.b);
        let (mut a, mut b) = Motion::pair(body_a, body_b, constraint);
        let axes = [
            constraint.normal,
            constraint.tangents[0],
            constraint.tangents[1],
        ];
        for point in constraint.points() {
            let impulses = [
                point.normal_impulse,
                point.tangent_impulse[0],
                point.tangent_impulse[1],
            ];
            for ((axis, row), impulse) in axes.iter().zip(&point.rows).zip(impulses) {
                Motion::push(&mut a, &mut b, (*axis).into(), row, impulse);
            }
        }
        a.write(body_a);
        b.write(body_b);
    }
}

/// One pass over the constraints at sub-step `h`.
///
/// With `use_bias`, an overlap is pushed out by the soft spring, capped at
/// `max_push_speed`; without it (relaxation) only velocities are solved,
/// which takes back the energy the push added. A point still apart is a
/// speculative contact either way: it lets the bodies close exactly the gap
/// this sub-step and no further. Friction follows the normal, bounded by a
/// *disc* of radius `friction · normal impulse` — the two tangents clamped
/// together, so a body sliding diagonally is not given √2 times the grip.
pub fn solve(
    constraints: &mut [ContactConstraint],
    bodies: &mut SolverBodies,
    h: f32,
    use_bias: bool,
    max_push_speed: f32,
) {
    let inverse_h = if h > 0.0 { 1.0 / h } else { 0.0 };
    for constraint in constraints.iter_mut() {
        let normal = Vec3A::from(constraint.normal);
        let tangents = constraint.tangents.map(Vec3A::from);
        let softness = constraint.softness;
        let friction = constraint.friction;
        let (body_a, body_b) = bodies.pair_mut(constraint.a, constraint.b);
        // Worked on as copies and written back once: the points of one
        // constraint share both bodies, and locals the compiler can keep in
        // registers are most of what this loop costs (stage 148's gate).
        let (mut a, mut b) = Motion::pair(body_a, body_b, constraint);
        let moved = Vec3A::from(body_b.delta_position - body_a.delta_position);
        let (turn_a, turn_b) = (body_a.delta_rotation, body_b.delta_rotation);

        for point in constraint.points_mut() {
            // The separation now, from how far each body has moved and
            // turned since the narrow phase measured it.
            let reach_a = turn_a * point.anchor_a;
            let reach_b = turn_b * point.anchor_b;
            let separation = normal.dot(moved + reach_b - reach_a) + point.adjusted_separation;

            let (bias, mass_scale, impulse_scale) = if separation > 0.0 {
                (separation * inverse_h, 1.0, 0.0)
            } else if use_bias {
                (
                    (softness.bias_rate * separation).max(-max_push_speed),
                    softness.mass_scale,
                    softness.impulse_scale,
                )
            } else {
                (0.0, 1.0, 0.0)
            };

            let normal_velocity = Motion::relative(&a, &b, point).dot(normal);
            let impulse = -point.normal_mass * mass_scale * (normal_velocity + bias)
                - impulse_scale * point.normal_impulse;
            let total = (point.normal_impulse + impulse).max(0.0);
            let applied = total - point.normal_impulse;
            point.normal_impulse = total;
            point.max_normal_impulse = point.max_normal_impulse.max(total);
            Motion::push(&mut a, &mut b, normal, &point.rows[0], applied);
        }

        for point in constraint.points_mut() {
            let velocity = Motion::relative(&a, &b, point);
            let step = Vec2::new(
                -point.tangent_mass[0] * velocity.dot(tangents[0]),
                -point.tangent_mass[1] * velocity.dot(tangents[1]),
            );
            let old = Vec2::from(point.tangent_impulse);
            let limit = friction * point.normal_impulse;
            let total = (old + step).clamp_length_max(limit.max(0.0));
            let applied = total - old;
            point.tangent_impulse = total.into();
            Motion::push(&mut a, &mut b, tangents[0], &point.rows[1], applied.x);
            Motion::push(&mut a, &mut b, tangents[1], &point.rows[2], applied.y);
        }
        a.write(body_a);
        b.write(body_b);
    }
}

/// What the solve reads and writes of one body, copied out of it.
#[derive(Clone, Copy)]
struct Motion {
    velocity: Vec3A,
    angular_velocity: Vec3A,
    inverse_mass: Vec3A,
}

impl Motion {
    /// Both bodies of `constraint`, with the inverse masses it copied.
    fn pair(a: &SolverBody, b: &SolverBody, constraint: &ContactConstraint) -> (Self, Self) {
        (
            Self {
                velocity: a.velocity.into(),
                angular_velocity: a.angular_velocity.into(),
                inverse_mass: constraint.inverse_mass_a.into(),
            },
            Self {
                velocity: b.velocity.into(),
                angular_velocity: b.angular_velocity.into(),
                inverse_mass: constraint.inverse_mass_b.into(),
            },
        )
    }

    fn write(self, body: &mut SolverBody) {
        body.velocity = self.velocity.into();
        body.angular_velocity = self.angular_velocity.into();
    }

    /// `b`'s velocity at the point minus `a`'s.
    fn relative(a: &Self, b: &Self, point: &ConstraintPoint) -> Vec3A {
        b.velocity + b.angular_velocity.cross(point.anchor_b)
            - a.velocity
            - a.angular_velocity.cross(point.anchor_a)
    }

    /// Takes `impulse` along `axis` from `a` and gives it to `b`, at the
    /// row's point.
    fn push(a: &mut Self, b: &mut Self, axis: Vec3A, row: &Row, impulse: f32) {
        let linear = axis * impulse;
        a.velocity -= a.inverse_mass * linear;
        a.angular_velocity -= row.turn_a * impulse;
        b.velocity += b.inverse_mass * linear;
        b.angular_velocity += row.turn_b * impulse;
    }
}

/// Bounces: every point that closed faster than `threshold` and touched
/// leaves at `restitution` times the speed it arrived with.
pub fn apply_restitution(
    constraints: &mut [ContactConstraint],
    bodies: &mut SolverBodies,
    threshold: f32,
) {
    for constraint in constraints.iter_mut() {
        if constraint.restitution <= 0.0 {
            continue;
        }
        let normal = constraint.normal;
        let restitution = constraint.restitution;
        let (body_a, body_b) = bodies.pair_mut(constraint.a, constraint.b);
        let (mut a, mut b) = Motion::pair(body_a, body_b, constraint);
        for point in constraint.points_mut() {
            if point.relative_velocity > -threshold || point.max_normal_impulse <= 0.0 {
                continue;
            }
            let normal_velocity = Motion::relative(&a, &b, point).dot(normal.into());
            let impulse =
                -point.normal_mass * (normal_velocity + restitution * point.relative_velocity);
            let total = (point.normal_impulse + impulse).max(0.0);
            let applied = total - point.normal_impulse;
            point.normal_impulse = total;
            Motion::push(&mut a, &mut b, normal.into(), &point.rows[0], applied);
        }
        a.write(body_a);
        b.write(body_b);
    }
}

/// Records every point's impulses for the next step's warm start.
pub fn store(constraints: &[ContactConstraint], cache: &mut ImpulseCache) {
    for constraint in constraints {
        for point in constraint.points() {
            cache.record(
                constraint.key_of(point),
                CachedImpulse {
                    normal: point.normal_impulse,
                    tangent: constraint.tangent_impulse(point),
                    point: point.point,
                },
            );
        }
    }
}
