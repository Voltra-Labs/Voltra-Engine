//! What a 3D shot draws from, and the clock its surfaces read.

use fanalor_assets::{Materials, Textures};
use fanalor_ecs::World;

/// What a 3D shot draws from: the world, and the asset stores its
/// surfaces read — both resolved before the frame.
#[derive(Clone, Copy)]
pub(in crate::app) struct Sources3D<'a> {
    /// The world drawn.
    pub world: &'a World,
    /// The images surfaces sample.
    pub textures: &'a Textures,
    /// The surface materials; `None` before the asset root is known.
    pub materials: Option<&'a Materials>,
    /// What a surface's `in.time` reads: [`shader_seconds`] of the loop's
    /// clock.
    pub time: f32,
}

/// The loop's clock as a surface shader reads it: wrapped at an hour
/// ([`FrameUniform3D::TIME_WRAP`](fanalor_render::render3d::FrameUniform3D::TIME_WRAP))
/// in `f64` first, so the `f32` keeps a quarter of a millisecond however
/// long the game has been open.
pub(in crate::app) fn shader_seconds(elapsed: f64) -> f32 {
    let wrap = f64::from(fanalor_render::render3d::FrameUniform3D::TIME_WRAP);
    elapsed.rem_euclid(wrap) as f32
}
