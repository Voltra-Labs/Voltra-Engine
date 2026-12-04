//! A model's materials, read as the standard surface's inputs.

use gltf::Document;

use crate::model::{AlphaMode, Material, TextureRef, UvTransform};
use crate::warnings::{Ignored, Warnings};

pub(super) fn read_all(document: &Document, warnings: &mut Warnings) -> Vec<Material> {
    document
        .materials()
        .map(|material| read(&material, warnings))
        .collect()
}

fn read(material: &gltf::Material<'_>, warnings: &mut Warnings) -> Material {
    let pbr = material.pbr_metallic_roughness();
    // Each texture's UV set and transform, in the order the transform is
    // taken from: base colour first.
    let mut transforms: Vec<UvTransform> = Vec::new();
    let mut info = |info: Option<gltf::texture::Info<'_>>| {
        let info = info?;
        let mut set = info.tex_coord();
        if let Some(transform) = info.texture_transform() {
            if let Some(over) = transform.tex_coord() {
                set = over;
            }
            transforms.push(UvTransform {
                offset: transform.offset(),
                scale: transform.scale(),
                rotation: transform.rotation(),
            });
        } else {
            transforms.push(UvTransform::IDENTITY);
        }
        if set != 0 {
            warnings.note(Ignored::TextureTexCoord);
        }
        Some(TextureRef {
            image: info.texture().source().index(),
        })
    };
    let base_color_texture = info(pbr.base_color_texture());
    let metallic_roughness_texture = info(pbr.metallic_roughness_texture());
    let emissive_texture = info(material.emissive_texture());

    let normal = material.normal_texture();
    let occlusion = material.occlusion_texture();
    for set in [
        normal.as_ref().map(|n| n.tex_coord()),
        occlusion.as_ref().map(|o| o.tex_coord()),
    ]
    .into_iter()
    .flatten()
    {
        if set != 0 {
            warnings.note(Ignored::TextureTexCoord);
        }
    }
    let uv_transform = transforms.first().copied().unwrap_or(UvTransform::IDENTITY);
    if transforms.iter().any(|t| *t != uv_transform) {
        warnings.note(Ignored::MixedUvTransforms);
    }
    let alpha = match material.alpha_mode() {
        gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
        gltf::material::AlphaMode::Mask => AlphaMode::Mask(material.alpha_cutoff().unwrap_or(0.5)),
        gltf::material::AlphaMode::Blend => AlphaMode::Blend,
    };
    Material {
        name: material.name().map(str::to_owned),
        base_color: pbr.base_color_factor(),
        base_color_texture,
        metallic: pbr.metallic_factor(),
        roughness: pbr.roughness_factor(),
        metallic_roughness_texture,
        normal_texture: normal.as_ref().map(|n| TextureRef {
            image: n.texture().source().index(),
        }),
        normal_scale: normal.as_ref().map_or(1.0, |n| n.scale()),
        occlusion_texture: occlusion.as_ref().map(|o| TextureRef {
            image: o.texture().source().index(),
        }),
        occlusion_strength: occlusion.as_ref().map_or(1.0, |o| o.strength()),
        emissive: material.emissive_factor(),
        emissive_texture,
        emissive_strength: material.emissive_strength().unwrap_or(1.0),
        alpha,
        double_sided: material.double_sided(),
        unlit: material.unlit(),
        uv_transform,
    }
}
