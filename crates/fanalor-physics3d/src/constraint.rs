//! A contact turned into what the solver iterates: anchors, effective
//! masses and the impulses carried over.
//!
//! Box2D v3's contact constraint in three dimensions. The normal points
//! from `a` to `b`; an impulse `P` along it is taken from `a` and given to
//! `b`. Friction has two tangents instead of one, and the effective mass
//! reads the inertia *tensor*: `n · M⁻¹ n` per side is `n·(m⁻¹ ⊙ n) +
//! (r × n)·I⁻¹(r × n)`.

use fanalor_jobs::JobPool;
use fanalor_render::glam::{Vec3, Vec3A};
use fanalor_scene::PhysicsMaterial;

use crate::body::{SolverBodies, SolverBody};
use crate::cache::{ContactKey, ImpulseCache};
use crate::narrow::{Contact3D, MAX_POINTS};
use crate::softness::Softness;

/// One direction an impulse acts along at a point, the spin it gives each
/// body worked out once at prepare: the solve then never multiplies by an
/// inertia tensor, which is most of what a 3D point costs over a 2D one
/// (Rapier keeps the same products). Sixteen-byte vectors, so each
/// product is one SIMD operation.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Row {
    /// `I_a⁻¹ (r_a × axis)`: the spin a unit impulse along the axis gives `a`.
    pub turn_a: Vec3A,
    /// `I_b⁻¹ (r_b × axis)`.
    pub turn_b: Vec3A,
}

impl Row {
    /// The row along `axis`, and its effective mass `1 / (axis · M⁻¹
    /// axis)` — zero when nothing along it can move.
    fn new(
        a: &SolverBody,
        b: &SolverBody,
        anchor_a: Vec3,
        anchor_b: Vec3,
        axis: Vec3,
    ) -> (Self, f32) {
        let arm_a = anchor_a.cross(axis);
        let arm_b = anchor_b.cross(axis);
        let turn_a = a.inverse_inertia * arm_a;
        let turn_b = b.inverse_inertia * arm_b;
        let sum = axis.dot(a.inverse_mass * axis)
            + axis.dot(b.inverse_mass * axis)
            + arm_a.dot(turn_a)
            + arm_b.dot(turn_b);
        let mass = if sum > 0.0 && sum.is_finite() {
            1.0 / sum
        } else {
            0.0
        };
        (
            Self {
                turn_a: turn_a.into(),
                turn_b: turn_b.into(),
            },
            mass,
        )
    }
}

/// One point of a constraint.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ConstraintPoint {
    /// From `a`'s centre of mass to the point, at the step's start.
    pub anchor_a: Vec3A,
    /// From `b`'s centre of mass to the point, at the step's start.
    pub anchor_b: Vec3A,
    /// Along the normal, then each tangent.
    pub rows: [Row; 3],
    /// The separation with the anchors' part taken out, so the current one
    /// is `n · (Δp_b − Δp_a + q_b·r_b − q_a·r_a) + adjusted_separation`.
    pub adjusted_separation: f32,
    /// `1 / (n · M⁻¹ n)`.
    pub normal_mass: f32,
    /// The same along each tangent.
    pub tangent_mass: [f32; 2],
    /// The approach speed along the normal when the step began, for
    /// restitution: negative is closing.
    pub relative_velocity: f32,
    /// Accumulated this step, never negative.
    pub normal_impulse: f32,
    /// Accumulated friction along each tangent.
    pub tangent_impulse: [f32; 2],
    /// The largest the normal impulse got: whether the point touched at all.
    pub max_normal_impulse: f32,
    /// Where the point was in the world when the step began, for the
    /// cache's fallback by place.
    pub point: Vec3,
    /// The point's id, for the cache.
    pub id: [u32; 4],
}

/// One contact's constraint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactConstraint {
    /// `a`'s slot in the solver bodies.
    pub a: usize,
    /// `b`'s slot.
    pub b: usize,
    /// The entities, for the cache.
    pub key: (fanalor_ecs::Entity, fanalor_ecs::Entity),
    /// From `a` to `b`.
    pub normal: Vec3,
    /// Two unit vectors at right angles to the normal and to each other.
    pub tangents: [Vec3; 2],
    /// `a`'s inverse mass per world axis, copied for the solve.
    pub inverse_mass_a: Vec3,
    /// `b`'s.
    pub inverse_mass_b: Vec3,
    /// Mixed by [`PhysicsMaterial::combine`].
    pub friction: f32,
    /// Mixed by [`PhysicsMaterial::combine`].
    pub restitution: f32,
    /// The spring the bias uses.
    pub softness: Softness,
    points: [ConstraintPoint; MAX_POINTS],
    count: u8,
}

impl ContactConstraint {
    /// A constraint with no points, which solves nothing: the slot of a
    /// contact being prepared on another thread.
    fn nothing(contact: &Contact3D) -> Self {
        Self {
            a: 0,
            b: 0,
            key: (contact.a, contact.b),
            normal: Vec3::ZERO,
            tangents: [Vec3::ZERO; 2],
            inverse_mass_a: Vec3::ZERO,
            inverse_mass_b: Vec3::ZERO,
            friction: 0.0,
            restitution: 0.0,
            softness: Softness::RIGID,
            points: [ConstraintPoint::default(); MAX_POINTS],
            count: 0,
        }
    }

