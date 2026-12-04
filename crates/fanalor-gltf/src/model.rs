//! What a glTF file holds, as plain data: no `gltf` type, no engine type,
//! so the asset layer can turn it into meshes, materials and textures
//! without this crate knowing either.

mod material;
mod mesh;
mod node;
mod outline;

pub use material::{AlphaMode, Material, TextureRef, UvTransform};
pub use mesh::{Mesh, Primitive};
pub use node::{Camera, Light, LightKind, Node, Projection};
pub use outline::{MeshOutline, Outline, PrimitiveOutline};

/// One glTF file, read whole and checked.
///
/// Indices between its parts are glTF's own — `Node::mesh` is an index
/// into [`meshes`](Self::meshes) — so a sub-asset's label (`#Mesh0`) is the
/// index the file gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    /// The meshes, in the file's order.
    pub meshes: Vec<Mesh>,
    /// The materials, in the file's order.
    pub materials: Vec<Material>,
    /// The images, in the file's order: where each one's bytes are.
    pub images: Vec<Image>,
    /// Every node, in the file's order.
    pub nodes: Vec<Node>,
    /// The nodes the model is placed from: the default scene's roots, else
    /// the first scene's, else every node no other node holds.
    pub roots: Vec<usize>,
    /// The cameras, in the file's order.
    pub cameras: Vec<Camera>,
    /// The `KHR_lights_punctual` lights, in the file's order.
    pub lights: Vec<Light>,
    /// What the file holds that is ignored — `COLOR_0`, `TEXCOORD_1`, morph
    /// targets — one line per kind, however often it occurs.
    pub warnings: Vec<String>,
}

/// One image of a model: its bytes, or where to find them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// Where its bytes are.
    pub source: ImageSource,
}

/// Where an image's bytes are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSource {
    /// Inside the file: a buffer view of the GLB, or a `data:` URI.
    Embedded {
        /// The encoded image (PNG, JPEG), not decoded.
        bytes: Vec<u8>,
        /// Its MIME type, when the file says.
        mime_type: Option<String>,
    },
    /// A file beside the model: the URI, percent-decoded, relative to the
    /// model's folder. Not checked against an asset root — that is the
    /// caller's, which knows where the root is.
    Relative(String),
}
