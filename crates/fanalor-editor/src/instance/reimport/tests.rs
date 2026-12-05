//! Saving import settings re-syncs instances and is not an undo entry.

use fanalor_assets::ModelImport;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::format::entity_with_id;
use fanalor_scene::model::record_path;
use fanalor_scene::{Name, PrefabPart, SceneId, Transform3D};
use fanalor_testkit::gltf::GltfBuilder;

use super::*;
use crate::gizmo::Gizmo;
use crate::selection::Selection;
use crate::undo::{SceneView, UndoContext, UndoHost};

/// An [`UndoHost`] with no `App` and no GPU behind it.
struct Host(World);

impl UndoHost for Host {
    fn world(&mut self) -> &mut World {
        &mut self.0
    }
    fn reset_physics(&mut self) {}
    fn resolve_scene_assets(&mut self) {}
}

/// The entity spawned from the import record.
fn import_record(world: &World) -> Entity {
    let record = record_path::import_id();
    world
        .query::<PrefabPart>()
        .find(|(_, part)| part.record == record)
        .map(|(entity, _)| entity)
        .expect("the import record")
}

/// One editor frame over the selected `ids`: watched, `act` run, ended.
fn frame(
    history: &mut History,
    world: &mut World,
    registry: &ComponentRegistry,
    ids: &[SceneId],
    act: impl FnOnce(&mut World, &mut History),
) {
    let view = SceneView {
        world,
        registry,
        selected: ids.to_vec(),
    };
    history.watch(view, ids.iter().copied());
    act(world, history);
    let view = SceneView {
        world,
        registry,
        selected: ids.to_vec(),
    };
    history.end_frame(view);
}

#[test]
fn saving_import_settings_is_no_undo_entry_and_undo_leaves_it() {
    let root = fanalor_testkit::scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"name":"Box"}"#);
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join("models/box.gltf"), builder.to_gltf()).expect("written");
    let model = AssetPath::new("models/box.gltf").expect("valid");

    let registry = ComponentRegistry::with_defaults();
    let mut prefabs = Prefabs::new(root.to_path_buf());
    let mut world = World::new();
    let handle = prefabs.load(&model);
    let instance = prefab::spawn(
        &mut world,
        &registry,
        prefabs.get(handle),
        Transform3D::default(),
    )
    .expect("spawns");
    let instance_root = instance.root().expect("a root");
    let ids = vec![*world.get::<SceneId>(instance_root).expect("an id")];
    let mut history = History::default();

    // An edit before the save: renaming the selected root.
    frame(&mut history, &mut world, &registry, &ids, |world, _| {
        world.insert(instance_root, Name::new("Crate"));
    });
    frame(&mut history, &mut world, &registry, &ids, |_, _| {});
    assert_eq!(history.len(), 1, "the rename");

    // The save's frame: the file written, every instance re-synced.
    let settings = ModelImport {
        scale: 2.0,
        ..ModelImport::default()
    };
    fanalor_scene::model::write_import(root.path(), &model, &settings).expect("saved");
    frame(
        &mut history,
        &mut world,
        &registry,
        &ids,
        |world, history| {
            reimport_in(world, &registry, &mut prefabs, history, &model);
        },
    );
    frame(&mut history, &mut world, &registry, &ids, |_, _| {});
    assert_eq!(history.len(), 1, "the save is no entry");
    let scaled = |world: &World| {
        world
            .get::<Transform3D>(import_record(world))
            .map(|t| t.scale)
    };
    assert_eq!(scaled(&world), Some(Vec3::splat(2.0)));

    // Undo takes back the rename, not the settings the file now holds.
    let mut host = Host(world);
    let mut selection = Selection::default();
    let mut gizmo = Gizmo::default();
    let ctx = UndoContext {
        registry: &registry,
        selected: &mut selection,
        gizmo: &mut gizmo,
    };
    assert!(history.undo(ctx, &mut host));
    let root_now = entity_with_id(&host.0, ids[0]).expect("still there");
    assert_ne!(
        host.0.get::<Name>(root_now).map(|n| n.as_str().to_owned()),
        Some("Crate".to_owned())
    );
    assert_eq!(scaled(&host.0), Some(Vec3::splat(2.0)));
}
