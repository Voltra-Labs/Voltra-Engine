//! A glTF file's bytes into a [`Model`], or the reason it is refused.

mod buffers;
mod image;
mod material;
mod mesh;
mod scene;

use gltf::{Document, Gltf};

use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::Model;
use crate::warnings::{Ignored, Warnings};

/// The extensions this engine reads: any other one a file *requires* is
/// refused by name. One it merely *uses* is read past, as glTF allows.
pub const READ_EXTENSIONS: &[&str] = &[
    "KHR_lights_punctual",
    "KHR_materials_unlit",
    "KHR_texture_transform",
    "KHR_materials_emissive_strength",
];

/// Reads a `.gltf` (JSON) or `.glb` (binary) file whole.
///
/// `fetch` is asked for the bytes of each external buffer by its URI —
/// percent-decoded and relative to the file — and decides what that URI
/// may name: the asset layer confines it to the asset root and reads it
/// through its one funnel, natively and on the web. `data:` URIs are
/// decoded here and never reach it; any other scheme is refused before it
/// is asked. An `Err` from it refuses the file with that reason. It
/// should refuse a file over [`Limits::buffer_bytes`] before reading it.
///
/// Images are not fetched: an image beside the file comes back as its
/// relative path ([`ImageSource::Relative`](crate::ImageSource)), so the
/// caller loads it as any texture and two models naming one PNG share it.
pub fn parse(
    bytes: &[u8],
    limits: &Limits,
    fetch: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<Model, GltfError> {
    if bytes.len() > limits.file_bytes {
        return Err(GltfError::OverCap {
            what: "the file".to_owned(),
            size: bytes.len() as u64,
            cap: limits.file_bytes as u64,
            unit: "bytes",
        });
    }
    check_glb_header(bytes)?;
    let gltf = Gltf::from_slice_without_validation(bytes).map_err(malformed)?;
    refuse_required_extensions(&gltf)?;
    let Gltf { document, blob } = gltf;
    let document = Document::from_json(document.into_json()).map_err(malformed)?;
    check_counts(&document, limits)?;

    let buffers = buffers::read(&document, blob, limits, fetch)?;
    let mut warnings = Warnings::default();
    let meshes = mesh::read_all(&document, &buffers, limits, &mut warnings)?;
    let materials = material::read_all(&document, &mut warnings);
    let images = image::read_all(&document, &buffers)?;
    let (nodes, roots) = scene::read_nodes(&document, &mut warnings)?;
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
    for (what, size, cap) in [
        ("the primitive count", primitives, limits.primitives),
        ("the node count", document.nodes().len(), limits.nodes),
        ("the image count", document.images().len(), limits.images),
        (
            "the material count",
            document.materials().len(),
            limits.materials,
        ),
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
