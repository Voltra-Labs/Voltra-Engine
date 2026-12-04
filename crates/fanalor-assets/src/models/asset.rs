//! What a loaded model is — the handles of its parts and the tree they
//! hang from — and the stores loading one fills.

use fanalor_render::render3d::Mesh3D;
use fanalor_render::wgpu::{Device, Queue};
use fanalor_render::Texture;

use crate::handle::Handle;
use crate::material::Material;
use crate::materials::Materials;
use crate::meshes::Meshes;
use crate::path::AssetPath;
use crate::textures::Textures;

/// One loaded model: the handles of its parts in the stores, and its node
/// tree, cameras and lights as the file has them (a scene spawns them;
/// stage 144). A model that was refused has no parts and says why.
#[derive(Debug, Default)]
pub struct ModelAsset {
    /// Each mesh, in the file's order.
    pub meshes: Vec<ModelMesh>,
    /// Each material, in the file's order.
    pub materials: Vec<ModelMaterial>,
    /// Each image's texture, in the file's order.
    pub images: Vec<Handle<Texture>>,
    /// The node tree.
    pub nodes: Vec<fanalor_gltf::Node>,
    /// The nodes the model is placed from.
    pub roots: Vec<usize>,
    /// The cameras the nodes carry.
    pub cameras: Vec<fanalor_gltf::Camera>,
    /// The lights the nodes carry, in `KHR_lights_punctual`'s units.
    pub lights: Vec<fanalor_gltf::Light>,
    /// Why the file was refused — its parts are then empty — or `None`.
    pub error: Option<String>,
}

/// One mesh of a model.
#[derive(Debug, Clone)]
pub struct ModelMesh {
    /// The name the file gives it.
    pub name: Option<String>,
    /// Its primitives.
    pub primitives: Vec<ModelPrimitive>,
}

/// One primitive of a model's mesh: what a `MeshInstance3D` draws.
#[derive(Debug, Clone)]
pub struct ModelPrimitive {
    /// Its sub-asset path: what a scene names it by.
    pub path: AssetPath,
    /// Its mesh in [`Meshes`].
    pub mesh: Handle<Mesh3D>,
    /// Its material's sub-asset path; `None` for glTF's default material.
    pub material: Option<AssetPath>,
}

/// One material of a model.
#[derive(Debug, Clone)]
pub struct ModelMaterial {
    /// The name the file gives it.
    pub name: Option<String>,
    /// Its sub-asset path.
    pub path: AssetPath,
    /// Its surface material in [`Materials`].
    pub handle: Handle<Material>,
}

/// The stores a model's parts go into, and the device its images upload
/// to.
pub struct ModelSinks<'a> {
    /// Where its primitives go.
    pub meshes: &'a mut Meshes,
    /// Where its materials go.
    pub materials: &'a mut Materials,
    /// Where its images go.
    pub textures: &'a mut Textures,
    /// The device images upload to.
    pub device: &'a Device,
    /// The queue images upload through.
    pub queue: &'a Queue,
}
