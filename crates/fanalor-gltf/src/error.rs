//! Why a glTF file is refused: every refusal names its reason, so the
//! person who exported the file knows what to change.

use std::fmt;

/// Why [`parse`](crate::parse) refused a file. A refused file is never
/// partly read: the caller gets this, or the whole [`Model`](crate::Model).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GltfError {
    /// Not a glTF document: the JSON or the GLB container is malformed, or
    /// the document breaks the schema (an index naming nothing, a missing
    /// required field). `gltf`'s own words.
    Malformed(String),
    /// `extensionsRequired` names extensions this engine does not read:
    /// each as its name in the file and, where there is one, what it is
    /// commonly called ("Draco").
    RequiredExtensions(Vec<String>),
    /// A URI this engine will not follow: a scheme other than `data:`, an
    /// absolute path, a `data:` URI that is not base64, or one the caller's
    /// resolver refused (outside the asset root, not found).
    Uri {
        /// What names it: "buffer 0", "image 2".
        what: String,
        /// The URI as the file writes it, cut to a readable length.
        uri: String,
        /// Why it is refused.
        reason: String,
    },
    /// A buffer shorter than the `byteLength` the file declares for it.
    BufferTooShort {
        /// The buffer's index.
        buffer: usize,
        /// What the file declares.
        declared: usize,
        /// What there is.
        actual: usize,
    },
    /// An accessor whose elements reach past its buffer view or its
    /// buffer, or whose layout cannot be read as the attribute it feeds.
    Accessor {
        /// The accessor's index.
        accessor: usize,
        /// Why it cannot be read.
        reason: String,
    },
    /// A triangle index naming a vertex past the primitive's last.
    IndexOutOfRange {
        /// The mesh's index.
        mesh: usize,
        /// The primitive's index within its mesh.
        primitive: usize,
        /// The index.
        index: u32,
        /// How many vertices the primitive has.
        vertices: usize,
    },
    /// A primitive that cannot be drawn as triangles: attributes of
    /// different lengths, no positions, a partial triangle.
    Primitive {
        /// The mesh's index.
        mesh: usize,
        /// The primitive's index within its mesh.
        primitive: usize,
        /// Why.
        reason: String,
    },
    /// The node tree is not a forest: a node with two parents, or a cycle.
    Nodes(String),
    /// Something larger than [`Limits`](crate::Limits) allows.
    OverCap {
        /// What is too large: "the file", "accessor 3".
        what: String,
        /// How large it is, in the cap's unit.
        size: u64,
        /// The cap.
        cap: u64,
        /// The unit both are in: "bytes", "elements".
        unit: &'static str,
    },
}

impl fmt::Display for GltfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(e) => write!(f, "not a readable glTF file: {e}"),
            Self::RequiredExtensions(names) => write!(
                f,
                "the file requires {}, which this engine does not read; export it without",
                names.join(", ")
            ),
            Self::Uri { what, uri, reason } => write!(f, "{what}'s URI {uri:?}: {reason}"),
            Self::BufferTooShort {
                buffer,
                declared,
                actual,
            } => write!(
                f,
                "buffer {buffer} declares {declared} bytes but holds {actual}"
            ),
            Self::Accessor { accessor, reason } => write!(f, "accessor {accessor}: {reason}"),
            Self::IndexOutOfRange {
                mesh,
                primitive,
                index,
                vertices,
            } => write!(
                f,
                "mesh {mesh} primitive {primitive}: index {index} is past the last of \
                 {vertices} vertices"
            ),
            Self::Primitive {
                mesh,
                primitive,
                reason,
            } => write!(f, "mesh {mesh} primitive {primitive}: {reason}"),
            Self::Nodes(reason) => write!(f, "the node tree {reason}"),
            Self::OverCap {
                what,
                size,
                cap,
                unit,
            } => write!(f, "{what} is {size} {unit}, over the cap of {cap}"),
        }
    }
}

impl std::error::Error for GltfError {}
