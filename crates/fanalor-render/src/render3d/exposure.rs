//! How a 3D camera's light is scaled before its tone curve: an EV100
//! exposure, manual or adapted to the scene, and the photometric constant
//! the light units convert through.

mod adapted;
mod pass;
#[cfg(test)]
mod tests;
mod uniform;

pub use adapted::{AdaptedExposure3D, EXPOSURE_FORMAT};
pub use pass::{AutoExposurePass, LUMINANCE_SIZE};

/// The one constant between a light's stored `energy` and its photometric
/// value: **K = 1.2 · 2¹⁵ ≈ 39 322**, the scene-referred value an EV100 15
/// exposure maps to 1.0 (Filament's `exposure = 1 / (1.2 · 2^EV100)`). A
/// directional light's illuminance is `energy · K` lux, a point or spot
/// light's intensity `energy · K` candela, a sky's or an emissive
/// surface's luminance `energy · K` nits.
pub const PHOTOMETRIC_K: f32 = 1.2 * 32768.0;

/// `log2(K · 100 / 12.5)`: what turns the average log₂ of a scene's
/// stored luminance into its EV100 (Lagarde's `EV100 = log2(L · S / K)`,
/// S = 100, the meter's K = 12.5).
pub const EV100_OF_LOG_ENERGY: f32 = 18.263_034;

/// How a 3D camera's light is exposed — read only when the project's light
/// units are physical (`default.render.ron`'s `light_units`); simple units
/// expose every camera at [`Exposure3D::SIMPLE_EV100`].
///
/// An exposure of EV100 `ev` multiplies the stored light by
/// `2^(15 − ev)` ([`Exposure3D::scale`]): EV100 15 changes nothing, one EV
/// more halves the picture. Godot's `CameraAttributesPhysical`, Bevy's
/// `Exposure { ev100 }` and `AutoExposure`, Unreal's manual and
/// eye-adaptation exposure modes.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Exposure3D {
    /// A fixed exposure, in EV100: 15 by default, a sunny day's (the
    /// "sunny 16" rule) and simple units' — the same picture either way.
    Manual {
        /// The exposure value at ISO 100.
        ev100: f32,
    },
    /// The eye's adaptation: the picture's centre-weighted log-average
    /// luminance metered each frame on the GPU, the exposure walking
    /// towards it in EV a second, kept within `min_ev100..=max_ev100`.
    ///
    /// A field left out of a scene file is its [`AUTO`](Self::AUTO) value.
    Auto {
        /// The darkest scene's exposure: under it the picture darkens.
        #[serde(default = "default_min_ev100")]
        min_ev100: f32,
        /// The brightest scene's exposure: past it the picture brightens.
        #[serde(default = "default_max_ev100")]
        max_ev100: f32,
        /// EV taken off the metered exposure: positive brightens.
        #[serde(default)]
        compensation: f32,
        /// EV a second the exposure rises at when the scene brightens.
        #[serde(default = "default_speed_up")]
        speed_up: f32,
        /// EV a second the exposure falls at when the scene darkens.
        #[serde(default = "default_speed_down")]
        speed_down: f32,
    },
}

fn default_min_ev100() -> f32 {
    AutoSettings::DEFAULT.min_ev100
}

fn default_max_ev100() -> f32 {
    AutoSettings::DEFAULT.max_ev100
}

fn default_speed_up() -> f32 {
    AutoSettings::DEFAULT.speed_up
}

fn default_speed_down() -> f32 {
    AutoSettings::DEFAULT.speed_down
}

impl Default for Exposure3D {
    fn default() -> Self {
        Self::SIMPLE
    }
}

impl Exposure3D {
    /// The exposure simple units fix every camera at, and the manual
    /// default: what maps a stored energy of 1 to 1.
    pub const SIMPLE_EV100: f32 = 15.0;

    /// The lowest EV100 a camera is exposed at: a moonless night is about
    /// −6; under −20 the scale would overflow a bloom threshold's float.
    pub const MIN_EV100: f32 = -20.0;

    /// The highest EV100 a camera is exposed at: the sun's disc is about
    /// 33.
    pub const MAX_EV100: f32 = 40.0;

    /// [`Manual`](Self::Manual) at [`SIMPLE_EV100`](Self::SIMPLE_EV100).
    pub const SIMPLE: Self = Self::Manual {
        ev100: Self::SIMPLE_EV100,
    };

    /// [`Auto`](Self::Auto) with its defaults: EV100 −2 (a dim room at
    /// night) to 18 (snow in sun), no compensation, rising at 3 EV a
    /// second and falling at 1 — the eye recovers from a dark room faster
    /// than it adapts to one (Bevy's speeds).
    pub const AUTO: Self = Self::Auto {
        min_ev100: AutoSettings::DEFAULT.min_ev100,
        max_ev100: AutoSettings::DEFAULT.max_ev100,
        compensation: AutoSettings::DEFAULT.compensation,
        speed_up: AutoSettings::DEFAULT.speed_up,
        speed_down: AutoSettings::DEFAULT.speed_down,
    };

    /// Whether it is the default, [`SIMPLE`](Self::SIMPLE).
    pub fn is_default(&self) -> bool {
        *self == Self::SIMPLE
    }

    /// `ev100` as exposed: within [`MIN_EV100`](Self::MIN_EV100)`..=`
    /// [`MAX_EV100`](Self::MAX_EV100), 15 when not a finite number.
    pub fn held(ev100: f32) -> f32 {
        if ev100.is_finite() {
            ev100.clamp(Self::MIN_EV100, Self::MAX_EV100)
        } else {
            Self::SIMPLE_EV100
        }
    }

