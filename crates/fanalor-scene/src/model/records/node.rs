//! One record per glTF node: what a node of the outline becomes in the
//! model's scene file.

use std::collections::HashSet;

use fanalor_assets::fanalor_gltf::{Node, Outline};
use fanalor_assets::{AssetPath, MeshPath, ModelColliders, ModelImport, ModelLabel};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::super::parts::{insert_camera, insert_light};
use super::super::record_path::{child_id, display_name, primitive_segment};
use crate::format::SceneError;
use crate::{Collider3D, ColliderShape3D, MeshInstance3D, Name, Parent, SceneId, Transform3D};

/// A scene file being built: what it reads, the entities made, their ids,
/// and what is warned about once at the end.
pub(super) struct Build<'a> {
    pub(super) model: &'a AssetPath,
    pub(super) outline: &'a Outline,
    pub(super) import: &'a ModelImport,
    pub(super) world: World,
    pub(super) made: Vec<Entity>,
    pub(super) ids: HashSet<SceneId>,
    /// Point and spot lights the file gave no range.
    pub(super) no_range: usize,
    /// Cameras with a value the view cannot draw, replaced.
    pub(super) cameras_fixed: usize,
}

impl Build<'_> {
    /// An entity with `id`, `name` and `transform`; refused when another
    /// record already has `id`.
    pub(super) fn spawn(
        &mut self,
        id: SceneId,
        name: String,
        transform: Transform3D,
    ) -> Result<Entity, SceneError> {
        if !self.ids.insert(id) {
            return Err(SceneError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "two records of {} share the id {id:?} (\"{name}\" and an earlier one); \
                     rename a node to tell them apart",
                    self.model.as_str()
                ),
            )));
        }
        let entity = self.world.spawn();
        self.world.insert(entity, id);
        self.world.insert(entity, Name::new(name));
        self.world.insert(entity, transform);
        self.made.push(entity);
        Ok(entity)
    }

    /// The node with `id` under the record `parent`, and its extra
    /// primitives under it.
    pub(super) fn node(
        &mut self,
        node: &Node,
        id: SceneId,
        parent: SceneId,
    ) -> Result<(), SceneError> {
        let name = display_name(node.name.as_deref());
        let transform = Transform3D {
            translation: Vec3::from_array(node.translation),
            rotation: unit_rotation(node.rotation),
            scale: Vec3::from_array(node.scale),
        };
        let entity = self.spawn(id, name.to_owned(), transform)?;
        self.world.insert(entity, Parent::new(parent));

        let scale = self.import.scale;
        if let Some(light) = node.light.and_then(|l| self.outline.lights.get(l)) {
            if !insert_light(&mut self.world, entity, light, scale) {
                self.no_range += 1;
            }
        }
        if let Some(camera) = node.camera.and_then(|c| self.outline.cameras.get(c)) {
            if !insert_camera(&mut self.world, entity, camera, scale) {
                self.cameras_fixed += 1;
            }
        }
        let Some((mesh_index, mesh)) = node
            .mesh
            .and_then(|m| self.outline.meshes.get(m).map(|mesh| (m, mesh)))
        else {
            return Ok(());
        };
        for (n, primitive) in mesh.primitives.iter().enumerate() {
            let instance = MeshInstance3D {
                material: self.material(primitive.material),
                ..MeshInstance3D::new(MeshPath::File(
                    ModelLabel::Primitive {
                        mesh: mesh_index,
                        primitive: primitive.index,
                    }
                    .path(self.model),
                ))
            };
            let collider = self.collider(&instance.mesh);
            if n == 0 {
                self.world.insert(entity, instance);
                if let Some(collider) = collider {
                    self.world.insert(entity, collider);
                }
                continue;
            }
            let extra = self.spawn(
                child_id(id, &primitive_segment(primitive.index)),
                format!("{name} {}", primitive.index),
                Transform3D::default(),
            )?;
            self.world.insert(extra, Parent::new(id));
            self.world.insert(extra, instance);
            if let Some(collider) = collider {
                self.world.insert(extra, collider);
            }
        }
        Ok(())
    }

    /// The collider the import settings make for a primitive drawn from
    /// `mesh`, beside its `MeshInstance3D`: its hull, its triangles, or
    /// none. Under a body the 3D world makes them its compound; with no
    /// body above them, a static level (docs/decisions/3d-overview.md,
    /// "Bodies, children and compounds").
    fn collider(&self, mesh: &MeshPath) -> Option<Collider3D> {
        let convex = match self.import.colliders {
            ModelColliders::None => return None,
            ModelColliders::Convex => true,
            ModelColliders::Mesh => false,
        };
        Some(Collider3D::new(ColliderShape3D::Mesh {
            mesh: mesh.clone(),
            convex,
        }))
    }

    /// The material a primitive is drawn with: the import settings' for
    /// its name, else the file's own sub-asset, else the default.
    fn material(&self, index: Option<usize>) -> Option<AssetPath> {
        let index = index?;
        let named = self
            .outline
            .materials
            .get(index)
            .and_then(|name| name.as_deref())
            .and_then(|name| self.import.materials.get(name));
        Some(
            named
                .cloned()
                .unwrap_or_else(|| ModelLabel::Material(index).path(self.model)),
        )
    }

    /// What the file left to defaults, said once for the whole model.
    pub(super) fn warn_once(&self) {
        if self.no_range > 0 {
            log::warn!(
                "{}: {} light(s) have no range; each ends at {} m (set it in the instance)",
                self.model.as_str(),
                self.no_range,
                crate::PointLight3D::DEFAULT_RANGE
            );
        }
        if self.cameras_fixed > 0 {
            log::warn!(
                "{}: {} camera(s) had a field of view or planes the view cannot draw; \
                 those values are the defaults",
                self.model.as_str(),
                self.cameras_fixed
            );
        }
    }
}

/// `rotation` as a unit quaternion; the identity when it has no direction.
/// The parser hands over unit rotations, and an outline built by hand
/// is held to the same.
fn unit_rotation(rotation: [f32; 4]) -> Quat {
    let q = Quat::from_array(rotation);
    let length = q.length();
    if length.is_finite() && length > 1e-6 {
        q / length
    } else {
        Quat::IDENTITY
    }
}

#[cfg(test)]
mod tests;
