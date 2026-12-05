//! A file's [`Outline`]: its JSON read and checked as [`parse`](super::parse)
//! checks it, and its buffers left alone — for a `.glb`, without reading
//! past its JSON chunk ([`glb_json_range`]).

use std::ops::Range;

use gltf::mesh::Mode;
use gltf::Semantic;

use super::{read_document, scene};
use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::{MeshOutline, Outline, PrimitiveOutline};
use crate::warnings::Warnings;

/// Reads how a `.gltf` or `.glb` is put together without reading its
/// buffers: refused for every reason [`parse`](super::parse) refuses a
/// file before it reads a buffer — the caps on the file, the JSON and the
/// counts, an unread required extension, a malformed or invalid document,
/// a node tree that is not a forest.
///
/// A file this accepts may still be refused by `parse` (a buffer missing,
/// an accessor past its view): its outline is what a scene spawns, and its
/// parts then draw as the missing mesh does. What `parse` warns about is
/// not said here; `parse` says it once.
///
/// `bytes` may be a whole file or, for a `.glb`, its JSON chunk alone
/// ([`glb_json_range`]): the outline reads nothing else.
pub fn outline(bytes: &[u8], limits: &Limits) -> Result<Outline, GltfError> {
    let (document, _blob) = read_document(bytes, limits)?;
    let meshes = document
        .meshes()
        .map(|mesh| MeshOutline {
            name: mesh.name().map(str::to_owned),
            primitives: mesh
                .primitives()
                .filter(|p| {
                    matches!(
                        p.mode(),
                        Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan
                    ) && p.get(&Semantic::Positions).is_none_or(|a| a.count() > 0)
                })
                .map(|p| PrimitiveOutline {
                    index: p.index(),
                    material: p.material().index(),
                })
                .collect(),
        })
        .collect();
    let materials = document
        .materials()
        .map(|m| m.name().map(str::to_owned))
        .collect();
    let (nodes, roots) = scene::read_nodes(&document, limits, &mut Warnings::default())?;
    Ok(Outline {
        meshes,
        materials,
        nodes,
        roots,
        cameras: scene::read_cameras(&document),
        lights: scene::read_lights(&document),
    })
}

/// The bytes needed to read a GLB header and its JSON chunk's header.
pub const GLB_HEAD_BYTES: usize = 20;

/// Where a `.glb`'s JSON chunk lies in the file, from the file's first
/// [`GLB_HEAD_BYTES`] (or fewer, when the file is shorter): `None` when
/// the file is not a GLB (a `.gltf` is all JSON). Refused for a header
/// declaring a file over [`Limits::file_bytes`] or a JSON chunk over
/// [`Limits::json_bytes`], a first chunk that is not JSON, or a header cut
/// short — so a reader of the outline reads at most `json_bytes` of a
/// file of any size.
pub fn glb_json_range(head: &[u8], limits: &Limits) -> Result<Option<Range<usize>>, GltfError> {
    if !head.starts_with(b"glTF") {
        return Ok(None);
    }
    let word = |at: usize| {
        head.get(at..at + 4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize)
            .ok_or_else(|| GltfError::Malformed("the GLB header is cut short".to_owned()))
    };
    let total = word(8)?;
    if total > limits.file_bytes {
        return Err(GltfError::OverCap {
            what: "the file".to_owned(),
            size: total as u64,
            cap: limits.file_bytes as u64,
            unit: "bytes",
        });
    }
    let length = word(12)?;
    if head.get(16..20) != Some(b"JSON".as_slice()) {
        return Err(GltfError::Malformed(
            "the GLB's first chunk is not its JSON".to_owned(),
        ));
    }
    if length > limits.json_bytes {
        return Err(GltfError::OverCap {
            what: "the JSON".to_owned(),
            size: length as u64,
            cap: limits.json_bytes as u64,
            unit: "bytes",
        });
    }
    if GLB_HEAD_BYTES + length > total {
        return Err(GltfError::Malformed(format!(
            "the GLB's JSON chunk declares {length} bytes; the header, {total} in all"
        )));
    }
    Ok(Some(GLB_HEAD_BYTES..GLB_HEAD_BYTES + length))
}
