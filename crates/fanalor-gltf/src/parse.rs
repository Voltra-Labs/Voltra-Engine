//! A glTF file's bytes into a [`Model`], or the reason it is refused.

mod buffers;
mod image;
mod material;
mod mesh;
mod outline;
mod scene;

use gltf::{Document, Gltf};

use crate::budget::Budget;
use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::Model;
use crate::warnings::{Ignored, Warnings};

pub use outline::{glb_json_range, outline, GLB_HEAD_BYTES};

/// The extensions this engine reads: any other one a file *requires* is
/// refused by name. One it merely *uses* is read past, as glTF allows.
pub const READ_EXTENSIONS: &[&str] = &[
    "KHR_lights_punctual",
    "KHR_materials_unlit",
    "KHR_texture_transform",
    "KHR_materials_emissive_strength",
];

/// What [`parse`] asks for an external buffer's bytes: its URI, percent-
/// decoded and relative to the file, and the most bytes it may hold. See
/// [`parse`] for what it must refuse.
pub type Fetch<'a> = dyn FnMut(&str, usize) -> Result<Vec<u8>, String> + 'a;

/// Reads a `.gltf` (JSON) or `.glb` (binary) file whole.
///
/// `fetch` is asked for the bytes of each external buffer by its URI —
/// percent-decoded and relative to the file — and the most bytes that
/// file may hold: what is left of [`Limits::buffer_bytes`]. It decides
/// what that URI may name: the asset layer confines it to the asset root
/// and reads it through its one funnel, natively and on the web. It must
/// refuse a file longer than the bytes it is allowed *before* reading it;
/// what it hands back is charged against the cap all the same, and a URI
/// named by several buffers is fetched once. `data:` URIs are decoded
/// here and never reach it; any other scheme is refused before it is
/// asked. An `Err` from it refuses the file with that reason.
///
/// Images are not fetched: an image beside the file comes back as its
/// relative path ([`ImageSource::Relative`](crate::ImageSource)), so the
/// caller loads it as any texture and two models naming one PNG share it.
pub fn parse(bytes: &[u8], limits: &Limits, fetch: &mut Fetch<'_>) -> Result<Model, GltfError> {
    let (document, blob) = read_document(bytes, limits)?;
    let mut budget = Budget::new(limits);
    let buffers = buffers::read(&document, blob, limits, &mut budget, fetch)?;
    let mut warnings = Warnings::default();
    let meshes = mesh::read_all(&document, &buffers, limits, &mut budget, &mut warnings)?;
    let materials = material::read_all(&document, &mut warnings);
    let images = image::read_all(&document, &buffers, &mut budget)?;
    let (nodes, roots) = scene::read_nodes(&document, limits, &mut warnings)?;
    let cameras = scene::read_cameras(&document);
    let lights = scene::read_lights(&document);
    for _ in document.skins() {
        warnings.note(Ignored::Skins);
    }
    for _ in document.animations() {
        warnings.note(Ignored::Animations);
    }
    Ok(Model {
        meshes,
        materials,
        images,
        nodes,
        roots,
        cameras,
        lights,
        warnings: warnings.into_lines(),
    })
}

/// The front half [`parse`] and [`outline`] share: the file's size, its
/// GLB header and JSON length checked, the JSON read, its required
/// extensions refused by name, validated, and its counts capped. Answers
/// the document and a `.glb`'s binary chunk.
fn read_document(bytes: &[u8], limits: &Limits) -> Result<(Document, Option<Vec<u8>>), GltfError> {
    if bytes.len() > limits.file_bytes {
        return Err(GltfError::OverCap {
            what: "the file".to_owned(),
            size: bytes.len() as u64,
            cap: limits.file_bytes as u64,
            unit: "bytes",
        });
    }
    check_glb_header(bytes)?;
    check_json_length(bytes, limits)?;
    let gltf = Gltf::from_slice_without_validation(bytes).map_err(malformed)?;
    refuse_required_extensions(&gltf)?;
    let Gltf { document, blob } = gltf;
    let document = Document::from_json(document.into_json()).map_err(malformed)?;
    check_counts(&document, limits)?;
    Ok((document, blob))
}

fn malformed(e: gltf::Error) -> GltfError {
    GltfError::Malformed(e.to_string())
}

