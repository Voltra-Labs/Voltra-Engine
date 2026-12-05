//! A model read, parsed and turned into what the stores take — on the CPU,
//! needing no device — or refused whole with the reason.

use std::path::Path;

use fanalor_gltf::{ImageSource, Limits, Model, TextureRef};
use fanalor_render::render3d::{AlphaMode, MeshData3D, UvTransform, Vertex3D};

use super::beside;
use super::label::ModelLabel;
use crate::material::{MaterialFile, StandardFile};
use crate::path::AssetPath;

/// Everything a model gives the stores, checked: nothing in here can be
/// refused by a store, so installing it never leaves a model half there.
#[derive(Debug)]
pub(crate) struct Prepared {
    /// Each mesh's name and primitives: sub-asset path, triangles, and
    /// the material's sub-asset path (`None`: the default material).
    pub meshes: Vec<(Option<String>, Vec<PreparedPrimitive>)>,
    /// Each material's name, sub-asset path and file.
    pub materials: Vec<(Option<String>, AssetPath, MaterialFile)>,
    /// Each image: the path it is cached under, and — for one inside the
    /// model — its encoded bytes, decoded one at a time as it is installed
    /// so a model never holds every image's pixels at once. A file beside
    /// the model is loaded by `Textures` itself.
    pub images: Vec<(AssetPath, Option<Vec<u8>>)>,
    /// Files beside the model it read: its buffers, whatever their
    /// extension.
    pub dependencies: Vec<AssetPath>,
    /// The parsed model, its meshes emptied (they are in `meshes`).
    pub model: Model,
}

/// One primitive, ready for `Meshes`.
#[derive(Debug)]
pub(crate) struct PreparedPrimitive {
    pub path: AssetPath,
    pub data: MeshData3D,
    pub material: Option<AssetPath>,
}

/// Why a model was refused, and the files beside it it named before it
/// was: watched all the same, so the `.bin` that was missing reloads the
/// model when it appears.
#[derive(Debug)]
pub(crate) struct Refused {
    pub reason: String,
    pub dependencies: Vec<AssetPath>,
}

/// Reads the model at `path` under `root` through the asset funnel and
/// prepares it, or says why not.
///
/// The file and each buffer are read with their size checked first
/// ([`read_at_most`](crate::fs::read_at_most)): the file against
/// [`Limits::file_bytes`], a buffer against what is left of
/// [`Limits::buffer_bytes`].
pub(crate) fn prepare(root: &Path, path: &AssetPath, limits: &Limits) -> Result<Prepared, Refused> {
    let mut dependencies = Vec::new();
    let refused = |reason: String, dependencies: Vec<AssetPath>| Refused {
        reason,
        dependencies,
    };
    let full = root.join(path.as_str());
    let bytes = match crate::fs::read_at_most(&full, limits.file_bytes) {
        Ok(bytes) => bytes,
        Err(e) => return Err(refused(format!("cannot be read: {e}"), dependencies)),
    };
    let mut fetch = |uri: &str, allowed: usize| -> Result<Vec<u8>, String> {
        let beside = beside::resolve(path, uri)?;
        // Named before it is read, so a missing one is watched for.
        dependencies.push(beside.clone());
        crate::fs::read_at_most(&root.join(beside.as_str()), allowed)
            .map_err(|e| format!("cannot be read: {e}"))
    };
    let parsed = fanalor_gltf::parse(&bytes, limits, &mut fetch);
    drop(bytes);
    let mut model = match parsed {
        Ok(model) => model,
        Err(e) => return Err(refused(e.to_string(), dependencies)),
    };

    // Every image's path, a file's checked against the root, before
    // anything is stored; embedded bytes taken out of the model, not
    // copied.
    let mut images = Vec::with_capacity(model.images.len());
    for (index, image) in model.images.iter_mut().enumerate() {
        images.push(match &mut image.source {
            ImageSource::Embedded { bytes, .. } => (
                ModelLabel::Image(index).path(path),
                Some(std::mem::take(bytes)),
            ),
            ImageSource::Relative(uri) => match beside::resolve(path, uri) {
                Ok(at) => (at, None),
                Err(reason) => {
                    return Err(refused(
                        format!("image {index}'s URI {uri:?}: {reason}"),
                        dependencies,
                    ))
                }
            },
        });
    }
    let image_path = |texture: Option<TextureRef>| -> String {
        texture
            .and_then(|t| images.get(t.image))
            .map(|(at, _)| at.as_str().to_owned())
            .unwrap_or_default()
    };

    let materials = model
        .materials
        .iter()
        .enumerate()
        .map(|(index, m)| {
            let standard = StandardFile {
                base_color: m.base_color,
                base_color_texture: image_path(m.base_color_texture),
                metallic: m.metallic,
                roughness: m.roughness,
                metallic_roughness_texture: image_path(m.metallic_roughness_texture),
                normal_texture: image_path(m.normal_texture),
                normal_scale: m.normal_scale,
                occlusion_texture: image_path(m.occlusion_texture),
                occlusion_strength: m.occlusion_strength,
                emissive: m.emissive,
                emissive_texture: image_path(m.emissive_texture),
                emissive_strength: m.emissive_strength,
                alpha: match m.alpha {
                    fanalor_gltf::AlphaMode::Opaque => AlphaMode::Opaque,
                    fanalor_gltf::AlphaMode::Mask(cutoff) => AlphaMode::Mask(cutoff),
                    fanalor_gltf::AlphaMode::Blend => AlphaMode::Blend,
                },
                double_sided: m.double_sided,
                unlit: m.unlit,
                uv_transform: UvTransform {
                    offset: m.uv_transform.offset,
                    scale: m.uv_transform.scale,
                    rotation: m.uv_transform.rotation,
                },
            };
            (
                m.name.clone(),
                ModelLabel::Material(index).path(path),
                MaterialFile::surface(standard),
            )
        })
        .collect();

    let mut meshes = Vec::with_capacity(model.meshes.len());
    for (mesh_index, mesh) in std::mem::take(&mut model.meshes).into_iter().enumerate() {
        let mut primitives = Vec::with_capacity(mesh.primitives.len());
        for p in mesh.primitives {
            let label = ModelLabel::Primitive {
                mesh: mesh_index,
                primitive: p.index,
            };
            let data = MeshData3D {
                // Zipped, not indexed: arrays of unequal length cannot
                // panic here, and `check` refuses an index past the end.
                vertices: p
                    .positions
                    .iter()
                    .zip(&p.normals)
                    .zip(&p.uvs)
                    .zip(&p.tangents)
                    .map(|(((&position, &normal), &uv), &tangent)| Vertex3D {
                        position,
                        normal,
                        uv,
                        tangent,
                    })
                    .collect(),
                indices: p.indices,
            };
            if let Err(e) = data.check() {
                return Err(refused(
                    format!("{label} cannot be drawn: {e}"),
                    dependencies,
                ));
            }
            primitives.push(PreparedPrimitive {
                path: label.path(path),
                data,
                material: p.material.map(|m| ModelLabel::Material(m).path(path)),
            });
        }
        meshes.push((mesh.name, primitives));
    }

    Ok(Prepared {
        meshes,
        materials,
        images,
        dependencies,
        model,
    })
}