    /// The points.
    pub fn points(&self) -> &[ConstraintPoint] {
        &self.points[..self.count as usize]
    }

    /// The points, to solve.
    pub fn points_mut(&mut self) -> &mut [ConstraintPoint] {
        &mut self.points[..self.count as usize]
    }

    /// The cache key of `point`.
    pub fn key_of(&self, point: &ConstraintPoint) -> ContactKey {
        (self.key.0, self.key.1, point.id)
    }

    /// `point`'s friction impulse as a world vector.
    pub fn tangent_impulse(&self, point: &ConstraintPoint) -> Vec3 {
        self.tangents[0] * point.tangent_impulse[0] + self.tangents[1] * point.tangent_impulse[1]
    }
}

/// How many contacts a step must have before prepare is spread over
/// threads.
pub const PARALLEL_CONTACTS: usize = 256;

/// Fills `out` with a constraint per contact with something that can move;
/// each point warm started from the cache when `warm_starting`. `softness`
/// is `(dynamic, against_immovable)`, as [`SolverParams::softness`] gives
/// it. With `jobs`, a step of [`PARALLEL_CONTACTS`] or more is spread over
/// them; the constraints come out in the contacts' order either way.
///
/// `out` is the caller's, kept between steps: a thousand-body pile's
/// constraints are a megabyte and more, and allocated fresh every step most
/// of the solve was the first touch of new pages (stage 148's gate).
///
/// [`SolverParams::softness`]: crate::SolverParams::softness
pub fn prepare(
    out: &mut Vec<ContactConstraint>,
    contacts: &[Contact3D],
    bodies: &SolverBodies,
    softness: (Softness, Softness),
    cache: &ImpulseCache,
    warm_starting: bool,
    jobs: Option<&JobPool>,
) {
    out.clear();
    let one = |contact: &Contact3D| constraint_of(contact, bodies, softness, cache, warm_starting);
    match jobs {
        Some(jobs) if contacts.len() >= PARALLEL_CONTACTS => {
            // Every slot written in place, then the contacts with nothing
            // to solve dropped: chunks of a slice are what the pool splits.
            out.extend(contacts.iter().map(ContactConstraint::nothing));
            jobs.for_each_chunk_mut(out, PARALLEL_CONTACTS / 4, |start, chunk| {
                for (slot, contact) in chunk.iter_mut().zip(&contacts[start..]) {
                    if let Some(constraint) = one(contact) {
                        *slot = constraint;
                    }
                }
            });
            out.retain(|constraint| constraint.count > 0);
        }
        _ => out.extend(contacts.iter().filter_map(one)),
    }
}

/// `contact`'s constraint, or none when neither side can move or one has
/// no body this step.
fn constraint_of(
    contact: &Contact3D,
    bodies: &SolverBodies,
    softness: (Softness, Softness),
    cache: &ImpulseCache,
    warm_starting: bool,
) -> Option<ContactConstraint> {
    let (dynamic, immovable) = softness;
    let a = bodies.index_of(contact.a)?;
    let b = bodies.index_of(contact.b)?;
    let (body_a, body_b) = (bodies.get(a), bodies.get(b));
    if body_a.is_immovable() && body_b.is_immovable() {
        return None;
    }
    let (friction, restitution) =
        PhysicsMaterial::combine(body_a.material.as_ref(), body_b.material.as_ref());
    let normal = contact.normal;
    let tangents = {
        let (t1, t2) = normal.any_orthonormal_pair();
        [t1, t2]
    };
    let mut points = [ConstraintPoint::default(); MAX_POINTS];
    for (slot, point) in points.iter_mut().zip(contact.points()) {
        let anchor_a = point.point - body_a.centre;
        let anchor_b = point.point - body_b.centre;
        let warm = if warm_starting {
            cache.warm_start((contact.a, contact.b, point.id), point.point)
        } else {
            Default::default()
        };
        let relative = body_b.velocity_at(anchor_b) - body_a.velocity_at(anchor_a);
        let [(normal_row, normal_mass), (first, first_mass), (second, second_mass)] =
            [normal, tangents[0], tangents[1]]
                .map(|axis| Row::new(body_a, body_b, anchor_a, anchor_b, axis));
        *slot = ConstraintPoint {
            anchor_a: anchor_a.into(),
            anchor_b: anchor_b.into(),
            adjusted_separation: point.separation - (anchor_b - anchor_a).dot(normal),
            rows: [normal_row, first, second],
            normal_mass,
            tangent_mass: [first_mass, second_mass],
            relative_velocity: relative.dot(normal),
            normal_impulse: warm.normal.max(0.0),
            tangent_impulse: tangents.map(|axis| warm.tangent.dot(axis)),
            max_normal_impulse: 0.0,
            id: point.id,
            point: point.point,
        };
    }
    Some(ContactConstraint {
        a,
        b,
        key: (contact.a, contact.b),
        normal,
        tangents,
        inverse_mass_a: body_a.inverse_mass,
        inverse_mass_b: body_b.inverse_mass,
        friction,
        restitution,
        softness: if body_a.is_immovable() || body_b.is_immovable() {
            immovable
        } else {
            dynamic
        },
        points,
        count: contact.points().len() as u8,
    })
}
