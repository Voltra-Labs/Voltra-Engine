//! When a body counts as at rest: the rule both physics worlds put islands
//! to sleep by.

/// When a body counts as at rest, and how long it must stay so.
///
/// Shared by `fanalor-physics2d` and `fanalor-physics3d`, each holding one
/// in its solver's parameters: the rule is the same in both, and a speed
/// has no dimension beyond its unit (world units per second in 2D, metres
/// per second in 3D).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SleepParams {
    /// Off simulates everything every step, as before sleeping existed.
    pub enabled: bool,
    /// Units per second below which a body is at rest.
    pub linear_tolerance: f32,
    /// Radians per second below which a body is at rest.
    pub angular_tolerance: f32,
    /// Seconds an island must rest before it sleeps.
    pub time_to_sleep: f32,
}

impl Default for SleepParams {
    /// 10 cm/s, 5 °/s, half a second.
    ///
    /// Twice Box2D v3's linear tolerance, which assumes a solver quieter
    /// than this one: a settled 20-row pyramid here keeps about 6 cm/s of
    /// jitter and would never sleep at 5. 10 cm/s is Unity's default — its
    /// kinetic-energy threshold of 0.005 per unit mass — and still far below
    /// anything that reads as motion.
    fn default() -> Self {
        Self {
            enabled: true,
            linear_tolerance: 0.1,
            angular_tolerance: 5.0_f32.to_radians(),
            time_to_sleep: 0.5,
        }
    }
}
