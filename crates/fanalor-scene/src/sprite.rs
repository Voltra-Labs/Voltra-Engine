//! The sprite component: a coloured quad, sized by its entity's transform.

pub mod quad;
pub mod sheets;

use fanalor_assets::{AssetPath, Atlas, Atlases, Frame, Handle, Textures};
use fanalor_ecs::Entity;
use fanalor_render::Texture;

/// The 0.4 name, where 0.4 had it; see [`crate::renamed`].
#[allow(deprecated)]
pub use crate::renamed::Sprite;

/// A coloured quad. Its size comes from the entity's [`Transform2D`].
///
/// [`Transform2D`]: crate::transform::Transform2D
///
/// No longer `Copy`: `texture_handle` is an `Option<Handle<Texture>>`, and
/// while a `Handle` itself is `Copy`, wrapping every field of a type in a
/// blanket "and this stays `Copy`" invites forgetting that a handle addresses
/// a GPU resource, not a value to duplicate freely. `Clone` is enough for
/// every caller that used to rely on `Copy`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sprite2D {
    /// Multiplied with the bound texture. White leaves the texture as-is.
    pub color: [f32; 4],
    /// Draw order within the scene. Higher is drawn later, and therefore on
    /// top.
    ///
    /// A sorting key, **not** a coordinate — this is a 2D engine with no depth
    /// buffer, and nothing here corresponds to an axis. Named after Unity's
    /// `sortingOrder` rather than Godot's `z_index` for exactly that reason:
    /// when a real Z eventually exists, the name must still be free.
    ///
    /// An `i32` rather than an `f32` so ties are exact and never depend on a
    /// float's representation.
    ///
    /// Sprites sharing a `sort_order` draw in [`Entity`] index order, and an
    /// index is fixed for its entity's whole lifetime — but indices are
    /// recycled LIFO, so a sprite spawned after a despawn can inherit a low
    /// index and draw behind older sprites it was created after. `sort_order`
    /// is the control for when that matters; index order is only the tiebreak
    /// for when it does not.
    pub sort_order: i32,
    /// The named layer it draws on, before `sort_order` is consulted. See
    /// [`SortingLayers`](crate::sorting::SortingLayers).
    #[serde(
        default = "crate::sorting::default_layer",
        skip_serializing_if = "crate::sorting::is_default_layer"
    )]
    pub sorting_layer: String,
    /// The texture this sprite names, by path relative to the asset root.
    ///
    /// `None` draws with `color` alone, against the renderer's white bind
    /// group. Serialised: this is the only form a scene file can carry, since
    /// a path survives a reload and a GPU handle does not.
    #[serde(default)]
    pub texture: Option<AssetPath>,
    /// The GPU handle `texture` currently resolves to, if any.
    ///
    /// Never serialised — a handle addresses a slot in whichever `Textures`
    /// loaded this session, which means nothing across a save/load or even
    /// across two runs of the same process. Resolved fresh from `texture` on
    /// load, by [`set_texture`](Sprite2D::set_texture) or its world-wide caller.
    #[serde(skip)]
    pub texture_handle: Option<Handle<Texture>>,
    /// The slicing this sprite takes its frame from, by path.
    ///
    /// `None` draws the whole texture, which is what every sprite written
    /// before atlases existed does.
    #[serde(default)]
    pub atlas: Option<AssetPath>,
    /// The handle `atlas` currently resolves to, if any.
    ///
    /// Never serialised, for the same reason `texture_handle` is not: it
    /// addresses a slot in whichever store loaded this session.
    #[serde(skip)]
    pub atlas_handle: Option<Handle<Atlas>>,
    /// Which frame of the atlas to draw. Ignored without an atlas.
    ///
    /// An index past the last frame draws the placeholder rather than the
    /// nearest frame: clamping would hide an authoring mistake in the one
    /// place it would have been seen.
    #[serde(default)]
    pub frame: u32,
    /// A rectangle of the texture, in texels, for a sheet with no atlas file.
    ///
    /// Godot's `region_rect` and Bevy's `Sprite::rect`, and worth keeping
    /// beside the atlas: a UI element cut once out of a shared sheet does not
    /// need a file of its own. The atlas wins when both are set — a sprite
    /// that names one is asking for its frames.
    #[serde(default)]
    pub region: Option<Frame>,
    /// Mirrors the drawn image horizontally, without touching the transform.
    ///
    /// Explicit rather than a negative scale, which is how Unity, Godot and
    /// Bevy all spell it: scale is shared with the collider and the gizmo, and
    /// turning a character round must not resize its physics.
    #[serde(default)]
    pub flip_x: bool,
    /// Mirrors the drawn image vertically. See [`flip_x`](Self::flip_x).
    #[serde(default)]
    pub flip_y: bool,
    /// Texels per world unit.
    ///
    /// `None` keeps the original rule — the quad is one unit square and the
    /// transform's scale is its size — so every scene already on disk draws
    /// exactly as it did. `Some(ppu)` sizes the quad from the frame instead,
    /// which is what keeps the frames of a sheet with different-sized cells
    /// from stretching to a common square.
    #[serde(default)]
    pub pixels_per_unit: Option<f32>,
    /// A normal map over the same texels as `texture` — the same frame,
    /// region and flips — for lights with a
    /// [`height`](crate::PointLight2D::height) to shade it by. Unity's
    /// `_NormalMap` secondary texture, Godot's `CanvasTexture` normal.
    ///
    /// Tangent space in OpenGL's convention: red points along the image's
    /// right, green along its up, blue out of it. Read as data, never
    /// decoded from sRGB. `None` — the default, and not written — is a flat
    /// sprite that lights shade by distance alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_map: Option<AssetPath>,
    /// The handle `normal_map` currently resolves to, if any. Never
    /// serialised, as `texture_handle` is not.
    #[serde(skip)]
    pub normal_handle: Option<Handle<Texture>>,
    /// The light layers it is on — Godot's `light_mask`: a light lights it
    /// only if the light's [`layers`](crate::PointLight2D::layers) share a
    /// bit with these. The first layer — the default, and not written — is
    /// what every light lights unless told otherwise.
    #[serde(
        default = "crate::light::default_light_layers",
        skip_serializing_if = "crate::light::is_default_light_layers"
    )]
    pub light_layers: u32,
    /// The material it is drawn with, if not the plain sprite shader. Not
    /// written when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<crate::SpriteMaterial>,
}

