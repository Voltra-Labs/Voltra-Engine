//! What casts a frame's shadow: the instances and draws of each cascade.

use std::ops::Range;

use super::settings::MAX_CASCADES;
use crate::render3d::instance::Instance3D;
use crate::render3d::scene::MeshDraw3D;

/// The shadow pass's input: every caster instance of every cascade, the
/// instanced draws over them, and which of the draws each cascade makes —
/// what the scene side's draw list culls against each cascade's box.
#[derive(Debug, Clone)]
pub struct ShadowCasters3D<'a> {
    /// The casters' instances, a cascade's after another's: one that
    /// falls in two cascades is in both.
    pub instances: &'a [Instance3D],
    /// The draws over them; each names a range of `instances`.
    pub draws: &'a [MeshDraw3D<'a>],
    /// Which of `draws` each cascade draws, nearest cascade first.
    pub cascades: [Range<u32>; MAX_CASCADES],
}

impl ShadowCasters3D<'_> {
    /// Nothing casts: each cascade is cleared and nothing drawn into it.
    pub const NONE: ShadowCasters3D<'static> = ShadowCasters3D {
        instances: &[],
        draws: &[],
        cascades: [0..0, 0..0, 0..0, 0..0],
    };
}
