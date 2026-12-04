//! Turning filesystem events into the [`AssetPath`]s that changed.
//!
//! One concept, and deliberately not two: this knows nothing about textures,
//! handles or the GPU. [`Textures::reload`](crate::textures::Textures::reload)
//! consumes what this produces, and the caller — `fanalor_core::App` — is what
//! joins them. That seam is where a second kind of asset would attach.
//!
//! There is no subscriber registry, because there is one consumer and the shape
//! of the second is not known.

//!
//! The watcher itself is native: a browser has no files to watch, and its
//! [`AssetWatcher`] says so when asked to start.

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use native::AssetWatcher;
#[cfg(target_arch = "wasm32")]
pub use web::AssetWatcher;

use crate::atlas::is_atlas;

/// File extensions that can become a texture, lowercase, without the dot.
///
/// The filter is by extension rather than by event kind, which is Unreal's
/// shape too. It also means the scene format's atomic save — `demo.ron.tmp`,
/// renamed over `demo.ron` — is ignored without a rule about our own temporary
/// files.
pub const TEXTURE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];

/// Whether a file name ends in an extension this engine can load as a texture.
///
/// Here rather than beside the browser because this is where the list lives,
/// and a second copy of the match would drift from it.
pub fn is_texture(name: &str) -> bool {
    has_extension(name, TEXTURE_EXTENSIONS)
}

/// File extensions that can become a [`ModelAsset`](crate::ModelAsset),
/// lowercase, without the dot: glTF 2.0 as JSON and as binary.
pub const MODEL_EXTENSIONS: &[&str] = &["gltf", "glb"];

/// Whether a file name is something [`Models`](crate::Models) loads.
pub fn is_model(name: &str) -> bool {
    has_extension(name, MODEL_EXTENSIONS)
}

/// Whether a file name is a model's import settings — `crate.glb.import.ron`
/// beside `crate.glb` ([`ModelImport`](crate::ModelImport)): what a scene's
/// instances of the model are made with, so saving one re-syncs them.
pub fn is_model_import(name: &str) -> bool {
    name.to_ascii_lowercase()
        .strip_suffix(".import.ron")
        .is_some_and(is_model)
}

/// Whether a file name is a buffer a `.gltf` usually keeps beside it:
/// `.bin`, which [`Models::reload`](crate::Models::reload) reloads every
/// model naming. A buffer under any other name is passed on once its model
/// names it ([`AssetWatcher::also_watch`]).
pub fn is_model_buffer(name: &str) -> bool {
    has_extension(name, &["bin"])
}

/// File extensions that can become a sky's panorama, lowercase, without the
/// dot: Radiance `.hdr`, the one HDR format the workspace's `image` decodes.
pub const PANORAMA_EXTENSIONS: &[&str] = &["hdr"];

/// Whether a file name is something [`Panoramas`](crate::Panoramas) loads.
pub fn is_panorama(name: &str) -> bool {
    has_extension(name, PANORAMA_EXTENSIONS)
}

/// File extensions that can become a [`Clip`](fanalor_audio::Clip), lowercase,
/// without the dot.
///
/// Exactly the formats the workspace builds `symphonia` with. A name here
/// whose decoder is not compiled in would be watched, listed as a sound, and
/// then fail to decode every time.
pub const CLIP_EXTENSIONS: &[&str] = &["wav", "ogg"];

/// Whether a file name is something [`Clips`](crate::Clips) loads: a sound
/// in one of [`CLIP_EXTENSIONS`], or a clip's settings (`*.clip.ron`).
pub fn is_clip(name: &str) -> bool {
    has_extension(name, CLIP_EXTENSIONS) || is_clip_settings(name)
}

/// Whether a file name is a clip's settings: `*.clip.ron`, naming a sound and
/// saying how to play it — streamed, and where it loops.
pub fn is_clip_settings(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".clip.ron")
}

/// File extensions that can become a [`Font`](crate::Font), lowercase,
/// without the dot. What `fontdue` parses: TrueType and OpenType outlines.
pub const FONT_EXTENSIONS: &[&str] = &["ttf", "otf"];

/// Whether a file name ends in an extension this engine can load as a font.
pub fn is_font(name: &str) -> bool {
    has_extension(name, FONT_EXTENSIONS)
}

/// File extensions a material's shader is written in, lowercase, without
/// the dot: a sprite material's fragment function and a surface material's
/// `surface()` alike.
pub const SHADER_EXTENSIONS: &[&str] = &["wgsl"];

/// Whether a file name is a material's shader, which
/// [`Materials::reload`](crate::Materials::reload) reloads every material
/// naming.
pub fn is_shader(name: &str) -> bool {
    has_extension(name, SHADER_EXTENSIONS)
}

/// Whether a file name is an input map: `*.input.ron`, the suffix that
/// keeps it out of the scene list the way `*.atlas.ron` keeps a slicing out.
pub fn is_input_map(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".input.ron")
}

/// Whether a file name is a project's sorting layers: `*.layers.ron`.
pub fn is_sorting_layers(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".layers.ron")
}

/// Whether a file name is a project's bus layout: `*.buses.ron`.
pub fn is_bus_layout(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".buses.ron")
}

/// Whether a file name is a project's render settings: `*.render.ron`
/// (`default.render.ron`, its MSAA and later its shadow and light units).
pub fn is_render_settings(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".render.ron")
}

/// Whether a file name is a property-animation clip: `*.anim.ron`.
pub fn is_animation(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".anim.ron")
}

/// Whether a file name is an animation state machine: `*.animator.ron`.
pub fn is_animator(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".animator.ron")
}

/// Whether a file name is a scene, which is also what a prefab is.
///
/// Any `.ron` that is not a slicing, an input map, a layer list, a clip,
/// a state machine or a model's import settings. The atomic save's
/// `demo.ron.tmp` does not match, so a save is seen once, as the rename
/// lands.
pub fn is_scene(name: &str) -> bool {
    has_extension(name, &["ron"])
        && !is_atlas(name)
        && !is_clip_settings(name)
        && !is_input_map(name)
        && !is_sorting_layers(name)
        && !is_bus_layout(name)
        && !is_render_settings(name)
        && !is_animation(name)
        && !is_animator(name)
        && !is_model_import(name)
}

fn has_extension(name: &str, extensions: &[&str]) -> bool {
    let Some((_, extension)) = name.rsplit_once('.') else {
        return false;
    };
    extensions.contains(&extension.to_ascii_lowercase().as_str())
}
