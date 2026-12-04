//! A model's shape without its vertices: what placing it in a scene needs.

use super::{Camera, Light, Node};

/// What a glTF file's JSON says about how it is put together — its node
/// tree, which primitives each mesh draws with which material, its
/// cameras and lights — read without its buffers.
///
/// What a scene spawns from: a model instance's entities and the
/// sub-asset paths their mesh instances name. Cheap next to a whole
/// [`Model`](crate::Model): no buffer is fetched, no accessor read, no
/// tangent generated. Indices are the file's own, as in a `Model`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    /// The meshes, in the file's order.
    pub meshes: Vec<MeshOutline>,
    /// Each material's name, in the file's order.
    pub materials: Vec<Option<String>>,
    /// Every node, in the file's order.
    pub nodes: Vec<Node>,
    /// The nodes the model is placed from, as [`Model::roots`](crate::Model::roots).
    pub roots: Vec<usize>,
    /// The cameras, in the file's order.
    pub cameras: Vec<Camera>,
    /// The `KHR_lights_punctual` lights, in the file's order.
    pub lights: Vec<Light>,
}

/// One mesh's primitives, as a scene names them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeshOutline {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// The primitives a full read keeps: triangles (lists, strips, fans)
    /// whose `POSITION` holds a vertex. Points, lines and empty ones are
    /// left out, as [`Mesh::primitives`](crate::Mesh::primitives) leaves them.
    pub primitives: Vec<PrimitiveOutline>,
}

/// One primitive: which it is, and its material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrimitiveOutline {
    /// Which of its mesh's primitives in the file this is.
    pub index: usize,
    /// The material's index; `None` for glTF's default material.
    pub material: Option<usize>,
}
