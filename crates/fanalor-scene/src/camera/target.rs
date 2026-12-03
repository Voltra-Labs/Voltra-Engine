//! A camera drawing into a render texture instead of the screen.

use fanalor_assets::{AssetPath, Handle};
use fanalor_render::Texture;

/// Makes this entity's [`Camera2D`](super::Camera2D) draw into a render texture
/// — a `.rendertexture.ron` — instead of the screen: a minimap, a security
/// monitor, a mirror. A sprite or a UI image naming the same file as its
/// texture shows what it sees, the same frame.
///
/// Unity's `Camera.targetTexture`, Godot's camera inside a `SubViewport`.
/// A separate component, not a field of the camera, because a path is not
/// `Copy` and the camera is read by value everywhere.
///
/// What the texture shows is drawn before the screen's cameras; a sprite
/// showing it is left out of its own camera's picture, since sampling a
/// texture while drawing into it is not allowed.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CameraTarget {
    /// The render texture the camera draws into, by path.
    pub texture: AssetPath,
    /// What `texture` resolves to in this session's textures. Never
    /// written.
    #[serde(skip)]
    pub handle: Option<Handle<Texture>>,
}

impl Default for CameraTarget {
    /// A template to fill in: the file it names is the one to make.
    fn default() -> Self {
        Self::new(AssetPath::new("textures/view.rendertexture.ron").expect("a valid literal path"))
    }
}

impl CameraTarget {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "CameraTarget";

    /// A target drawing into `texture`, not yet resolved.
    pub fn new(texture: AssetPath) -> Self {
        Self {
            texture,
            handle: None,
        }
    }
}

/// Resolves every camera's render texture in `world`: what a draw needs
/// before it can tell which cameras draw into what.
pub fn resolve_world(
    world: &mut fanalor_ecs::World,
    textures: &mut fanalor_assets::Textures,
    device: &fanalor_render::wgpu::Device,
    queue: &fanalor_render::wgpu::Queue,
) {
    for (_, target) in world.query_mut::<CameraTarget>() {
        target.handle = Some(textures.load(device, queue, &target.texture));
    }
}
