//! Panorama skies, keyed by the path an environment names them with:
//! Radiance `.hdr` files decoded on the CPU, under stable handles a hot
//! reload swaps the pixels behind.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use fanalor_render::render3d::Panorama;

use crate::handle::Handle;
use crate::path::AssetPath;
use crate::store::Assets;

/// Loads panoramas from an asset root — through [`fs`](crate::fs), so a
/// web build reads them from its asset pack — and hands out a handle per
/// path that never changes: a reload swaps what is behind it and bumps
/// its [`revision`](Self::revision), which is what a GPU copy made from
/// it watches.
///
/// **Infallible, as [`Textures`](crate::Textures) is**: a path that will
/// not load — missing, not a Radiance file, larger than
/// [`Panorama::MAX_WIDTH`] × [`Panorama::MAX_HEIGHT`] — still gets a
/// handle, holding the reason ([`get`](Self::get)), said once when it
/// is first asked for. A sky falls back to the daylight gradient for it
/// (the frame's decision); a reload that reads it repairs it.
///
/// A panorama wider or taller than the device's
/// `max_texture_dimension_2d` ([`set_limit`](Self::set_limit); 2048 is
/// all WebGL2 promises) is halved to fit as it loads, so no more than the
/// GPU can take is ever kept.
#[derive(Debug)]
pub struct Panoramas {
    root: PathBuf,
    limit: u32,
    store: Assets<Panorama>,
    by_path: HashMap<AssetPath, Handle<Panorama>>,
    /// Why each handle holding a stand-in would not load.
    broken: HashMap<Handle<Panorama>, String>,
    /// How many times each handle's pixels were swapped by a reload.
    revisions: HashMap<Handle<Panorama>, u64>,
}

impl Panoramas {
    /// An empty store rooted at `root`, keeping panoramas within `limit`
    /// texels a side.
    pub fn new(root: impl Into<PathBuf>, limit: u32) -> Self {
        Self {
            root: root.into(),
            limit: limit.max(1),
            store: Assets::new(),
            by_path: HashMap::new(),
            broken: HashMap::new(),
            revisions: HashMap::new(),
        }
    }

    /// Keeps panoramas loaded from now on within `limit` texels a side:
    /// the device's `max_texture_dimension_2d`.
    pub fn set_limit(&mut self, limit: u32) {
        self.limit = limit.max(1);
    }

    /// The most texels a side a panorama is kept at.
    pub fn limit(&self) -> u32 {
        self.limit
    }

    /// The directory every path is resolved against.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The handle for `path`, read and decoded if this is the first time
    /// it is asked for. A file that will not load is said once, here, and
    /// its handle holds the reason.
    pub fn load(&mut self, path: &AssetPath) -> Handle<Panorama> {
        if let Some(handle) = self.by_path.get(path) {
            return *handle;
        }
        let handle = match self.read(path) {
            Ok(panorama) => self.store.insert(panorama),
            Err(why) => {
                log::warn!("{why}; the sky is drawn as the daylight gradient instead");
                let handle = self.store.insert(stand_in());
                self.broken.insert(handle, why);
                handle
            }
        };
        self.by_path.insert(path.clone(), handle);
        handle
    }

    /// What `handle` holds: the panorama, or why its file would not load.
    /// A handle this store never issued reads as an error too.
    pub fn get(&self, handle: Handle<Panorama>) -> Result<&Panorama, &str> {
        if let Some(why) = self.broken.get(&handle) {
            return Err(why);
        }
        self.store
            .get(handle)
            .ok_or("a panorama handle from another store")
    }

    /// How many times a reload has swapped `handle`'s pixels: what a copy
    /// made from them compares to see that it is stale.
    pub fn revision(&self, handle: Handle<Panorama>) -> u64 {
        self.revisions.get(&handle).copied().unwrap_or(0)
    }

    /// The handle `path` is cached to, if it has been asked for.
    pub fn by_path_handle(&self, path: &AssetPath) -> Option<Handle<Panorama>> {
        self.by_path.get(path).copied()
    }

    /// Reads `path` again and swaps the new panorama in under the handle
    /// it has; whether anything changed. A path never asked for is
    /// ignored (the watch sees the whole root). A read that fails keeps
    /// the panorama that was there — an editor's save can leave a file
    /// truncated for a moment — or, if there was none, the new reason.
    pub fn reload(&mut self, path: &AssetPath) -> bool {
        let Some(&handle) = self.by_path.get(path) else {
            return false;
        };
        match self.read(path) {
            Ok(panorama) => {
                let Some(slot) = self.store.get_mut(handle) else {
                    return false;
                };
                *slot = panorama;
                self.broken.remove(&handle);
                *self.revisions.entry(handle).or_insert(0) += 1;
                log::info!("reloaded {}", path.as_str());
                true
            }
            Err(why) if self.broken.contains_key(&handle) => {
                log::warn!("{why}; the sky is still drawn as the daylight gradient");
                self.broken.insert(handle, why);
                false
            }
            Err(why) => {
                log::warn!("{why}; keeping the panorama loaded before");
                false
            }
        }
    }

    /// Reads, decodes and fits one file, or says why it cannot.
    fn read(&self, path: &AssetPath) -> Result<Panorama, String> {
        let full = self.root.join(path.as_str());
        let bytes = crate::fs::read(&full)
            .map_err(|e| format!("the panorama {} could not be read: {e}", full.display()))?;
        let panorama = Panorama::decode_hdr(&bytes)
            .map_err(|e| format!("the panorama {}: {e}", full.display()))?;
        let (width, height) = (panorama.width(), panorama.height());
        let fitted = panorama.fit_within(self.limit);
        if (fitted.width(), fitted.height()) != (width, height) {
            log::info!(
                "the panorama {} is {width} × {height}, past this device's {}² texture limit: \
                 halved to {} × {}",
                path.as_str(),
                self.limit,
                fitted.width(),
                fitted.height()
            );
        }
        Ok(fitted)
    }
}

/// What a broken handle holds in the store: one black texel, never drawn
/// (its reason is [`Panoramas::get`]'s answer).
fn stand_in() -> Panorama {
    Panorama::uniform([0.0; 3], 1, 1).expect("one texel")
}

#[cfg(test)]
mod tests;
