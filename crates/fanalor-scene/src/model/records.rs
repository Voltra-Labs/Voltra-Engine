//! A model's outline as the scene file its instances are spawned from.

use std::collections::HashSet;

use fanalor_assets::fanalor_gltf::Outline;
use fanalor_assets::{AssetPath, ModelImport};
use fanalor_ecs::World;
use fanalor_render::glam::Vec3;

use super::record_path::{child_id, import_id, root_id, sibling_segments};
use crate::format::{ComponentRegistry, SceneError, SceneFile};
use crate::{Parent, SceneId, Transform3D};

mod node;

use node::Build;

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
