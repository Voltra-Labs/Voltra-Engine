//! Putting a prepared model's parts into the stores, under the handles a
//! previous load of the same file gave them.

use std::collections::HashSet;

use super::prepare::Prepared;
use super::{ModelAsset, ModelMaterial, ModelMesh, ModelPrimitive, ModelSinks, Models};
use crate::path::AssetPath;

impl Models {
    /// Puts `prepared`'s parts into the stores — under the handles a
    /// `previous` load of the same file gave them — and answers the asset.
    pub(super) fn install(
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
}
