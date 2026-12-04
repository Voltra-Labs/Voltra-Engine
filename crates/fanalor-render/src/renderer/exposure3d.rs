//! A 3D shot's exposure as the renderer keeps it: each camera's adapted
//! exposure from frame to frame, the frame's length, and its readout.

use std::collections::HashMap;

use super::Renderer;
use crate::post::Exposed;
use crate::render3d::{AdaptedExposure3D, AutoExposurePass, AutoSettings, Exposure3D, Hdr3D};

/// What the renderer keeps for automatic exposure: made with the first
/// automatically exposed shot.
#[derive(Debug, Default)]
pub(super) struct ExposureState {
    pass: Option<AutoExposurePass>,
    /// Each eye's adapted exposure, and the frame it last adapted in.
    eyes: HashMap<u64, (AdaptedExposure3D, u64)>,
    /// The frame being drawn: counted by [`Renderer::begin_frame`].
    frame: u64,
    /// How long the frame being drawn lasts, in seconds.
    seconds: f32,
    /// Whether an automatic exposure on an 8-bit target was said.
    warned: bool,
}

impl ExposureState {
    /// Starts the next frame: an eye that adapted in neither the frame
    /// just ended nor the one before is let go — its camera was cut away
    /// from, and starts over if it comes back.
    pub(super) fn begin_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.eyes.retain(|_, (_, used)| *used + 2 >= frame);
    }
}

impl Renderer {
    /// Sets how long the frame about to be drawn lasts, in seconds: how far
    /// an automatic exposure adapts in it. 0 (the default) holds every
    /// exposure where it is; not finite or negative counts as 0.
    pub fn set_exposure_seconds(&mut self, seconds: f32) {
        self.exposure3d.seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
    }

    /// Forgets every camera's adapted exposure: each starts over at what it
    /// meters the next time it draws. On a scene change; a camera cut —
    /// another camera drawing a shot — starts over by itself.
    pub fn reset_exposure(&mut self) {
        self.exposure3d.eyes.clear();
    }

    /// The EV100 the camera `eye` was last exposed at automatically, a
    /// frame or two behind and without waiting: for a readout. `None`
    /// until the first copy arrives, or for an eye not exposed
    /// automatically.
    pub fn exposure_readout(&mut self, eye: u64) -> Option<f32> {
        let (device, queue) = (self.ctx.device(), self.ctx.queue());
        let (adapted, _) = self.exposure3d.eyes.get_mut(&eye)?;
        adapted.readout(device, queue)
    }

    /// Whether an automatic exposure cannot adapt here: the 3D target is
    /// 8-bit (no float target this device draws), so an automatic camera
    /// is exposed at EV100 15 within its range.
    pub fn auto_exposure_falls_back(&mut self) -> bool {
        self.hdr_3d().format != Hdr3D::FORMAT
    }

    /// The EV100 the camera `eye` was last exposed at automatically,
    /// waiting for the GPU: for tests and tools, not a frame.
    pub fn read_exposure_now(&self, eye: u64) -> Option<f32> {
        let (adapted, _) = self.exposure3d.eyes.get(&eye)?;
        adapted.read_now(self.ctx.device(), self.ctx.queue())
    }

    /// Meters and adapts `eye`'s exposure over `picture` when `exposure`
    /// is automatic, once a frame an eye; what the post pass exposes by.
    /// An eye that did not adapt in the frame before starts over. A target
    /// of 8 bits cannot meter past 1: exposed at EV100 15 within the
    /// range, said once.
    pub(super) fn expose(
        state: &mut ExposureState,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        (picture, hdr): (&wgpu::TextureView, Hdr3D),
        exposure: &Exposure3D,
        eye: u64,
    ) {
        let Some(auto) = AutoSettings::of(exposure) else {
            return;
        };
        if hdr.format != Hdr3D::FORMAT {
            if !state.warned {
                state.warned = true;
                log::warn!(
                    "automatic exposure needs a float target this device cannot draw; exposed \
                     at EV100 15 within its range"
                );
            }
            return;
        }
        let frame = state.frame;
        let seconds = state.seconds;
        let pass = state
            .pass
            .get_or_insert_with(|| AutoExposurePass::new(device));
        let (adapted, used) = state
            .eyes
            .entry(eye)
            .or_insert_with(|| (AdaptedExposure3D::new(device), 0));
        if *used == frame && frame != 0 {
            // A second shot of one camera this frame: exposed alike.
            return;
        }
        let reset = *used + 1 != frame;
        pass.record(
            device, queue, encoder, picture, adapted, &auto, seconds, reset,
        );
        *used = frame;
    }

    /// What the post pass exposes `exposure` by for `eye`: the adapted
    /// target after [`expose`](Self::expose), else a fixed EV100 — the
    /// manual one, or for an automatic exposure that could not adapt, 15
    /// within its range.
    pub(super) fn exposed<'a>(
        state: &'a ExposureState,
        exposure: &Exposure3D,
        eye: u64,
    ) -> Exposed<'a> {
        match (exposure, AutoSettings::of(exposure)) {
            (Exposure3D::Manual { ev100 }, _) => Exposed {
                ev100: *ev100,
                adapted: None,
            },
            (_, auto) => {
                let adapted = state
                    .eyes
                    .get(&eye)
                    .filter(|(_, used)| *used == state.frame)
                    .map(|(adapted, _)| adapted.latest());
                let ev100 = auto.map_or(Exposure3D::SIMPLE_EV100, |a| {
                    Exposure3D::SIMPLE_EV100.clamp(a.min_ev100, a.max_ev100)
                });
                Exposed { ev100, adapted }
            }
        }
    }
}
