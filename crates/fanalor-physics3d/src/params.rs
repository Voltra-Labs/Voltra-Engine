//! What the 3D solver is allowed to be tuned by.

use std::f32::consts::PI;

use crate::softness::Softness;

/// The 3D solver's tuning, all of it.
///
/// The same names as 2D's `SolverParams`, so a value learned tuning one
/// dimension means the same in the other, and its defaults (Box2D v3's)
/// but one: [`SolverParams::contact_damping_ratio`].
/// 2D's switches for joints and continuous collision are not here yet:
/// each arrives with the 3D code that reads it (152, 153).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverParams {
    /// Sub-steps per fixed step. TGS spends its budget here rather than on
    /// iterations: four short steps beat four passes over one long one.
    pub sub_steps: u32,
    /// Natural frequency of a contact, before the Nyquist cap in
    /// [`SolverParams::softness`].
    pub contact_hertz: f32,
    /// Damping ratio of a contact: above one, so a contact absorbs rather
    /// than rings.
    ///
    /// **2, where 2D's is Box2D's 10** — the one default the dimensions do not
    /// share, measured (stage 148's gate,
    /// docs/decisions/148-3d-bodies-step-through-parrys-manifolds-and-our.md): at 10 the bias is
    /// so slow (9 m/s per metre of overlap at 30 Hz) that a 3D stack's
    /// rocking about a box's edges, a mode 2D does not have, outlasts
    /// it, and a ten-box stack's top sways 1–2 cm; at 2 it holds within
    /// 0.2 mm. Box2D's own joint damping ratio is 2.
    pub contact_damping_ratio: f32,
    /// Ceiling on how fast overlap is pushed out, in metres per second.
    /// Without it a body spawned inside a wall leaves it at a speed that
    /// crosses the level.
    pub max_push_speed: f32,
    /// Approach speed below which restitution is discarded, so a resting
    /// body does not bounce forever on its own numerical noise.
    pub restitution_threshold: f32,
    /// Most a body may turn within one sub-step, in radians: past it the
    /// contact face has turned out from under the normal the step is
    /// solved against.
    pub max_rotation: f32,
    /// Whether to seed each contact point with the impulse its feature
    /// needed last step. A switch, because turning it off is how its effect
    /// is shown: a stack that stands becomes a stack that sinks.
    pub warm_starting: bool,
    /// How far apart two shapes may be and still be given a contact, in
    /// metres: a speculative contact stops a body that would otherwise
    /// arrive inside another between two steps, and keeps a resting
    /// contact from flickering off and on. Box2D's `speculativeDistance`
    /// (four linear slops, 2 cm at a metre scale).
    pub speculative_distance: f32,
    /// When a body counts as at rest, and how long an island must rest
    /// before it sleeps.
    pub sleep: SleepParams,
}

impl Default for SolverParams {
    fn default() -> Self {
        Self {
            sub_steps: 4,
            contact_hertz: 30.0,
            contact_damping_ratio: 2.0,
            max_push_speed: 3.0,
            restitution_threshold: 1.0,
            max_rotation: 0.25 * PI,
            warm_starting: true,
            speculative_distance: 0.02,
            sleep: SleepParams::default(),
        }
    }
}

/// When a body counts as at rest, and how long it must stay so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SleepParams {
    /// Off simulates everything every step.
    pub enabled: bool,
    /// Metres per second below which a body is at rest.
    pub linear_tolerance: f32,
    /// Radians per second below which a body is at rest.
    pub angular_tolerance: f32,
    /// Seconds an island must rest before it sleeps.
    pub time_to_sleep: f32,
}

impl Default for SleepParams {
    /// 2D's: 10 cm/s, 5 °/s, half a second — Unity's kinetic-energy
    /// threshold and far below anything that reads as motion.
    fn default() -> Self {
        Self {
            enabled: true,
            linear_tolerance: 0.1,
            angular_tolerance: 5.0_f32.to_radians(),
            time_to_sleep: 0.5,
        }
    }
}

impl SolverParams {
    /// The length of one sub-step of a fixed step of `dt`. Zero sub-steps
    /// read as one.
    pub fn sub_step(&self, dt: f32) -> f32 {
        dt / self.sub_steps.max(1) as f32
    }

    /// The two springs a step uses, as `(dynamic, against_immovable)`: a
    /// contact against something that cannot be pushed is twice as stiff,
    /// all of its correction coming from one side. The frequency is capped
    /// at `0.125 / h` (Nyquist), as in 2D.
    pub fn softness(&self, h: f32) -> (Softness, Softness) {
        let hertz = if h > 0.0 {
            self.contact_hertz.min(0.125 / h)
        } else {
            0.0
        };
        (
            Softness::new(hertz, self.contact_damping_ratio, h),
            Softness::new(2.0 * hertz, self.contact_damping_ratio, h),
        )
    }

    /// How far apart shapes are still given a contact, never negative.
    pub fn margin(&self) -> f32 {
        if self.speculative_distance.is_finite() {
            self.speculative_distance.max(0.0)
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_2d_solvers_but_the_damping() {
        let params = SolverParams::default();

        assert_eq!(params.sub_steps, 4);
        assert_eq!(params.contact_hertz, 30.0);
        // 2D's is 10; see the field.
        assert_eq!(params.contact_damping_ratio, 2.0);
        assert!(params.warm_starting);
    }

    #[test]
    fn contacts_against_immovable_bodies_are_stiffer() {
        let params = SolverParams::default();

        let (dynamic, immovable) = params.softness(params.sub_step(1.0 / 60.0));

        assert!(immovable.bias_rate > dynamic.bias_rate);
    }

    #[test]
    fn a_nonsense_margin_is_none() {
        for distance in [-1.0, f32::NAN, f32::INFINITY] {
            let params = SolverParams {
                speculative_distance: distance,
                ..Default::default()
            };
            assert_eq!(params.margin(), 0.0, "{distance}");
        }
    }
}
