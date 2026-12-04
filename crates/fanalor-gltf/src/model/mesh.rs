//! A model's meshes: each a list of primitives, each its own triangles
//! and material.

/// One glTF mesh: the primitives a node draws together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// Its drawable primitives. A primitive that is not triangles (points,
    /// lines) is left out and warned about, so `index` says which of the
    /// file's primitives each one is.
    pub primitives: Vec<Primitive>,
}

/// One primitive: vertices as separate attribute arrays of one length,
/// and triangles indexing them.
///
/// Every array is filled: normals computed flat when the file has none,
/// UVs zero, tangents generated (MikkTSpace) when the file has none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Primitive {
    /// Which of its mesh's primitives in the file this is: the label's
    /// `Primitive{index}`.
    pub index: usize,
    /// Positions in the mesh's own space, metres.
    pub positions: Vec<[f32; 3]>,
    /// Unit normals.
    pub normals: Vec<[f32; 3]>,
    /// `TEXCOORD_0`, `(0, 0)` the image's top-left (glTF's convention).
    pub uvs: Vec<[f32; 2]>,
    /// Unit tangents along increasing U, `w` the handedness: the
    /// bitangent is `cross(normal, tangent) * w` (glTF's convention).
    pub tangents: Vec<[f32; 4]>,
    /// Three per triangle, counter-clockwise seen from the front, each
    /// under `positions.len()`.
    pub indices: Vec<u32>,
    /// The material's index in [`Model::materials`](crate::Model::materials);
    /// `None` for glTF's default material.
    pub material: Option<usize>,
}
