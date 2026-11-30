//! The shadow map: a `Depth32Float` 2D array, one layer per cascade.

/// The shadow map's format: a 32-bit float, core on every backend, WebGL2
/// included, and comparable through a sampler everywhere.
pub const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// What a cascade's layer is cleared to: the far face. **Standard depth**,
/// not the main pass's reversed Z: a cascade is orthographic, its depth
/// linear, so reversed Z's evening out of a perspective's precision buys
/// nothing, and 0 at the light lets a caster in front of the box be
/// flattened onto it by `max(z, 0)`.
pub const SHADOW_CLEAR: f32 = 1.0;

/// The shadow pass's depth test: nearer the light wins.
pub const SHADOW_DEPTH_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::LessEqual;

/// What the lit shader's comparison asks: lit where the receiver is no
/// farther from the light than what the map holds.
pub const SHADOW_SAMPLE_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::LessEqual;

/// The fewest layers a map is made with: GL makes a texture of one layer a
/// plain 2D texture, which cannot be viewed as the array the shader
/// declares (`wgpu-hal`'s GLES `get_info_from_desc`), so one cascade still
/// gets two layers.
const MIN_LAYERS: u32 = 2;

/// A `resolution`² `Depth32Float` array: drawn a layer at a time by the
/// shadow pass, sampled whole by the lit shader.
#[derive(Debug)]
pub struct ShadowMap3D {
    texture: wgpu::Texture,
    array: wgpu::TextureView,
    layers: Vec<wgpu::TextureView>,
    resolution: u32,
}

impl ShadowMap3D {
    /// A map of `resolution`² texels a layer (at least 1) and room for
    /// `cascades` layers (at least two: see `MIN_LAYERS`).
    pub fn new(device: &wgpu::Device, resolution: u32, cascades: u32) -> Self {
        let resolution = resolution.max(1);
        let count = cascades.max(MIN_LAYERS);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow-map-3d"),
            size: wgpu::Extent3d {
                width: resolution,
                height: resolution,
                depth_or_array_layers: count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let array = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("shadow-map-3d"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let layers = (0..count)
            .map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("shadow-cascade-3d"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Self {
            texture,
            array,
            layers,
            resolution,
        }
    }

    /// The comparison sampler the lit shader reads a map through:
    /// [`SHADOW_SAMPLE_COMPARE`], filtered linearly — four texels' answers
    /// blended, which the shader's taps add up to PCF — and clamped, so a
    /// tap past the edge reads the edge.
    pub fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow-3d"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            compare: Some(SHADOW_SAMPLE_COMPARE),
            ..Default::default()
        })
    }

    /// The whole array, as the lit shader binds it.
    pub fn array(&self) -> &wgpu::TextureView {
        &self.array
    }

    /// Layer `cascade`, as the shadow pass draws it; `None` past the last.
    pub fn layer(&self, cascade: usize) -> Option<&wgpu::TextureView> {
        self.layers.get(cascade)
    }

    /// How many layers it holds.
    pub fn layers(&self) -> usize {
        self.layers.len()
    }

    /// Its side, in texels.
    pub fn resolution(&self) -> u32 {
        self.resolution
    }

    /// The texture: for a test or a debug view reading a layer back.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}
