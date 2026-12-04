//! When a jump happens: the forgiveness that makes a jump feel like it
//! listened. A press a moment before landing is kept until the walker lands
//! (a jump buffer), and a press a moment after walking off a ledge still
//! jumps (coyote time) — what Celeste, Hollow Knight and most platformers
//! since do.
//!
//! No short hop on an early release: the levels are built for the full
//! jump (the first ledge needs most of it), and a visitor who taps Space
//! must still clear them.

/// Seconds a press is remembered while the walker is still in the air.
pub const BUFFER: f32 = 0.12;

/// Seconds after leaving the floor that a jump is still allowed.
pub const COYOTE: f32 = 0.1;

/// The state between steps: a press waiting, and how long since the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JumpTiming {
    /// Seconds the last press is still good for; `0` for none.
    buffered: f32,
    /// Seconds since the walker last stood on something.
    since_floor: f32,
}

impl Default for JumpTiming {
    fn default() -> Self {
        Self {
            buffered: 0.0,
            // Not grounded until a step says so: no jump out of thin air
            // on the first step of a level.
            since_floor: f32::INFINITY,
        }
    }
}

impl JumpTiming {
    /// The player pressed jump this frame.
    pub fn ask(&mut self) {
        self.buffered = BUFFER;
    }

    /// Forgets a waiting press: a load, a respawn or a menu.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// One step of `delta` seconds, with the walker `grounded` or not:
    /// whether it jumps now. A jump spends the press and the coyote time,
    /// so neither gives a second one in the air.
    pub fn step(&mut self, delta: f32, grounded: bool) -> bool {
        if grounded {
            self.since_floor = 0.0;
        }
        let jump = self.buffered > 0.0 && self.since_floor <= COYOTE;
        if jump {
            self.buffered = 0.0;
            self.since_floor = f32::INFINITY;
        } else {
            self.buffered = (self.buffered - delta).max(0.0);
            if !grounded {
                self.since_floor += delta;
            }
        }
        jump
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    #[test]
    fn a_press_just_before_landing_jumps_on_landing() {
        let mut timing = JumpTiming::default();
        timing.step(STEP, false);
        timing.ask();
        assert!(!timing.step(STEP, false), "still in the air");
        assert!(!timing.step(STEP, false));
        assert!(timing.step(STEP, true), "landed: the kept press jumps");
        assert!(!timing.step(STEP, true), "spent");
    }

    #[test]
    fn a_press_too_early_is_forgotten() {
        let mut timing = JumpTiming::default();
        timing.ask();
        for _ in 0..((BUFFER / STEP) as u32 + 2) {
            assert!(!timing.step(STEP, false));
        }
        assert!(!timing.step(STEP, true));
    }

    #[test]
    fn a_press_just_after_the_ledge_still_jumps_once() {
        let mut timing = JumpTiming::default();
        timing.step(STEP, true);
        timing.step(STEP, false);
        timing.step(STEP, false);
        timing.ask();
        assert!(timing.step(STEP, false), "coyote time");
        timing.ask();
        assert!(!timing.step(STEP, false), "no second jump in the air");
    }
}
