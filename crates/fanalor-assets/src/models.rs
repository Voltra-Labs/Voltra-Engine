//! glTF models, keyed by the path a scene names them with: each file's
//! meshes put into [`Meshes`](crate::Meshes), its materials into [`Materials`](crate::Materials) as surface
//! materials, its images into [`Textures`](crate::Textures) — every part under its
//! sub-asset path (`models/crate.glb#Mesh0/Primitive0`).
//!
//! Here rather than in `fanalor-gltf` because this is the layer that owns
//! the asset root, the funnel every byte is read through (the disk, or the
//! web build's pack) and the three stores; `fanalor-gltf` parses bytes it
//! is handed and knows none of them.

mod asset;
mod beside;
mod import;
mod install;
mod label;
mod outline;
mod prepare;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use fanalor_gltf::Limits;

pub use asset::{ModelAsset, ModelMaterial, ModelMesh, ModelPrimitive, ModelSinks};
pub use import::{ModelColliders, ModelImport, MAX_IMPORT_BYTES};
pub use label::ModelLabel;
pub use outline::read_outline;

use crate::handle::Handle;
use crate::path::AssetPath;
use crate::store::Assets;
use prepare::{prepare, Refused};

/// Loads models from an asset root and hands out a stable handle per
/// file, as [`Textures`](crate::Textures) does: once per path, reloaded in place.
///
/// Infallible: a file that is refused is still a handle, whose
/// [`ModelAsset::error`] says why, logged once; its primitives are
/// provided by nobody, so an instance naming one draws the magenta cube.
#[derive(Debug)]
pub struct Models {
    root: PathBuf,
    limits: Limits,
    store: Assets<ModelAsset>,
    by_path: HashMap<AssetPath, Handle<ModelAsset>>,
    /// The files beside each model it named — its buffers, read or
    /// missing, whatever their extension — so writing one reloads it.
    dependencies: HashMap<AssetPath, Vec<AssetPath>>,
    /// Dependencies named for the first time since the last
    /// [`take_new_dependencies`](Self::take_new_dependencies): what a
    /// watcher must be told to pass on.
    new_dependencies: Vec<AssetPath>,
    /// Each model's warnings already said: a reload says only new ones.
    warned: HashMap<AssetPath, HashSet<String>>,
}

