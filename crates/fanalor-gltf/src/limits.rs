//! How large a glTF file may be before it is refused.

/// The caps [`parse`](crate::parse) holds a file to. A file is untrusted
/// input: without them a few hundred bytes of JSON could ask for gigabytes
/// (an accessor's `count` is a number, not data, and one accessor may be
/// read by every primitive).
///
/// Two kinds: counts the JSON states, checked once it is read, and running
/// totals charged as the file is read — every vertex, index and byte,
/// however many times the same accessor or file is named — so no cap can
/// be dodged by repeating a small thing.
///
/// The defaults are generous for a game asset — a hero character is tens
/// of thousands of vertices, a whole level a few million — and well under
/// what a browser tab can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The `.gltf` or `.glb` file itself, in bytes.
    pub file_bytes: usize,
    /// The JSON — the `.gltf` file, or a `.glb`'s JSON chunk — in bytes,
    /// checked before it is deserialized.
    pub json_bytes: usize,
    /// Every buffer together, in bytes: what the file declares, and what
    /// is actually read — the GLB's binary chunk, `data:` URIs, and each
    /// external `.bin` file fetched.
    pub buffer_bytes: usize,
    /// Embedded images together, in bytes: each image's copy out of its
    /// buffer view or `data:` URI, charged even when two share bytes.
    pub image_bytes: usize,
    /// Elements one accessor may hold: vertices of an attribute, indices.
    pub accessor_elements: usize,
    /// Vertices across every primitive, as read — a primitive's `POSITION`
    /// count, charged again for each primitive reading it — and as made:
    /// a primitive without normals is unwelded to one vertex per corner.
    pub vertices: usize,
    /// Triangle indices across every primitive: those read, those made for
    /// an unindexed primitive, and a strip's or fan's list.
    pub indices: usize,
    /// Primitives across every mesh.
    pub primitives: usize,
    /// Meshes.
    pub meshes: usize,
    /// Accessors.
    pub accessors: usize,
    /// Buffer views.
    pub buffer_views: usize,
    /// Buffers.
    pub buffers: usize,
    /// Nodes in the tree.
    pub nodes: usize,
    /// Levels from a top node to its deepest descendant, the top node
    /// counted: what a walk of the tree keeps per level stays bounded. A
    /// character's rig is tens deep.
    pub node_depth: usize,
    /// One node's name, in bytes. A name is part of every path through its
    /// node (a scene's record ids); art tools write tens of bytes.
    pub node_name_bytes: usize,
    /// Images.
    pub images: usize,
    /// Textures.
    pub textures: usize,
    /// Materials.
    pub materials: usize,
    /// Cameras.
    pub cameras: usize,
    /// `KHR_lights_punctual` lights.
    pub lights: usize,
}

impl Limits {
    /// The caps an engine load uses.
    pub const DEFAULT: Self = Self {
        file_bytes: 512 << 20,
        json_bytes: 64 << 20,
        buffer_bytes: 512 << 20,
        image_bytes: 512 << 20,
        accessor_elements: 16 << 20,
        vertices: 16 << 20,
        indices: 48 << 20,
        primitives: 16_384,
        meshes: 16_384,
        accessors: 262_144,
        buffer_views: 262_144,
        buffers: 1_024,
        nodes: 65_536,
        node_depth: 512,
        node_name_bytes: 1_024,
        images: 1_024,
        textures: 4_096,
        materials: 4_096,
        cameras: 1_024,
        lights: 4_096,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}
