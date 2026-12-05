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
    // `gltf` reads these two's transforms only as the raw extension.
    for (set, transform) in [
        normal
            .as_ref()
            .map(|n| (n.tex_coord(), n.extension_value(TRANSFORM))),
        occlusion
            .as_ref()
            .map(|o| (o.tex_coord(), o.extension_value(TRANSFORM))),
    ]
    .into_iter()
    .flatten()
    {
        let (set, transform) = raw_transform(set, transform);
        transforms.push(transform);
        if set != 0 {
            warnings.note(Ignored::TextureTexCoord);
        }
    }
    let uv_transform = transforms.first().copied().unwrap_or(UvTransform::IDENTITY);
    if transforms.iter().any(|t| *t != uv_transform) {
        warnings.note(Ignored::MixedUvTransforms);
    }
    let mut factors = Factors::default();
    let alpha = match material.alpha_mode() {
        gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
        gltf::material::AlphaMode::Mask => {
            AlphaMode::Mask(factors.unit(material.alpha_cutoff().unwrap_or(0.5), 0.5))
        }
        gltf::material::AlphaMode::Blend => AlphaMode::Blend,
    };
    let uv_transform = factors.transform(uv_transform);
    let base_color = pbr.base_color_factor().map(|c| factors.unit(c, 1.0));
    let metallic = factors.unit(pbr.metallic_factor(), 1.0);
    let roughness = factors.unit(pbr.roughness_factor(), 1.0);
    let normal_scale = factors.finite(normal.as_ref().map_or(1.0, |n| n.scale()), 1.0);
    let occlusion_strength = factors.unit(occlusion.as_ref().map_or(1.0, |o| o.strength()), 1.0);
    let emissive = material
        .emissive_factor()
        .map(|c| factors.positive(c, 0.0, 1.0));
    let emissive_strength =
        factors.positive(material.emissive_strength().unwrap_or(1.0), 1.0, f32::MAX);
    if factors.changed {
        warnings.note(Ignored::OutOfRangeFactors);
    }
    Material {
        name: material.name().map(str::to_owned),
        base_color,
        base_color_texture,
        metallic,
        roughness,
        metallic_roughness_texture,
        normal_texture: normal.as_ref().map(|n| TextureRef {
            image: n.texture().source().index(),
        }),
        normal_scale,
        occlusion_texture: occlusion.as_ref().map(|o| TextureRef {
            image: o.texture().source().index(),
        }),
        occlusion_strength,
        emissive,
        emissive_texture,
        emissive_strength,
        alpha,
        double_sided: material.double_sided(),
        unlit: material.unlit(),
        uv_transform,
    }
}

/// The extension a texture's UV transform is in.
const TRANSFORM: &str = "KHR_texture_transform";

/// A `KHR_texture_transform` read from its raw JSON — the UV set it moves
/// the texture to, and the transform — for the textures `gltf` gives no
/// typed accessor for. A field of the wrong type reads as its default.
fn raw_transform(set: u32, raw: Option<&gltf::json::Value>) -> (u32, UvTransform) {
    let Some(raw) = raw else {
        return (set, UvTransform::IDENTITY);
    };
    let pair = |key: &str, default: [f32; 2]| {
        raw.get(key)
            .and_then(|v| v.as_array())
            .and_then(|a| Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32]))
            .unwrap_or(default)
    };
    let set = raw
        .get("texCoord")
        .and_then(|v| v.as_u64())
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(set);
    (
        set,
        UvTransform {
            offset: pair("offset", [0.0, 0.0]),
            scale: pair("scale", [1.0, 1.0]),
            rotation: raw
                .get("rotation")
                .and_then(|v| v.as_f64())
                .map_or(0.0, |r| r as f32),
        },
    )
}

/// Material numbers brought into range, remembering whether any was out.
#[derive(Debug, Default)]
struct Factors {
    changed: bool,
}

impl Factors {
    /// `value` if finite, else `default`.
    fn finite(&mut self, value: f32, default: f32) -> f32 {
        if value.is_finite() {
            value
        } else {
            self.changed = true;
            default
        }
    }

    /// `value` in `0..=1`; `default` when not a number at all.
    fn unit(&mut self, value: f32, default: f32) -> f32 {
        self.positive(value, default, 1.0)
    }

    /// `value` in `0..=max`; `default` when not a number at all.
    fn positive(&mut self, value: f32, default: f32, max: f32) -> f32 {
        if value.is_nan() {
            self.changed = true;
            return default;
        }
        let clamped = value.clamp(0.0, max);
        if clamped != value {
            self.changed = true;
        }
        clamped
    }

    /// A UV transform whose parts are all finite: identity's part where
    /// one is not.
    fn transform(&mut self, t: UvTransform) -> UvTransform {
        UvTransform {
            offset: t.offset.map(|o| self.finite(o, 0.0)),
            scale: t.scale.map(|s| self.finite(s, 1.0)),
            rotation: self.finite(t.rotation, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factors_out_of_range_are_clamped_and_noted() {
        let mut factors = Factors::default();
        assert_eq!(factors.unit(0.25, 1.0), 0.25);
        assert!(!factors.changed);
        assert_eq!(factors.unit(f32::INFINITY, 1.0), 1.0);
        assert!(factors.changed);
        let mut factors = Factors::default();
        assert_eq!(factors.unit(f32::NAN, 0.5), 0.5);
        assert_eq!(factors.positive(-3.0, 0.0, f32::MAX), 0.0);
        assert_eq!(factors.finite(f32::NEG_INFINITY, 1.0), 1.0);
        assert!(factors.changed);
    }

    #[test]
    fn a_raw_transform_reads_its_fields_and_defaults_the_rest() {
        let raw: gltf::json::Value = gltf::json::deserialize::from_str(
            r#"{"offset": [0.5, 0.25], "rotation": 1.5, "texCoord": 1}"#,
        )
        .expect("JSON");
        let (set, t) = raw_transform(0, Some(&raw));
        assert_eq!(set, 1);
        assert_eq!(t.offset, [0.5, 0.25]);
        assert_eq!(t.scale, [1.0, 1.0]);
        assert_eq!(t.rotation, 1.5);
        assert_eq!(raw_transform(0, None), (0, UvTransform::IDENTITY));
    }
}