impl Default for Sprite2D {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0, 1.0],
            sort_order: 0,
            sorting_layer: crate::sorting::default_layer(),
            texture: None,
            texture_handle: None,
            atlas: None,
            atlas_handle: None,
            frame: 0,
            region: None,
            flip_x: false,
            flip_y: false,
            pixels_per_unit: None,
            normal_map: None,
            normal_handle: None,
            light_layers: crate::light::default_light_layers(),
            material: None,
        }
    }
}

impl Sprite2D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Sprite2D";

    /// Half the width and height of the quad a sprite covers, before its
    /// transform is applied.
    ///
    /// Batching and picking must agree on this. If they ever disagree, a click
    /// lands somewhere other than the pixels it appears to land on, and nothing
    /// reports it.
    pub const HALF_EXTENT: f32 = 0.5;

    /// A sprite of flat `color`, RGBA.
    pub fn new(color: [f32; 4]) -> Self {
        Self {
            color,
            ..Default::default()
        }
    }

    /// Sets the draw order; see [`Self::sort_order`].
    pub fn with_sort_order(mut self, order: i32) -> Self {
        self.sort_order = order;
        self
    }

    /// Sets or clears the texture path and refreshes the runtime handle.
    ///
    /// `None` clears both fields so the renderer uses its white bind group.
    /// `Some(path)` stores the path and loads through `textures` (which may
    /// return the placeholder handle on failure).
    pub fn set_texture(
        &mut self,
        path: Option<AssetPath>,
        textures: &mut Textures,
        device: &fanalor_render::wgpu::Device,
        queue: &fanalor_render::wgpu::Queue,
    ) {
        match path {
            None => {
                self.texture = None;
                self.texture_handle = None;
            }
            Some(path) => {
                let handle = textures.load(device, queue, &path);
                self.texture = Some(path);
                self.texture_handle = Some(handle);
            }
        }
    }

    /// Sets or clears the normal map's path and refreshes its handle, as
    /// [`set_texture`](Self::set_texture) does for the colour. The same
    /// store: a normal map is a texture, bound through its linear view.
    pub fn set_normal_map(
        &mut self,
        path: Option<AssetPath>,
        textures: &mut Textures,
        device: &fanalor_render::wgpu::Device,
        queue: &fanalor_render::wgpu::Queue,
    ) {
        self.normal_handle = path.as_ref().map(|path| {
            let handle = textures.load(device, queue, path);
            if textures.is_broken(handle) {
                // The store's own warning speaks of the colour checker; a
                // normal map is not drawn as one.
                log::warn!(
                    "normal map {} did not load; the sprite is shaded flat until it does",
                    path.as_str()
                );
            }
            handle
        });
        self.normal_map = path;
    }

    /// Sets or clears the atlas path and refreshes the runtime handle.
    ///
    /// No device, unlike [`set_texture`](Self::set_texture): a slicing is
    /// arithmetic, and `Atlases` needs no GPU to read one.
    pub fn set_atlas(&mut self, path: Option<AssetPath>, atlases: &mut Atlases) {
        match path {
            None => {
                self.atlas = None;
                self.atlas_handle = None;
            }
            Some(path) => {
                let handle = atlases.load(&path);
                self.atlas = Some(path);
                self.atlas_handle = Some(handle);
            }
        }
    }
}

/// The ordering both drawing and picking use: `sort_order` first, then the
/// entity's index to break ties.
///
/// One function rather than two matching tuples. If batching and picking ever
/// disagreed, a click would select something other than the sprite whose pixels
/// are visible, and nothing would report it. Takes the order rather than a
/// [`Sprite2D`] because a tilemap layer sorts among sprites by the same key.
pub fn draw_key(entity: Entity, layer_rank: i32, sort_order: i32) -> (i32, i32, u32) {
    (layer_rank, sort_order, entity.index())
}

#[cfg(test)]
mod texture_tests;

#[cfg(test)]
mod atlas_tests;
