//! A model read, parsed and turned into what the stores take — on the CPU,
//! needing no device — or refused whole with the reason.

use std::path::Path;

use fanalor_gltf::{ImageSource, Limits, Model, TextureRef};
use fanalor_render::render3d::{AlphaMode, MeshData3D, UvTransform, Vertex3D};
use fanalor_render::texture::{decode_image, DecodedImage};

use super::beside;
use super::label::ModelLabel;
use crate::error::AssetError;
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
    /// model — its decoded pixels or why not. A file beside the model is
    /// loaded by `Textures` itself.
    pub images: Vec<(AssetPath, Option<Result<DecodedImage, AssetError>>)>,
    /// Files beside the model it read: its `.bin` buffers.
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

/// Reads the model at `path` under `root` through the asset funnel and
/// prepares it, or says why not.
pub(crate) fn prepare(root: &Path, path: &AssetPath, limits: &Limits) -> Result<Prepared, String> {
    let full = root.join(path.as_str());
    let bytes = crate::fs::read(&full).map_err(|e| format!("cannot be read: {e}"))?;
    let mut dependencies = Vec::new();
    let mut fetch = |uri: &str| -> Result<Vec<u8>, String> {
        let beside = beside::resolve(path, uri)?;
        let bytes = crate::fs::read(&root.join(beside.as_str()))
            .map_err(|e| format!("cannot be read: {e}"))?;
        dependencies.push(beside);
        Ok(bytes)
    };
    let mut model = fanalor_gltf::parse(&bytes, limits, &mut fetch).map_err(|e| e.to_string())?;

    // Every image's path, a file's checked against the root, before
    // anything is decoded or stored.
    let mut images = Vec::with_capacity(model.images.len());
    for (index, image) in model.images.iter().enumerate() {
        images.push(match &image.source {
            ImageSource::Embedded { bytes, .. } => {
                let at = ModelLabel::Image(index).path(path);
                let decoded = decode_image(bytes).map_err(|source| AssetError::Decode {
                    path: root.join(at.as_str()),
                    source,
                });
                (at, Some(decoded))
            }
            ImageSource::Relative(uri) => {
                let at = beside::resolve(path, uri)
                    .map_err(|reason| format!("image {index}'s URI {uri:?}: {reason}"))?;
                (at, None)
            }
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
            data.check()
                .map_err(|e| format!("{label} cannot be drawn: {e}"))?;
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
