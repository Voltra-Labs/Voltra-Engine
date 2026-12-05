//! What the automatic exposure's passes are handed.

use bytemuck::{Pod, Zeroable};

use super::{AutoSettings, EV100_OF_LOG_ENERGY};

/// `exposure3d.wgsl`'s `Exposure`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct ExposureUniform {
    /// min EV100, max EV100, compensation, speed up.
    range: [f32; 4],
    /// speed down, seconds, 1 to start over, `EV100_OF_LOG_ENERGY`.
    step: [f32; 4],
}

impl ExposureUniform {
    /// One frame of `settings`, `seconds` long; `reset` starts over at the
    /// metered exposure.
    pub(super) fn new(settings: &AutoSettings, seconds: f32, reset: bool) -> Self {
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        Self {
            range: [
                settings.min_ev100,
                settings.max_ev100,
                settings.compensation,
                settings.speed_up,
            ],
            step: [
                settings.speed_down,
                seconds,
                f32::from(u8::from(reset)),
                EV100_OF_LOG_ENERGY,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_carries_its_numbers_and_never_a_bad_clock() {
        let u = ExposureUniform::new(&AutoSettings::DEFAULT, f32::NAN, true);
        assert_eq!(u.range, [-2.0, 18.0, 0.0, 3.0]);
        assert_eq!(u.step, [1.0, 0.0, 1.0, EV100_OF_LOG_ENERGY]);
        assert_eq!(
            ExposureUniform::new(&AutoSettings::DEFAULT, -1.0, false).step[1],
            0.0
        );
        assert_eq!(std::mem::size_of::<ExposureUniform>(), 32);
    }
}
