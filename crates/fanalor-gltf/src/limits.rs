//! How large a glTF file may be before it is refused.

/// The caps [`parse`](crate::parse) holds a file to. A file is untrusted
/// input: without them a few hundred bytes of JSON could ask for gigabytes
/// (an accessor's `count` is a number, not data).
///
/// The defaults are generous for a game asset — a hero character is tens
/// of thousands of vertices, a whole level a few million — and well under
/// what a browser tab can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The `.gltf` or `.glb` file itself, in bytes.
    pub file_bytes: usize,
    /// Every buffer together — the GLB's binary chunk, `data:` URIs and
    /// external `.bin` files — in bytes.
    pub buffer_bytes: usize,
    /// Elements one accessor may hold: vertices of an attribute, indices.
    pub accessor_elements: usize,
    /// Primitives across every mesh.
    pub primitives: usize,
    /// Nodes in the tree.
    pub nodes: usize,
    /// Images.
    pub images: usize,
    /// Materials.
    pub materials: usize,
}

impl Limits {
    /// The caps an engine load uses.
    pub const DEFAULT: Self = Self {
        file_bytes: 512 << 20,
        buffer_bytes: 512 << 20,
        accessor_elements: 16 << 20,
        primitives: 16_384,
        nodes: 65_536,
        images: 1_024,
        materials: 4_096,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}