/// The GLB header's declared length, checked before `gltf` reads it:
/// `gltf` subtracts the header's 12 bytes from it unchecked.
fn check_glb_header(bytes: &[u8]) -> Result<(), GltfError> {
    if !bytes.starts_with(b"glTF") {
        return Ok(());
    }
    let Some(length) = bytes.get(8..12) else {
        return Err(GltfError::Malformed(
            "the GLB header is cut short".to_owned(),
        ));
    };
    let length = u32::from_le_bytes([length[0], length[1], length[2], length[3]]) as usize;
    if length < 12 || length > bytes.len() {
        return Err(GltfError::Malformed(format!(
            "the GLB header declares {length} bytes; the file holds {}",
            bytes.len()
        )));
    }
    Ok(())
}

/// The JSON's length, capped before `serde` reads it: the whole file for
/// a `.gltf`, the first chunk's declared length for a `.glb` (checked to
/// lie inside the file; `gltf` refuses a first chunk that is not JSON).
fn check_json_length(bytes: &[u8], limits: &Limits) -> Result<(), GltfError> {
    let length = if bytes.starts_with(b"glTF") {
        let Some(chunk) = bytes.get(12..16) else {
            return Err(GltfError::Malformed("the GLB has no JSON chunk".to_owned()));
        };
        let length = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
        if length > bytes.len() - 20.min(bytes.len()) {
            return Err(GltfError::Malformed(format!(
                "the GLB's JSON chunk declares {length} bytes; the file holds {}",
                bytes.len()
            )));
        }
        length
    } else {
        bytes.len()
    };
    if length > limits.json_bytes {
        return Err(GltfError::OverCap {
            what: "the JSON".to_owned(),
            size: length as u64,
            cap: limits.json_bytes as u64,
            unit: "bytes",
        });
    }
    Ok(())
}

/// Refuses a file requiring an extension not in [`READ_EXTENSIONS`],
/// naming each — and what it is commonly called, so "requires Draco"
/// reads as an export setting to untick.
fn refuse_required_extensions(gltf: &Gltf) -> Result<(), GltfError> {
    let unread: Vec<String> = gltf
        .extensions_required()
        .filter(|name| !READ_EXTENSIONS.contains(name))
        .map(|name| match common_name(name) {
            Some(common) => format!("{common} ({name})"),
            None => name.to_owned(),
        })
        .collect();
    if unread.is_empty() {
        Ok(())
    } else {
        Err(GltfError::RequiredExtensions(unread))
    }
}

fn common_name(extension: &str) -> Option<&'static str> {
    Some(match extension {
        "KHR_draco_mesh_compression" => "Draco mesh compression",
        "EXT_meshopt_compression" | "KHR_meshopt_compression" => "meshopt compression",
        "KHR_texture_basisu" => "KTX2/BasisU textures",
        "EXT_texture_webp" => "WebP textures",
        "KHR_mesh_quantization" => "quantized vertices",
        _ => return None,
    })
}

/// The counts a file states, capped before anything is read for them.
fn check_counts(document: &Document, limits: &Limits) -> Result<(), GltfError> {
    let primitives: usize = document.meshes().map(|m| m.primitives().len()).sum();
    let lights = document.lights().map_or(0, Iterator::count);
    for (what, size, cap) in [
        ("the primitive count", primitives, limits.primitives),
        ("the mesh count", document.meshes().len(), limits.meshes),
        (
            "the accessor count",
            document.accessors().len(),
            limits.accessors,
        ),
        (
            "the buffer view count",
            document.views().len(),
            limits.buffer_views,
        ),
        ("the buffer count", document.buffers().len(), limits.buffers),
        ("the node count", document.nodes().len(), limits.nodes),
        ("the image count", document.images().len(), limits.images),
        (
            "the texture count",
            document.textures().len(),
            limits.textures,
        ),
        (
            "the material count",
            document.materials().len(),
            limits.materials,
        ),
        ("the camera count", document.cameras().len(), limits.cameras),
        ("the light count", lights, limits.lights),
    ] {
        if size > cap {
            return Err(GltfError::OverCap {
                what: what.to_owned(),
                size: size as u64,
                cap: cap as u64,
                unit: "items",
            });
        }
    }
    Ok(())
}
