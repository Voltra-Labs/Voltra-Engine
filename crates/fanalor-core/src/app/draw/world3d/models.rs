//! The glTF models a world's mesh instances name parts of, loaded before
//! a frame draws them and reloaded when their files change.

use std::collections::HashSet;

use fanalor_assets::{AssetPath, Materials, MeshPath, Meshes, ModelSinks, Models, Textures};
use fanalor_ecs::World;
use fanalor_render::wgpu;
use fanalor_scene::MeshInstance3D;

use super::World3D;

/// The models, made with the first instance naming a part of one.
#[derive(Debug, Default)]
pub(super) struct SceneModels {
    models: Option<Models>,
    /// Every mesh or material path already looked at, model part or not:
    /// asked every frame per instance, so a path is judged once.
    seen: HashSet<AssetPath>,
}

impl World3D {
    /// Loads the model each mesh instance's mesh or material is a part of
    /// (`models/crate.glb#Mesh0/Primitive0`), so its primitives are in
    /// the meshes and its materials and images in their stores before the
    /// surfaces are resolved and the frame culls.
    pub fn resolve_models(
        &mut self,
        world: &World,
        materials: &mut Materials,
        textures: &mut Textures,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        if world.components::<MeshInstance3D>().is_none() {
            return;
        }
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        let scene = &mut self.models;
        for (_, instance) in world.query::<MeshInstance3D>() {
            let mesh = match &instance.mesh {
                MeshPath::File(path) => Some(path),
                MeshPath::Builtin(_) => None,
            };
            for path in mesh.into_iter().chain(instance.material.as_ref()) {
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
    }

    /// Reloads every loaded model `path` is the file or a buffer of;
    /// whether one was.
    pub fn reload_model(
        &mut self,
        path: &AssetPath,
        materials: &mut Materials,
        textures: &mut Textures,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> bool {
        let (Some(models), Some(meshes)) = (self.models.models.as_mut(), self.meshes.as_mut())
        else {
            return false;
        };
        let mut sinks = ModelSinks {
            meshes,
            materials,
            textures,
            device,
            queue,
        };
        models.reload(path, &mut sinks)
    }
}
