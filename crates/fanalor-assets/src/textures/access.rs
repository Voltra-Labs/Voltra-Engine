//! Reading what [`Textures`] holds: bind groups, textures, the
//! placeholder and the loaded set.

use std::path::Path;

use fanalor_render::wgpu::BindGroup;
use fanalor_render::Texture;

use super::Textures;
use crate::handle::Handle;
use crate::path::AssetPath;

impl Textures {
    /// The handle `path` is cached to, if it has ever been loaded.
    ///
    /// Distinct from [`Self::load`], which loads on a miss. This asks whether
    /// the cache already knows the path, which is the question hot reload has.
    pub fn by_path_handle(&self, path: &AssetPath) -> Option<Handle<Texture>> {
        self.by_path.get(path).copied()
    }

    /// The bind group `handle`'s texture and sampler were bound into.
    ///
    /// Every handle this type hands out has one: the placeholder gets its
    /// group at construction, and `load` creates one for every texture it
    /// inserts. Only a handle forged from a different store can reach the
    /// `expect`.
    pub fn bind_group(&self, handle: Handle<Texture>) -> &BindGroup {
        self.bind_groups
            .get(&handle)
            .expect("Textures inserts a bind group with every texture")
    }

    /// The bind group of `handle`'s texture seen through its linear view:
    /// for a texture used as data (a normal map), whose bytes must arrive as
    /// written. Every handle that has a [`bind_group`](Self::bind_group) has
    /// one of these too.
    pub fn raw_bind_group(&self, handle: Handle<Texture>) -> &BindGroup {
        self.raw_bind_groups
            .get(&handle)
            .expect("Textures inserts a raw bind group with every texture")
    }

    /// The texture `handle` names.
    ///
    /// Every handle this type hands out is valid: the placeholder is inserted
    /// at construction and nothing here ever removes from the store. Only a
    /// handle forged from a different store can reach the `expect`.
    pub fn get(&self, handle: Handle<Texture>) -> &Texture {
        self.try_get(handle)
            .expect("Textures never removes, so every handle it issued resolves")
    }

    /// The texture `handle` names, or `None` for a handle this store never
    /// issued.
    ///
    /// [`get`](Self::get)'s answer without the invariant, for a caller that
    /// holds a handle it did not obtain from this store — two stores in one
    /// process is a question, not a crash.
    pub fn try_get(&self, handle: Handle<Texture>) -> Option<&Texture> {
        self.store.get(handle)
    }

    /// The checker drawn in place of a texture that would not load.
    pub fn placeholder(&self) -> Handle<Texture> {
        self.placeholder
    }

    /// The directory every [`AssetPath`] is resolved against.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every handle a path currently resolves to, in no particular order.
    ///
    /// For a caller mirroring the store somewhere else — the editor's egui
    /// thumbnails — this is the set to mirror. A path whose file would not load
    /// resolves to the placeholder, so the same handle can appear twice; a
    /// caller keyed by handle collapses those, which is correct, because they
    /// really are one texture.
    pub fn loaded(&self) -> impl Iterator<Item = Handle<Texture>> + '_ {
        self.by_path.values().copied()
    }

    /// How many textures are stored, the placeholder included.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// Whether no texture is stored.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }
}
