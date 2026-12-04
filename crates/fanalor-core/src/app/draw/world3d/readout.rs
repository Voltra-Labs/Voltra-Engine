//! The exposure the game's screen camera was last drawn at, for the
//! editor's game view to show.

use fanalor_ecs::World;
use fanalor_render::render3d::{AutoSettings, Exposure3D};
use fanalor_render::Renderer;
use fanalor_scene::Camera3D;

use super::{eye_of, World3D};

/// What a 3D camera was last exposed at: its EV100 and whether it adapts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExposureReadout {
    /// The EV100: a manual exposure's at once, an automatic one's read back
    /// a frame or two behind — `None` until the first copy arrives.
    pub ev100: Option<f32>,
    /// Whether the exposure adapts to the scene.
    pub automatic: bool,
    /// Whether it is automatic but cannot adapt on this device (an 8-bit
    /// 3D target): exposed at 15 within its range.
    pub fallback: bool,
}

impl ExposureReadout {
    /// One line for a corner of a view: `"EV100 15.0"`,
    /// `"EV100 11.3 (auto)"`, `"EV100 … (auto)"` before the first reading,
    /// `"EV100 15.0 (8-bit fallback)"` where it cannot adapt.
    pub fn label(&self) -> String {
        let ev = self
            .ev100
            .map_or_else(|| "…".to_owned(), |ev| format!("{ev:.1}"));
        if self.fallback {
            format!("EV100 {ev} (8-bit fallback)")
        } else if self.automatic {
            format!("EV100 {ev} (auto)")
        } else {
            format!("EV100 {ev}")
        }
    }
}

impl World3D {
    /// The exposure of the screen camera last drawn, if one was and it is
    /// still a 3D camera in `world` — forgotten once it is not — asking the
    /// renderer, without waiting, for an automatic one's latest.
    pub(in crate::app) fn exposure_readout(
        &mut self,
        renderer: &mut Renderer,
        world: &World,
    ) -> Option<ExposureReadout> {
        let (camera, exposure) = self.last_exposed?;
        if world.get::<Camera3D>(camera).is_none() {
            self.last_exposed = None;
            return None;
        }
        Some(match exposure {
            Exposure3D::Manual { ev100 } => ExposureReadout {
                ev100: Some(Exposure3D::held(ev100)),
                automatic: false,
                fallback: false,
            },
            Exposure3D::Auto { .. } if renderer.auto_exposure_falls_back() => ExposureReadout {
                ev100: AutoSettings::of(&exposure)
                    .map(|auto| Exposure3D::SIMPLE_EV100.clamp(auto.min_ev100, auto.max_ev100)),
                automatic: true,
                fallback: true,
            },
            Exposure3D::Auto { .. } => ExposureReadout {
                ev100: renderer.exposure_readout(eye_of(camera)),
                automatic: true,
                fallback: false,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_readout_reads_as_one_line() {
        let manual = ExposureReadout {
            ev100: Some(15.0),
            automatic: false,
            fallback: false,
        };
        assert_eq!(manual.label(), "EV100 15.0");
        let waiting = ExposureReadout {
            ev100: None,
            automatic: true,
            fallback: false,
        };
        assert_eq!(waiting.label(), "EV100 … (auto)");
        let fallback = ExposureReadout {
            ev100: Some(15.0),
            automatic: true,
            fallback: true,
        };
        assert_eq!(fallback.label(), "EV100 15.0 (8-bit fallback)");
    }
}