    /// What the stored light is multiplied by at exposure `ev100`:
    /// `2^(15 − ev100)`, [`held`](Self::held) in range — exactly 1.0 at
    /// 15, as `exp2` of an integer is exact.
    pub fn scale(ev100: f32) -> f32 {
        (Self::SIMPLE_EV100 - Self::held(ev100)).exp2()
    }

    /// The EV100 a scene whose stored luminance averages `2^log_energy`
    /// meters at: `log_energy + log2(K · 100 / 12.5)`.
    pub fn metered_ev100(log_energy: f32) -> f32 {
        log_energy + EV100_OF_LOG_ENERGY
    }

    /// What the inspector shows and the frame warns about once, if any:
    /// a number that is not finite, a range upside down, a negative speed.
    pub fn problem(&self) -> Option<&'static str> {
        match *self {
            Self::Manual { ev100 } => {
                if !ev100.is_finite() {
                    Some("its EV100 is not a number; exposed at 15")
                } else if ev100 != Self::held(ev100) {
                    Some("its EV100 is outside −20..40; exposed at the nearest end")
                } else {
                    None
                }
            }
            Self::Auto {
                min_ev100,
                max_ev100,
                compensation,
                speed_up,
                speed_down,
            } => {
                if ![min_ev100, max_ev100, compensation, speed_up, speed_down]
                    .iter()
                    .all(|v| v.is_finite())
                {
                    Some("a number of its exposure is not a number; that one is its default")
                } else if min_ev100 < Self::MIN_EV100 || max_ev100 > Self::MAX_EV100 {
                    Some("its EV100 range reaches outside −20..40; held there")
                } else if min_ev100 > max_ev100 {
                    Some("its minimum EV100 is over its maximum; the maximum is the minimum")
                } else if speed_up < 0.0 || speed_down < 0.0 {
                    Some("an adaptation speed is negative; it is held at 0")
                } else {
                    None
                }
            }
        }
    }
}

/// The automatic exposure's numbers made drawable: non-finite ones their
/// default, the range the right way up, the speeds at least 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoSettings {
    /// The lowest EV100 it adapts to.
    pub min_ev100: f32,
    /// The highest EV100 it adapts to, at least `min_ev100`.
    pub max_ev100: f32,
    /// EV taken off the metered exposure.
    pub compensation: f32,
    /// EV a second while rising.
    pub speed_up: f32,
    /// EV a second while falling.
    pub speed_down: f32,
}

impl AutoSettings {
    /// [`Exposure3D::AUTO`]'s numbers.
    pub const DEFAULT: Self = Self {
        min_ev100: -2.0,
        max_ev100: 18.0,
        compensation: 0.0,
        speed_up: 3.0,
        speed_down: 1.0,
    };

    /// `exposure`'s numbers made drawable, or `None` for a manual one.
    pub fn of(exposure: &Exposure3D) -> Option<Self> {
        let Exposure3D::Auto {
            min_ev100,
            max_ev100,
            compensation,
            speed_up,
            speed_down,
        } = *exposure
        else {
            return None;
        };
        let d = Self::DEFAULT;
        let or = |v: f32, d: f32| if v.is_finite() { v } else { d };
        let min = Exposure3D::held(or(min_ev100, d.min_ev100));
        Some(Self {
            min_ev100: min,
            max_ev100: Exposure3D::held(or(max_ev100, d.max_ev100)).max(min),
            compensation: or(compensation, d.compensation),
            speed_up: or(speed_up, d.speed_up).max(0.0),
            speed_down: or(speed_down, d.speed_down).max(0.0),
        })
    }

    /// The log₂ stored luminance under which a part of the picture only
    /// counts as dark: the one that alone would aim at `min_ev100`. The
    /// meter leaves such parts — a black clear, a night sky past a window
    /// — out of the average, so forty per cent of black does not aim six
    /// EV too bright; black itself is dark whatever the range. A picture
    /// that is nothing else aims at `min_ev100`
    /// (`exposure3d.wgsl`'s `dark_log`).
    pub fn dark_log(&self) -> f32 {
        self.min_ev100 - EV100_OF_LOG_ENERGY + self.compensation
    }

    /// The exposure a frame metered at an average log₂ stored luminance of
    /// `log_energy` aims for: metered, compensated, within the range. NaN
    /// when the frame metered nothing.
    pub fn target(&self, log_energy: f32) -> f32 {
        let ev = Exposure3D::metered_ev100(log_energy) - self.compensation;
        if ev.is_finite() {
            ev.clamp(self.min_ev100, self.max_ev100)
        } else {
            f32::NAN
        }
    }

    /// One frame of adaptation, `seconds` long, from `previous` towards
    /// `target` — what `exposure3d.wgsl`'s `fs_adapt` computes, number for
    /// number. A step rises at most `speed_up · seconds` and falls at most
    /// `speed_down · seconds`, never past the target. A previous exposure
    /// that is not finite (none yet, or a reset) jumps to the target; a
    /// target that is not finite (nothing metered) keeps the previous;
    /// neither, the range's nearest to 15.
    pub fn adapt(&self, previous: f32, target: f32, seconds: f32) -> f32 {
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        match (previous.is_finite(), target.is_finite()) {
            (false, false) => Exposure3D::SIMPLE_EV100.clamp(self.min_ev100, self.max_ev100),
            (false, true) => target,
            (true, false) => previous,
            (true, true) => {
                let delta = target - previous;
                let step = if delta > 0.0 {
                    delta.min(self.speed_up * seconds)
                } else {
                    delta.max(-self.speed_down * seconds)
                };
                previous + step
            }
        }
    }
}
