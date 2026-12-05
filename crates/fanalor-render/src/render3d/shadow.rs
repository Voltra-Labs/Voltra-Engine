//! Directional shadows, cascaded: one directional light a view casts
//! shadows, through a `Depth32Float` array of up to [`MAX_CASCADES`]
//! layers, each an orthographic box around a slice of the view
//! ([`ShadowCascades3D`]), drawn by the surface materials' shadow pass and
//! read by the lit shader through a comparison sampler.

mod cascade;
mod cascades;
mod casters;
mod map;
mod pass;
mod settings;
mod split;
mod uniform;

pub use cascade::Cascade3D;
pub use cascades::{ShadowCascades3D, MIN_SHADOW_RESOLUTION};
pub use casters::ShadowCasters3D;
pub use map::{
    ShadowMap3D, SHADOW_CLEAR, SHADOW_DEPTH_COMPARE, SHADOW_FORMAT, SHADOW_SAMPLE_COMPARE,
};
pub use pass::{ShadowDrawn, ShadowPass3D, KEEP_IDLE_SHOTS};
pub use settings::{ShadowSettings3D, MAX_CASCADES};
pub use split::cascade_splits;
pub(crate) use uniform::ShadowGpu;
