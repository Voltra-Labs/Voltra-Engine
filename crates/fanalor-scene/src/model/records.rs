//! A model's outline as the scene file its instances are spawned from.

use fanalor_assets::fanalor_gltf::{Node, Outline};
use fanalor_assets::{AssetPath, MeshPath, ModelImport, ModelLabel};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::parts::{insert_camera, insert_light};
use super::record_path::{join, primitive_segment, record_id, sibling_segments, ROOT};
use crate::format::{ComponentRegistry, SceneError, SceneFile};
use crate::{MeshInstance3D, Name, Parent, SceneId, Transform3D};

/// The prefab file a model is: one record per node, under one root.
///
/// - **The root** is the model itself, named after the file (`crate` for
///   `models/crate.glb`), at the identity — its transform is an instance's
///   placement, which a sync never touches, so nothing the file says is
///   put there.
/// - **A node** is a record with its `Name`, its `Transform3D` (the file's
///   TRS; the top nodes' translation and scale multiplied by the import
///   scale), its `MeshInstance3D` for its mesh's first primitive, its
///   light and its camera ([`super::parts`]). Each further primitive is a
///   child record at the identity carrying only its `MeshInstance3D`.
/// - **A mesh instance** names its primitive's sub-asset path
///   (`models/crate.glb#Mesh0/Primitive0`) and its material's
///   (`#Material1`) — or the import settings' material for that name.
/// - **Every record's id** is its node's path ([`super::record_path`]).
///
/// Every value is written as its component writes it, through
/// `registry`, so a sync compares the file with an instance exactly.
pub fn scene_file(
    model: &AssetPath,
    outline: &Outline,
    import: &ModelImport,
    registry: &ComponentRegistry,
) -> Result<SceneFile, SceneError> {
    let mut world = World::new();
    let mut made = Vec::new();

    let root = world.spawn();
    world.insert(root, record_id(ROOT));
    world.insert(root, Name::new(model_name(model)));
    world.insert(root, Transform3D::default());
    made.push(root);

    let build = Build {
        model,
        outline,
        import,
    };
    // Each node once, however a broken file lists it: the parser refuses a
    // node tree that is not a forest, and this guards the walk anyway.
    let mut placed = vec![false; outline.nodes.len()];
    let tops: Vec<usize> = outline
        .roots
        .iter()
        .copied()
        .filter(|&n| n < outline.nodes.len())
        .collect();
    let mut stack: Vec<(usize, String, SceneId, bool)> = Vec::new();
    let segments = sibling_segments(tops.iter().map(|&n| outline.nodes[n].name.as_deref()));
    for (&node, segment) in tops.iter().zip(segments).rev() {
        stack.push((node, segment, record_id(ROOT), true));
    }
    while let Some((index, path, parent, top)) = stack.pop() {
        if std::mem::replace(&mut placed[index], true) {
            continue;
        }
        let node = &outline.nodes[index];
        build.node(&mut world, &mut made, node, &path, parent, top);
        let id = record_id(&path);
        let children: Vec<usize> = node
            .children
            .iter()
            .copied()
            .filter(|&c| c < outline.nodes.len())
            .collect();
        let segments = sibling_segments(children.iter().map(|&c| outline.nodes[c].name.as_deref()));
        for (&child, segment) in children.iter().zip(segments).rev() {
            stack.push((child, join(&path, &segment), id, false));
        }
    }

    let mut entities = Vec::with_capacity(made.len());
    for entity in made {
        let record = crate::format::record::record_entity(&world, registry, entity)
            .expect("every entity made here carries a SceneId");
        entities.push(record?);
    }
    Ok(SceneFile {
        version: crate::format::save::VERSION,
        entities,
    })
}

/// The model's root entity's name: the file's, without folder or extension.
pub fn model_name(model: &AssetPath) -> String {
    let file = model.as_str().rsplit('/').next().unwrap_or(model.as_str());
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}

/// What making a node's records reads.
struct Build<'a> {
    model: &'a AssetPath,
    outline: &'a Outline,
    import: &'a ModelImport,
}

impl Build<'_> {
    /// The node at `path` under the record `parent`, and its extra
    /// primitives under it.
    fn node(
        &self,
        world: &mut World,
        made: &mut Vec<Entity>,
        node: &Node,
        path: &str,
        parent: SceneId,
        top: bool,
    ) {
        let entity = world.spawn();
        let id = record_id(path);
        world.insert(entity, id);
        world.insert(
            entity,
            Name::new(node.name.as_deref().unwrap_or(super::record_path::UNNAMED)),
        );
        let scale = if top { self.import.scale } else { 1.0 };
        world.insert(
            entity,
            Transform3D {
                translation: Vec3::from_array(node.translation) * scale,
                rotation: Quat::from_array(node.rotation).normalize(),
                scale: Vec3::from_array(node.scale) * scale,
            },
        );
        world.insert(entity, Parent::new(parent));
        made.push(entity);

        if let Some(light) = node.light.and_then(|l| self.outline.lights.get(l)) {
            insert_light(world, entity, light);
        }
        if let Some(camera) = node.camera.and_then(|c| self.outline.cameras.get(c)) {
            insert_camera(world, entity, camera);
        }
        let Some((mesh_index, mesh)) = node
            .mesh
            .and_then(|m| self.outline.meshes.get(m).map(|mesh| (m, mesh)))
        else {
            return;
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
            if n == 0 {
                world.insert(entity, instance);
                continue;
            }
            let extra = world.spawn();
            world.insert(
                extra,
                record_id(&join(path, &primitive_segment(primitive.index))),
            );
            let name = node.name.as_deref().unwrap_or(super::record_path::UNNAMED);
            world.insert(extra, Name::new(format!("{name} {}", primitive.index)));
            world.insert(extra, Transform3D::default());
            world.insert(extra, Parent::new(id));
            world.insert(extra, instance);
            made.push(extra);
        }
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
}
