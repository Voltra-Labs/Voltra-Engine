//! The exposure the game's screen camera was last drawn at, for the
//! editor's game view to show.

use fanalor_render::render3d::Exposure3D;
use fanalor_render::Renderer;

use super::{eye_of, World3D};

/// What a 3D camera was last exposed at: its EV100 and whether it adapts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExposureReadout {
    /// The EV100: a manual exposure's at once, an automatic one's read back
    /// a frame or two behind — `None` until the first copy arrives.
    pub ev100: Option<f32>,
    /// Whether the exposure adapts to the scene.
    pub automatic: bool,
}

impl ExposureReadout {
    /// One line for a corner of a view: `"EV100 15.0"`,
    /// `"EV100 11.3 (auto)"`, `"EV100 … (auto)"` before the first reading.
    pub fn label(&self) -> String {
        let ev = self
            .ev100
            .map_or_else(|| "…".to_owned(), |ev| format!("{ev:.1}"));
        if self.automatic {
            format!("EV100 {ev} (auto)")
        } else {
            format!("EV100 {ev}")
        }
    }
}

impl World3D {
    /// The exposure of the screen camera last drawn, if one was — asking
    /// the renderer, without waiting, for an automatic one's latest.
    pub(in crate::app) fn exposure_readout(
        &self,
        renderer: &mut Renderer,
    ) -> Option<ExposureReadout> {
        let (camera, exposure) = self.last_exposed?;
        Some(match exposure {
            Exposure3D::Manual { ev100 } => ExposureReadout {
                ev100: Some(ev100),
                automatic: false,
            },
            Exposure3D::Auto { .. } => ExposureReadout {
                ev100: renderer.exposure_readout(eye_of(camera)),
                automatic: true,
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
        };
        assert_eq!(manual.label(), "EV100 15.0");
        let waiting = ExposureReadout {
            ev100: None,
            automatic: true,
        };
        assert_eq!(waiting.label(), "EV100 … (auto)");
    }
}