impl Models {
    /// An empty set that resolves paths against `root`, held to
    /// [`Limits::DEFAULT`].
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            limits: Limits::DEFAULT,
            store: Assets::new(),
            by_path: HashMap::new(),
            dependencies: HashMap::new(),
            new_dependencies: Vec::new(),
            warned: HashMap::new(),
        }
    }

    /// Holds every model loaded from now on to `limits`.
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The handle for the model at `path`, reading it and filling the
    /// stores the first time.
    pub fn load(&mut self, path: &AssetPath, sinks: &mut ModelSinks<'_>) -> Handle<ModelAsset> {
        if let Some(&handle) = self.by_path.get(path) {
            return handle;
        }
        let asset = match prepare(&self.root, path, &self.limits) {
            Ok(prepared) => self.install(path, prepared, None, sinks),
            Err(Refused {
                reason,
                dependencies,
            }) => {
                log::warn!(
                    "model {} is refused: {reason}; its meshes draw as magenta cubes",
                    path.as_str()
                );
                self.record_dependencies(path, dependencies, false);
                ModelAsset {
                    error: Some(reason),
                    ..ModelAsset::default()
                }
            }
        };
        let handle = self.store.insert(asset);
        self.by_path.insert(path.clone(), handle);
        handle
    }

    /// Loads the model a sub-asset path is part of — `models/crate.glb`
    /// for `models/crate.glb#Mesh0/Primitive0` — so the part is in its
    /// store. `None` when `path` names no model's part.
    pub fn load_part(
        &mut self,
        path: &AssetPath,
        sinks: &mut ModelSinks<'_>,
    ) -> Option<Handle<ModelAsset>> {
        let (file, _) = ModelLabel::split(path)?;
        Some(self.load(&file, sinks))
    }

    /// Reads every loaded model that `path` is — or whose buffer `path`
    /// is — again, swapping the new parts in under the handles the old
    /// ones had. Answers the models `path` belongs to (none: it is no
    /// model's), refused re-imports included; their
    /// [`images`](ModelAsset::images) are the textures that may have new
    /// pixels.
    ///
    /// A re-import that is refused keeps everything as it was and warns,
    /// as a texture's failed reload keeps its pixels. A primitive the file
    /// no longer has is taken out of [`Meshes`](crate::Meshes) (its instances draw the
    /// magenta cube); a material it no longer has stays as it was.
    pub fn reload(
        &mut self,
        path: &AssetPath,
        sinks: &mut ModelSinks<'_>,
    ) -> Vec<Handle<ModelAsset>> {
        let affected: Vec<(AssetPath, Handle<ModelAsset>)> = self
            .by_path
            .iter()
            .filter(|(model, _)| {
                *model == path
                    || self
                        .dependencies
                        .get(*model)
                        .is_some_and(|files| files.contains(path))
            })
            .map(|(model, handle)| (model.clone(), *handle))
            .collect();
        for (model, handle) in &affected {
            let prepared = match prepare(&self.root, model, &self.limits) {
                Ok(prepared) => prepared,
                Err(Refused {
                    reason,
                    dependencies,
                }) => {
                    log::warn!(
                        "model {} is refused: {reason}; keeping what was loaded",
                        model.as_str()
                    );
                    // Kept as they were, and the newly named added: the
                    // file whose absence refused it reloads it on arrival.
                    self.record_dependencies(model, dependencies, true);
                    continue;
                }
            };
            let previous = self.store.get_mut(*handle).map(std::mem::take);
            let asset = self.install(model, prepared, previous.as_ref(), sinks);
            if let Some(slot) = self.store.get_mut(*handle) {
                *slot = asset;
            }
            log::info!("reloaded {}", model.as_str());
        }
        affected.into_iter().map(|(_, handle)| handle).collect()
    }

    /// The files beside a model it named, from a load (`keep` false: they
    /// replace the old list) or a refused re-import (`keep`: added to it).
    fn record_dependencies(&mut self, model: &AssetPath, named: Vec<AssetPath>, keep: bool) {
        let list = self.dependencies.entry(model.clone()).or_default();
        if !keep {
            list.clear();
        }
        for file in named {
            if !list.contains(&file) {
                list.push(file.clone());
            }
            if !self.new_dependencies.contains(&file) {
                self.new_dependencies.push(file);
            }
        }
    }

    /// The dependencies named since the last call: files a watcher filtering
    /// by extension would drop (`crate.buffer`, `data`), which it must pass
    /// on so writing one reloads its model. Each is answered once per
    /// model load that names it; telling a watcher twice is harmless.
    pub fn take_new_dependencies(&mut self) -> Vec<AssetPath> {
        std::mem::take(&mut self.new_dependencies)
    }

    /// Lets go of the model loaded from `path`: its primitives are taken
    /// out of [`Meshes`](crate::Meshes) — their triangles are what a model
    /// holds most of — and the next [`load`](Self::load) of it reads the
    /// file again. Its materials and images stay in their stores, as any
    /// texture a scene stops naming does. Whether one was loaded.
    ///
    /// For a scene change: a model no instance names any more (see
    /// `fanalor-core`'s `world3d/models.rs`).
    pub fn unload(&mut self, path: &AssetPath, meshes: &mut crate::Meshes) -> bool {
        let Some(handle) = self.by_path.remove(path) else {
            return false;
        };
        if let Some(asset) = self.store.remove(handle) {
            for primitive in asset.meshes.iter().flat_map(|m| &m.primitives) {
                meshes.remove_file(&primitive.path);
            }
        }
        self.dependencies.remove(path);
        self.warned.remove(path);
        true
    }

    /// The files beside the model loaded from `path` that it named — its
    /// buffers, read or missing — or none when it is not loaded.
    pub fn dependencies_of(&self, path: &AssetPath) -> &[AssetPath] {
        self.dependencies.get(path).map_or(&[], Vec::as_slice)
    }

    /// The path of every model loaded, refused ones included.
    pub fn paths(&self) -> impl Iterator<Item = &AssetPath> {
        self.by_path.keys()
    }

    /// The model `handle` addresses, if it is current.
    pub fn get(&self, handle: Handle<ModelAsset>) -> Option<&ModelAsset> {
        self.store.get(handle)
    }

    /// The handle of the model loaded from `path`, if there is one.
    pub fn by_path_handle(&self, path: &AssetPath) -> Option<Handle<ModelAsset>> {
        self.by_path.get(path).copied()
    }

    /// The directory every asset path is resolved against.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// How many models are stored, refused ones included.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// Whether no model is stored.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }
}
