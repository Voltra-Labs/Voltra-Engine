//! The glTF models a world's mesh instances and mesh colliders name parts
//! of, loaded before a frame draws them or a 3D step collides with them,
//! reloaded when their files change, and let go when a scene change leaves
//! nothing naming them.
//!
//! A model's first load parses and prepares it on the frame thread
//! (stage 143): a large one hitches that frame. Moving it onto the load
//! pool is **Not yet** (stage 144's decision,
//! docs/decisions/144-a-model-is-a-prefab-its-file-generates-its.md).

use std::collections::HashSet;

use fanalor_assets::{
    AssetPath, Handle, Materials, MeshPath, Meshes, ModelLabel, ModelSinks, Models, Textures,
};
use fanalor_ecs::World;
use fanalor_render::texture::Texture;
use fanalor_render::wgpu;
use fanalor_scene::{Collider3D, ColliderShape3D, MeshInstance3D};

use super::World3D;

/// The models, made with the first instance naming a part of one.
#[derive(Debug, Default)]
pub(super) struct SceneModels {
    pub(super) models: Option<Models>,
    /// Every mesh or material path already looked at, model part or not:
    /// asked every frame per instance, so a path is judged once. Emptied
    /// by each scene change ([`World3D::forget_unused_models`]), so it
    /// holds what the scenes since the last change named, not every path
    /// a session ever met.
    seen: HashSet<AssetPath>,
}

impl World3D {
    /// Loads the model each mesh instance's mesh or material, and each mesh
    /// collider's mesh, is a part of (`models/crate.glb#Mesh0/Primitive0`),
    /// so its primitives are in the meshes and its materials and images in
    /// their stores before the surfaces are resolved and the frame culls —
    /// and before a 3D step builds the colliders.
    pub fn resolve_models(
        &mut self,
        world: &World,
        materials: &mut Materials,
        textures: &mut Textures,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        if world.components::<MeshInstance3D>().is_none()
            && world.components::<Collider3D>().is_none()
        {
            return;
        }
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        let scene = &mut self.models;
        for path in named(world) {
            if scene.seen.contains(path) {
                continue;
            }
            scene.seen.insert(path.clone());
            let models = scene
                .models
                .get_or_insert_with(|| Models::new(materials.root()));
            let mut sinks = ModelSinks {
                meshes: &mut *meshes,
                materials: &mut *materials,
                textures: &mut *textures,
                device,
                queue,
            };
            models.load_part(path, &mut sinks);
        }
    }

    /// Reloads every loaded model `path` is the file or a buffer of:
    /// `None` when it is no model's, else the textures of every model it
    /// is — each `#ImageN` handle, whose pixels may be new.
    pub fn reload_model(
        &mut self,
        path: &AssetPath,
        materials: &mut Materials,
        textures: &mut Textures,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<Vec<Handle<Texture>>> {
        let (Some(models), Some(meshes)) = (self.models.models.as_mut(), self.meshes.as_mut())
        else {
            return None;
        };
        let mut sinks = ModelSinks {
            meshes,
            materials,
            textures,
            device,
            queue,
        };
        let reloaded = models.reload(path, &mut sinks);
        if reloaded.is_empty() {
            return None;
        }
        Some(
            reloaded
                .into_iter()
                .filter_map(|handle| models.get(handle))
                .flat_map(|model| model.images.iter().copied())
                .collect(),
        )
    }

    /// After a scene change: forgets which paths were judged, and lets go
    /// of every loaded model no mesh instance or mesh collider in `world`
    /// names a part of any more ([`Models::unload`]: its triangles leave
    /// the meshes). One a later scene names is read again. Answers how many
    /// went.
    pub fn forget_unused_models(&mut self, world: &World) -> usize {
        self.models.seen.clear();
        let (Some(models), Some(meshes)) = (self.models.models.as_mut(), self.meshes.as_mut())
        else {
            return 0;
        };
        let named: HashSet<AssetPath> = named(world)
            .filter_map(|path| ModelLabel::split(path).map(|(file, _)| file))
            .collect();
        let unused: Vec<AssetPath> = models
            .paths()
            .filter(|path| !named.contains(*path))
            .cloned()
            .collect();
        for path in &unused {
            models.unload(path, meshes);
            log::debug!("let go of model {}: no instance names it", path.as_str());
        }
        unused.len()
    }

    /// Whether the model at `path` is loaded.
    #[cfg(test)]
    pub fn has_model(&self, path: &AssetPath) -> bool {
        self.models
            .models
            .as_ref()
            .is_some_and(|models| models.by_path_handle(path).is_some())
    }

    /// Files the loaded models named beside them since the last call —
    /// their buffers, whatever the extension — for the watcher to pass on.
    pub fn take_model_dependencies(&mut self) -> Vec<AssetPath> {
        self.models
            .models
            .as_mut()
            .map(Models::take_new_dependencies)
            .unwrap_or_default()
    }
}

/// Every file path the world's mesh instances (mesh and material) and
/// mesh colliders name: what may be a part of a model.
fn named(world: &World) -> impl Iterator<Item = &AssetPath> {
    let instances = world.query::<MeshInstance3D>().flat_map(|(_, instance)| {
        file(&instance.mesh)
            .into_iter()
            .chain(instance.material.as_ref())
    });
    let colliders = world
        .query::<Collider3D>()
        .filter_map(|(_, collider)| match &collider.shape {
            ColliderShape3D::Mesh { mesh, .. } => file(mesh),
            _ => None,
        });
    instances.chain(colliders)
}

/// The file `mesh` names, if it names one.
fn file(mesh: &MeshPath) -> Option<&AssetPath> {
    match mesh {
        MeshPath::File(path) => Some(path),
        MeshPath::Builtin(_) => None,
    }
}

#[cfg(test)]
mod tests;
