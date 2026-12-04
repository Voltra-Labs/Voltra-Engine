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
mod label;
mod prepare;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use fanalor_gltf::Limits;

pub use asset::{ModelAsset, ModelMaterial, ModelMesh, ModelPrimitive, ModelSinks};
pub use label::ModelLabel;

use crate::handle::Handle;
use crate::path::AssetPath;
use crate::store::Assets;
use prepare::{prepare, Prepared};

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
    /// The `.bin` files each model read, so writing one reloads it.
    dependencies: HashMap<AssetPath, Vec<AssetPath>>,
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
            Err(error) => {
                log::warn!(
                    "model {} is refused: {error}; its meshes draw as magenta cubes",
                    path.as_str()
                );
                ModelAsset {
                    error: Some(error),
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
    /// ones had. Answers whether one was.
    ///
    /// A re-import that is refused keeps everything as it was and warns,
    /// as a texture's failed reload keeps its pixels. A primitive the file
    /// no longer has is taken out of [`Meshes`](crate::Meshes) (its instances draw the
    /// magenta cube); a material it no longer has stays as it was.
    pub fn reload(&mut self, path: &AssetPath, sinks: &mut ModelSinks<'_>) -> bool {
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
                Err(error) => {
                    log::warn!(
                        "model {} is refused: {error}; keeping what was loaded",
                        model.as_str()
                    );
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
        !affected.is_empty()
    }

    /// Puts `prepared`'s parts into the stores — under the handles a
    /// `previous` load of the same file gave them — and answers the asset.
    fn install(
        &mut self,
        path: &AssetPath,
        prepared: Prepared,
        previous: Option<&ModelAsset>,
        sinks: &mut ModelSinks<'_>,
    ) -> ModelAsset {
        let Prepared {
            meshes,
            materials,
            images,
            dependencies,
            model,
        } = prepared;
        let said = self.warned.entry(path.clone()).or_default();
        for warning in &model.warnings {
            if said.insert(warning.clone()) {
                log::warn!("model {}: {warning}", path.as_str());
            }
        }
        self.dependencies.insert(path.clone(), dependencies);

        let images = images
            .into_iter()
            .map(|(at, decoded)| match decoded {
                Some(decoded) => sinks
                    .textures
                    .provide(sinks.device, sinks.queue, &at, decoded),
                None => sinks.textures.load(sinks.device, sinks.queue, &at),
            })
            .collect();
        let materials = materials
            .into_iter()
            .map(|(name, at, file)| ModelMaterial {
                handle: sinks.materials.insert_surface(&at, &file),
                name,
                path: at,
            })
            .collect();
        let mut kept = HashSet::new();
        let meshes = meshes
            .into_iter()
            .map(|(name, primitives)| ModelMesh {
                name,
                primitives: primitives
                    .into_iter()
                    .filter_map(|p| {
                        let mesh = sinks
                            .meshes
                            .insert_file(&p.path, p.data)
                            .map_err(|e| {
                                log::error!(
                                    "{} was checked and still refused: {e}",
                                    p.path.as_str()
                                )
                            })
                            .ok()?;
                        kept.insert(p.path.clone());
                        Some(ModelPrimitive {
                            path: p.path,
                            mesh,
                            material: p.material,
                        })
                    })
                    .collect(),
            })
            .collect();
        for gone in previous
            .into_iter()
            .flat_map(|asset| &asset.meshes)
            .flat_map(|mesh| &mesh.primitives)
            .filter(|p| !kept.contains(&p.path))
        {
            sinks.meshes.remove_file(&gone.path);
        }
        ModelAsset {
            meshes,
            materials,
            images,
            nodes: model.nodes,
            roots: model.roots,
            cameras: model.cameras,
            lights: model.lights,
            error: None,
        }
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
