//! A file's [`Outline`]: its JSON read and checked as [`parse`](super::parse)
//! checks it, and its buffers left alone.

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
    let (nodes, roots) = scene::read_nodes(&document, &mut Warnings::default())?;
    Ok(Outline {
        meshes,
        materials,
        nodes,
        roots,
        cameras: scene::read_cameras(&document),
        lights: scene::read_lights(&document),
    })
}
