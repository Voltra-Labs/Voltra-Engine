//! What the renderer keeps for 3D between frames: the pass, the surface
//! layouts, each shot size's targets and what has been said about the
//! device.

use std::collections::HashSet;

use crate::render3d::{Hdr3D, HdrDegraded, Pass3D, SurfaceLayouts, Targets3D};

/// How many shots' targets are kept at most, by size: a split screen and a
/// picture in a picture are three. The backstop to the age rule
/// ([`Renderer::begin_frame`]): past it the least recently drawn is let
/// go, and a frame of more 3D sizes than this remakes some each frame.
pub(super) const KEPT_TARGETS: usize = 4;

/// What the renderer keeps for 3D, made with the first 3D frame: a 2D game
/// never builds a pass or a target.
#[derive(Debug)]
pub(super) struct State3D {
    pub(super) pass: Option<Pass3D>,
    /// What surface pipelines and materials bind against; made with the
    /// first material.
    pub(super) layouts: Option<SurfaceLayouts>,
    /// Targets by use, the most recent last, each with the frame it was
    /// last drawn in.
    pub(super) targets: Vec<(Targets3D, u64)>,
    /// The frame being drawn: counted by [`Renderer::begin_frame`].
    pub(super) frame: u64,
    /// The samples a pixel asked for: 1 or 4.
    pub(super) samples: u32,
    /// What has been said about the device falling short, once each.
    pub(super) warned: HashSet<HdrDegraded>,
    /// The shadow map sizes asked for past the device's limit, said once
    /// each.
    pub(super) shadow_warned: HashSet<u32>,
    /// The sky cube sizes asked for past the device's limit, said once
    /// each.
    pub(super) radiance_warned: HashSet<u32>,
    /// Whether sky cubes made in 8 bits were said.
    pub(super) cube_degraded_warned: bool,
    /// What prefilters a sky's cube; made with the first.
    pub(super) prefilter: Option<crate::render3d::Prefilter>,
}

impl Default for State3D {
    fn default() -> Self {
        Self {
            pass: None,
            layouts: None,
            targets: Vec::new(),
            frame: 0,
            samples: Hdr3D::DEFAULT_SAMPLES,
            warned: HashSet::new(),
            shadow_warned: HashSet::new(),
            radiance_warned: HashSet::new(),
            cube_degraded_warned: false,
            prefilter: None,
        }
    }
}

impl State3D {
    /// Targets for `hdr` at `width` × `height`: one kept from an earlier
    /// shot of that size, or new.
    pub(super) fn acquire(
        &mut self,
        device: &wgpu::Device,
        hdr: Hdr3D,
        (width, height): (u32, u32),
    ) -> &Targets3D {
        let size = (width.max(1), height.max(1));
        let found = self
            .targets
            .iter()
            .position(|(t, _)| t.hdr() == hdr && t.size() == size);
        let targets = match found {
            Some(at) => self.targets.remove(at).0,
            None => {
                if self.targets.len() >= KEPT_TARGETS {
                    self.targets.remove(0);
                }
                Targets3D::new(device, hdr, width, height)
            }
        };
        self.targets.push((targets, self.frame));
        &self.targets.last().expect("pushed just above").0
    }

    /// Starts frame `frame + 1`: lets go of every target drawn in neither
    /// the frame just ended nor the one before — a size a window was
    /// dragged through, a sample count since changed.
    pub(super) fn begin_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.targets.retain(|(_, used)| used + 2 >= frame);
    }
}
