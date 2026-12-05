//! Reading glTF 2.0 files into engine-neutral model data.
//!
//! The only crate that names `gltf` and `bevy_mikktspace`. It parses
//! bytes and nothing else: the asset layer (`fanalor-assets`) reads the
//! file and every buffer beside it through its one funnel — the disk, or
//! the web build's pack — confines their URIs to the asset root, and turns
//! the [`Model`] this hands back into meshes, surface materials and
//! textures. Nothing here touches a file system, a device or an engine
//! type, so it is tested with bytes alone.
//!
//! A file is untrusted input. Every accessor range is checked before it
//! is read, every size against [`Limits`], every URI judged before it is
//! followed, and a file that fails a check is refused whole with a
//! [`GltfError`] naming why — never partly read.

#![warn(missing_docs)]

mod accessor;
mod budget;
pub mod error;
pub mod limits;
pub mod model;
mod parse;
mod tangents;
pub mod uri;
mod warnings;

pub use error::GltfError;
pub use limits::Limits;
pub use model::{
    AlphaMode, Camera, Image, ImageSource, Light, LightKind, Material, Mesh, MeshOutline, Model,
    Node, Outline, Primitive, PrimitiveOutline, Projection, TextureRef, UvTransform,
};
pub use parse::{glb_json_range, outline, parse, Fetch, GLB_HEAD_BYTES, READ_EXTENSIONS};
