//! Pixels that do not come from their path's own file: an image inside a
//! model, cached under its sub-asset path.

use fanalor_render::texture::DecodedImage;
use fanalor_render::wgpu::{Device, Queue};
use fanalor_render::Texture;

use super::Textures;
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

impl Textures {
    /// Caches `image` under `path` — an image a model holds, named by its
    /// sub-asset path (`models/crate.glb#Image0`) — and returns its handle,
    /// as [`load`](Self::load) would for a file: once per path, a
    /// failure drawn as the checker under a handle of its own.
    ///
    /// A path already cached keeps its handle and takes the new pixels
    /// (a model's re-import), or, when they fail, keeps the old ones and
    /// warns — the rule [`reload`](Self::reload) follows.
    pub fn provide(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        image: Result<DecodedImage, AssetError>,
    ) -> Handle<Texture> {
        let texture: Result<Texture, AssetError> =
            image.and_then(|image| self.upload(device, queue, path, &image));
        let Some(&handle) = self.by_path.get(path) else {
            return self.admit(device, queue, path, texture);
        };
        match texture {
            Ok(texture) => self.swap(device, handle, texture),
            Err(e) => log::warn!("{e}; keeping the previously loaded texture"),
        }
        handle
    }
}
