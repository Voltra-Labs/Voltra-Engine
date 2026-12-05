//! A model's outline as the scene file its instances are spawned from.

use std::collections::HashSet;

use fanalor_assets::fanalor_gltf::{Node, Outline};
use fanalor_assets::{AssetPath, MeshPath, ModelImport, ModelLabel};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::parts::{insert_camera, insert_light};
use super::record_path::{
    child_id, display_name, import_id, primitive_segment, root_id, sibling_segments,
};
use crate::format::{ComponentRegistry, SceneError, SceneFile};
use crate::{MeshInstance3D, Name, Parent, SceneId, Transform3D};

/// What the record holding the import scale is called.
pub const IMPORT_NAME: &str = "Import";

/// The prefab file a model is: one record per node, under one root.
///
/// - **The root** is the model itself, named after the file (`crate` for
///   `models/crate.glb`), at the identity — its transform is an instance's
///   placement, which a sync never touches, so nothing the file says is
///   put there.
/// - **The import record** (`Import`, [`super::record_path::import_id`])
///   is the root's one child and every top node's parent, scaled by the
///   import scale — Godot's import root. The scale lives on no node of the
///   file, so an instance overriding a top node's transform still takes a
///   new scale, and one overriding the import record's keeps its own.
/// - **A node** is a record with its `Name`, its `Transform3D` (the file's
///   TRS), its `MeshInstance3D` for its mesh's first primitive, its light
///   and its camera ([`super::parts`]; their ranges and planes, in metres,
///   scaled by the import scale too). Each further primitive is a child
///   record at the identity carrying only its `MeshInstance3D`.
/// - **A mesh instance** names its primitive's sub-asset path
///   (`models/crate.glb#Mesh0/Primitive0`) and its material's
///   (`#Material1`) — or the import settings' material for that name.
/// - **Every record's id** is its node's path ([`super::record_path`]).
///   Two records with one id — a hash collision, which the paths' rules
///   leave no other way to — refuse the file, rather than spawn one part
///   for two nodes.
///
/// Every value is written as its component writes it, through
/// `registry`, so a sync compares the file with an instance exactly.
pub fn scene_file(
    model: &AssetPath,
    outline: &Outline,
    import: &ModelImport,
    registry: &ComponentRegistry,
) -> Result<SceneFile, SceneError> {
    let mut build = Build {
        model,
        outline,
        import,
        world: World::new(),
        made: Vec::new(),
        ids: HashSet::new(),
        no_range: 0,
        cameras_fixed: 0,
    };
    build.spawn(root_id(), model_name(model), Transform3D::default())?;
    let scaled = build.spawn(
        import_id(),
        IMPORT_NAME.to_owned(),
        Transform3D {
            scale: Vec3::splat(import.scale),
            ..Transform3D::default()
        },
    )?;
    build.world.insert(scaled, Parent::new(root_id()));

    // Each node once, however a broken file lists it: the parser refuses a
    // node tree that is not a forest, and this guards the walk anyway.
    let mut placed = vec![false; outline.nodes.len()];
    let tops: Vec<usize> = outline
        .roots
        .iter()
        .copied()
        .filter(|&n| n < outline.nodes.len())
        .collect();
    // (node, its id, its parent's id): ids built a segment at a time.
    let mut stack: Vec<(usize, SceneId, SceneId)> = Vec::new();
    push_children(&mut stack, outline, &tops, import_id());
    while let Some((index, id, parent)) = stack.pop() {
        if std::mem::replace(&mut placed[index], true) {
            continue;
        }
        let node = &outline.nodes[index];
        build.node(node, id, parent)?;
        let children: Vec<usize> = node
            .children
            .iter()
            .copied()
            .filter(|&c| c < outline.nodes.len())
            .collect();
        push_children(&mut stack, outline, &children, id);
    }
    build.warn_once();

    let mut entities = Vec::with_capacity(build.made.len());
    for &entity in &build.made {
        let record = crate::format::record::record_entity(&build.world, registry, entity)
            .expect("every entity made here carries a SceneId");
        entities.push(record?);
    }
    Ok(SceneFile {
        version: crate::format::save::VERSION,
        entities,
    })
}

/// Pushes `children` of the record `parent` onto `stack`, last first so
/// they pop in the file's order, each with its id.
fn push_children(
    stack: &mut Vec<(usize, SceneId, SceneId)>,
    outline: &Outline,
    children: &[usize],
    parent: SceneId,
) {
    let segments = sibling_segments(children.iter().map(|&c| outline.nodes[c].name.as_deref()));
    for (&child, segment) in children.iter().zip(segments).rev() {
        stack.push((child, child_id(parent, &segment), parent));
    }
}

/// The model's root entity's name: the file's, without folder or extension.
pub fn model_name(model: &AssetPath) -> String {
    let file = model.as_str().rsplit('/').next().unwrap_or(model.as_str());
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}

/// A scene file being built: what it reads, the entities made, their ids,
/// and what is warned about once at the end.
struct Build<'a> {
    model: &'a AssetPath,
    outline: &'a Outline,
    import: &'a ModelImport,
    world: World,
    made: Vec<Entity>,
    ids: HashSet<SceneId>,
    /// Point and spot lights the file gave no range.
    no_range: usize,
    /// Cameras with a value the view cannot draw, replaced.
    cameras_fixed: usize,
}

impl Build<'_> {
    /// An entity with `id`, `name` and `transform`; refused when another
    /// record already has `id`.
    fn spawn(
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
    fn node(&mut self, node: &Node, id: SceneId, parent: SceneId) -> Result<(), SceneError> {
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
            if n == 0 {
                self.world.insert(entity, instance);
                continue;
            }
            let extra = self.spawn(
                child_id(id, &primitive_segment(primitive.index)),
                format!("{name} {}", primitive.index),
                Transform3D::default(),
            )?;
            self.world.insert(extra, Parent::new(id));
            self.world.insert(extra, instance);
        }
        Ok(())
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
    fn warn_once(&self) {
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
