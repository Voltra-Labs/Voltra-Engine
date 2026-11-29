//! Mixing and playing the sounds a scene asks for.
//!
//! The engine's mixer is its own: voices, resampling, panning and the
//! summation all live here, and the platform is used only as a device to hand
//! finished buffers to. That is the shape Unity, Unreal and Godot all have —
//! each writes its mixer and drives WASAPI, CoreAudio and ALSA underneath —
//! and the reason to copy it is not symmetry. A wrapped mixer decides what
//! panning means, what happens when a voice runs out, and how a sound is tied
//! to the fixed tick; those are engine decisions, and they are also the ones
//! that have to be tested without a sound card.
//!
//! **This crate owns the audio backend.** Only `fanalor-audio` may depend on
//! `cpal` or `symphonia`, exactly as only `fanalor-render` may depend on `wgpu`
//! and only `fanalor-core` on `winit`. Everything above it deals in
//! [`Clip`]s, [`VoiceId`]s and [`PlayParams`].
//!
//! The layering inside is the same rule again: [`mixer`], [`voice`],
//! [`ramp`] and [`limiter`] are pure arithmetic with no thread and no device,
//! [`device`] is the thin shell that owns the `cpal` stream, [`stream`] decodes
//! long clips off the device's thread, and [`audio`] is the seam the engine
//! holds.

#![warn(missing_docs)]

pub mod audio;
pub mod bus;
pub mod clip;
pub mod command;
pub mod decode;
pub mod device;
pub mod effect;
pub mod error;
pub mod layout;
pub mod limiter;
pub mod mixer;
pub mod params;
pub mod ramp;
pub mod retired;
pub mod spatial;
pub mod stream;
#[cfg(test)]
mod testing;
pub mod voice;

pub use audio::Audio;
pub use bus::{BusId, Buses, DEFAULT_BUSES, MAX_BUSES};
pub use clip::Clip;
pub use command::Command;
pub use decode::{decode, decode_bytes, probe};
pub use device::Output;
pub use effect::{Effect, EffectDesc, Param, MAX_DELAY, MAX_EFFECTS};
pub use error::AudioError;
pub use layout::{check_layout, BusSettings};
pub use limiter::Limiter;
pub use mixer::{Mixer, BLOCK, DEFAULT_CAPACITY};
pub use params::PlayParams;
pub use ramp::{Curve, Ramp};
pub use retired::Retired;
pub use stream::{StreamInfo, StreamSource};
pub use voice::{Voice, VoiceId, SMOOTHING};
