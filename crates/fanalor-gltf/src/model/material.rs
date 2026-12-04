//! A model's materials: glTF 2.0's metallic-roughness inputs, field for
//! field — the engine's standard surface block reads the same.

/// One glTF material. Colours are linear; texture references name an
/// image of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// Linear RGBA, multiplying the base colour texture.
    pub base_color: [f32; 4],
    /// Colour (sRGB) and alpha.
    pub base_color_texture: Option<TextureRef>,
    /// 0 a dielectric, 1 a metal.
    pub metallic: f32,
    /// Perceptual roughness.
    pub roughness: f32,
    /// Data: G roughness, B metallic.
    pub metallic_roughness_texture: Option<TextureRef>,
    /// Data: a tangent-space normal map.
    pub normal_texture: Option<TextureRef>,
    /// How far the normal map bends the normal.
    pub normal_scale: f32,
    /// Data: R the ambient occlusion.
    pub occlusion_texture: Option<TextureRef>,
    /// How much the occlusion texture darkens.
    pub occlusion_strength: f32,
    /// Linear RGB light given off.
    pub emissive: [f32; 3],
    /// Colour (sRGB).
    pub emissive_texture: Option<TextureRef>,
    /// `KHR_materials_emissive_strength`; 1 without it.
    pub emissive_strength: f32,
    /// How alpha is used.
    pub alpha: AlphaMode,
    /// Both faces drawn.
    pub double_sided: bool,
    /// `KHR_materials_unlit`.
    pub unlit: bool,
    /// `KHR_texture_transform`: one for the whole material, as the
    /// engine's standard surface has. Taken from the base colour texture,
    /// else the first texture that has one; a material whose textures
    /// differ is warned about.
    pub uv_transform: UvTransform,
}

impl Default for Material {
    /// glTF's default material: white, fully metallic and rough.
    fn default() -> Self {
        Self {
            name: None,
            base_color: [1.0; 4],
            base_color_texture: None,
            metallic: 1.0,
            roughness: 1.0,
            metallic_roughness_texture: None,
            normal_texture: None,
            normal_scale: 1.0,
            occlusion_texture: None,
            occlusion_strength: 1.0,
            emissive: [0.0; 3],
            emissive_texture: None,
            emissive_strength: 1.0,
            alpha: AlphaMode::Opaque,
            double_sided: false,
            unlit: false,
            uv_transform: UvTransform::IDENTITY,
        }
    }
}

/// A material's texture: which image, through `TEXCOORD_0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureRef {
    /// The image's index in [`Model::images`](crate::Model::images).
    pub image: usize,
}

/// How a material uses alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlphaMode {
    /// Ignored.
    Opaque,
    /// Cut out under the cutoff.
    Mask(f32),
    /// Blended over what is behind.
    Blend,
}

/// `KHR_texture_transform`: scaled, then rotated `rotation` radians, then
/// offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvTransform {
    /// Added last.
    pub offset: [f32; 2],
    /// Multiplies first.
    pub scale: [f32; 2],
    /// Radians.
    pub rotation: f32,
}

impl UvTransform {
    /// No change.
    pub const IDENTITY: Self = Self {
        offset: [0.0, 0.0],
        scale: [1.0, 1.0],
        rotation: 0.0,
    };
}
