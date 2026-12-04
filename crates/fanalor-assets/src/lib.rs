//! Loading and caching the files a scene refers to.
//!
//! A scene names a texture by path; this crate turns that path into a
//! `fanalor_render::Texture` on the GPU, once, no matter how many entities name
//! it. Sits below `fanalor-scene` and above `fanalor-render`, and reaches wgpu
//! only through `fanalor_render::wgpu`.

#![warn(missing_docs)]

pub mod atlas;
pub mod atlases;
pub mod browse;
pub mod clips;
pub mod comments;
pub mod error;
pub mod fonts;
pub mod fs;
pub mod handle;
pub mod material;
pub mod materials;
pub mod meshes;
pub mod models;
pub mod pack;
pub mod packer;
pub mod panoramas;
pub mod path;
pub mod placeholder;
pub mod ron_text;
pub mod root;
pub mod silhouette;
pub mod size;
pub mod store;
pub mod textures;
pub mod watch;

pub use atlas::{Atlas, AtlasError, AtlasFile, Frame, FrameEntry, FrameMeta, Grid, Trim};
pub use atlases::Atlases;
pub use browse::{Entry, EntryKind};
pub use clips::{ClipSettings, Clips, CLIP_SETTINGS_VERSION};
pub use comments::leading_comments;
pub use error::AssetError;
pub use fonts::{Font, Fonts, DEFAULT_FONT};
pub use handle::Handle;
pub use material::{
    build_custom, check_custom, compose_custom, custom_texture_paths, CustomSurfaceSource,
    CustomTextureFile, CustomTexturePath, Material, MaterialDomain, MaterialFile, StandardFile,
    SurfaceSource, SurfaceTexturePaths,
};
pub use materials::{read_material_file, Materials};
pub use meshes::{BuiltinMesh, MeshPath, Meshes, ResolvedMesh};
pub use models::{
    read_outline, ModelAsset, ModelColliders, ModelImport, ModelLabel, ModelMaterial, ModelMesh,
    ModelPrimitive, ModelSinks, Models,
};
pub use panoramas::Panoramas;
pub use path::AssetPath;
pub use ron_text::pretty_ron;
pub use root::{default_root, ROOT_ENV};
pub use silhouette::Silhouettes;
pub use size::TextureSizes;
pub use store::Assets;
pub use textures::{DecodedTexture, RenderTexture, Textures};
pub use watch::AssetWatcher;

/// The rasterizer, for a caller that needs a face's own metrics. Only this
/// crate names it in its manifest.
pub use fontdue;

/// The glTF reader, for the node, camera and light types a
/// [`ModelAsset`] carries.
pub use fanalor_gltf;
