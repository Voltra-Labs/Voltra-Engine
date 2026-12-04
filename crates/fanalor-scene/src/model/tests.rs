//! A model placed as a prefab instance: its tree as glTF composes it, its
//! ids from node paths, and an instance following re-imports and import
//! settings while keeping what it overrides.

use fanalor_assets::{AssetPath, MeshPath, ModelImport};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, Quat, Vec3};
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::{scratch_root, Scratch};

use super::record_id;
use crate::hierarchy::world_matrix_3d;
use crate::prefab::{self, PrefabInstance, PrefabPart, Prefabs};
use crate::{
    Camera3D, ComponentRegistry, MeshInstance3D, Name, PointLight3D, SceneId, Transform3D,
};

/// One node of the fixture.
struct NodeSpec {
    name: &'static str,
    t: [f32; 3],
    r: Quat,
    s: [f32; 3],
    mesh: Option<usize>,
    extra: &'static str,
    children: Vec<usize>,
}

/// A car: a two-primitive body (Wood, Metal) holding two wheels named
/// alike and a lamp holding an eye. `rename` names the lamp otherwise;
/// `wheel_x` moves the first wheel; `front_wheel` adds a third wheel, at
/// x = 9, before the other two among the car's children.
fn car(
    rename: Option<&'static str>,
    wheel_x: f32,
    front_wheel: bool,
) -> (GltfBuilder, Vec<NodeSpec>) {
    let mut b = GltfBuilder::new();
    let wood = b.add_material_json(r#"{"name":"Wood"}"#);
    let metal = b.add_material_json(r#"{"name":"Metal"}"#);
    let positions = b.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let indices = b.add_indices(&[0, 1, 2]);
    let body = b.add_mesh(
        "Body",
        &[
            primitive(&[("POSITION", positions)], Some(indices), Some(wood)),
            primitive(&[("POSITION", positions)], Some(indices), Some(metal)),
        ],
    );
    let wheel = b.add_mesh(
        "Wheel",
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    );
    b.uses("KHR_lights_punctual");
    b.add_top_level_json(
        r#""extensions":{"KHR_lights_punctual":{"lights":[{"type":"point","intensity":39321.6,"range":7}]}}"#,
    );
    b.add_top_level_json(
        r#""cameras":[{"type":"perspective","perspective":{"yfov":0.8,"znear":0.1}}]"#,
    );
    let mut nodes = vec![
        NodeSpec {
            name: "Car",
            t: [1.0, 2.0, 3.0],
            r: Quat::from_rotation_y(0.5),
            s: [2.0, 2.0, 2.0],
            mesh: Some(body),
            extra: "",
            children: vec![1, 2, 3],
        },
        NodeSpec {
            name: "Wheel",
            t: [wheel_x, 0.0, 1.0],
            r: Quat::from_rotation_x(0.3),
            s: [1.0, 1.0, 1.0],
            mesh: Some(wheel),
            extra: "",
            children: vec![],
        },
        NodeSpec {
            name: "Wheel",
            t: [-0.5, 0.0, 1.0],
            r: Quat::IDENTITY,
            s: [1.0, 0.5, 1.0],
            mesh: Some(wheel),
            extra: "",
            children: vec![],
        },
        NodeSpec {
            name: rename.unwrap_or("Lamp"),
            t: [0.0, 1.0, 0.0],
            r: Quat::from_rotation_z(-0.7),
            s: [1.0, 1.0, 1.0],
            mesh: None,
            extra: r#","extensions":{"KHR_lights_punctual":{"light":0}}"#,
            children: vec![4],
        },
        NodeSpec {
            name: "Eye",
            t: [0.0, 0.0, -0.25],
            r: Quat::from_rotation_x(-0.2),
            s: [3.0, 3.0, 3.0],
            mesh: None,
            extra: r#","camera":0"#,
            children: vec![],
        },
    ];
    if front_wheel {
        nodes.push(NodeSpec {
            name: "Wheel",
            t: [9.0, 0.0, 0.0],
            r: Quat::IDENTITY,
            s: [1.0, 1.0, 1.0],
            mesh: Some(wheel),
            extra: "",
            children: vec![],
        });
        nodes[0].children = vec![5, 1, 2, 3];
    }
    for n in &nodes {
        let mesh = n
            .mesh
            .map(|m| format!(r#","mesh":{m}"#))
            .unwrap_or_default();
        let children = if n.children.is_empty() {
            String::new()
        } else {
            let list: Vec<String> = n.children.iter().map(usize::to_string).collect();
            format!(r#","children":[{}]"#, list.join(","))
        };
        b.add_node_json(format!(
            r#"{{"name":"{}","translation":[{},{},{}],"rotation":[{},{},{},{}],"scale":[{},{},{}]{mesh}{children}{}}}"#,
            n.name,
            n.t[0],
            n.t[1],
            n.t[2],
            n.r.x,
            n.r.y,
            n.r.z,
            n.r.w,
            n.s[0],
            n.s[1],
            n.s[2],
            n.extra
        ));
    }
    (b, nodes)
}

fn model_path() -> AssetPath {
    AssetPath::new("models/car.gltf").expect("a valid path")
}

fn write_car(root: &Scratch, rename: Option<&'static str>, wheel_x: f32) -> Vec<NodeSpec> {
    write_car_with(root, rename, wheel_x, false)
}

/// [`write_car`], with a third wheel first among the car's children when
/// `front_wheel`.
fn write_car_with(
    root: &Scratch,
    rename: Option<&'static str>,
    wheel_x: f32,
    front_wheel: bool,
) -> Vec<NodeSpec> {
    let (builder, nodes) = car(rename, wheel_x, front_wheel);
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join(model_path().as_str()), builder.to_gltf()).expect("written");
    nodes
}

fn registry() -> ComponentRegistry {
    ComponentRegistry::with_defaults()
}

/// The car spawned at the origin: the store, the world, the root.
fn spawned(root: &Scratch) -> (Prefabs, World, Entity) {
    let mut prefabs = Prefabs::new(root.to_path_buf());
    let mut world = World::new();
    let handle = prefabs.load(&model_path());
    let at = Transform3D::default();
    let instance = prefab::spawn(&mut world, &registry(), prefabs.get(handle), at).expect("spawns");
    let model = instance.root().expect("one root");
    (prefabs, world, model)
}

/// The entity spawned from the record at `path`.
fn part(world: &World, path: &str) -> Entity {
    part_of(world, record_id(path))
}

/// The entity spawned from `record`.
fn part_of(world: &World, record: SceneId) -> Entity {
    world
        .query::<PrefabPart>()
        .find(|(_, part)| part.record == record)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("no part for {record:?}"))
}

fn local(n: &NodeSpec) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::from_array(n.s), n.r, Vec3::from_array(n.t))
}

fn largest_difference(a: Mat4, b: Mat4) -> f32 {
    (a - b)
        .to_cols_array()
        .iter()
        .fold(0.0f32, |m, d| m.max(d.abs()))
}

#[test]
fn the_spawned_tree_composes_as_gltf_does() {
    let root = scratch_root();
    let nodes = write_car(&root, None, 0.5);
    let (_, world, model) = spawned(&root);

    let car = local(&nodes[0]);
    for (path, want) in [
        ("Car", car),
        ("Car/Wheel[0]", car * local(&nodes[1])),
        ("Car/Wheel[1]", car * local(&nodes[2])),
        ("Car/Lamp", car * local(&nodes[3])),
        ("Car/Lamp/Eye", car * local(&nodes[3]) * local(&nodes[4])),
    ] {
        let got = Mat4::from(world_matrix_3d(&world, part(&world, path)));
        let error = largest_difference(got, want);
        assert!(error < 1e-5, "{path}: off by {error}");
    }
    assert_eq!(
        world.get::<Name>(model).map(|n| n.0.as_str()),
        Some("car"),
        "the root is named after the file"
    );
}

#[test]
fn every_part_names_its_sub_assets_and_extra_primitives_are_children() {
    let root = scratch_root();
    write_car(&root, None, 0.5);
    let (_, world, _) = spawned(&root);

    let body = world
        .get::<MeshInstance3D>(part(&world, "Car"))
        .expect("the body's first primitive");
    assert_eq!(
        body.mesh,
        MeshPath::File(AssetPath::new("models/car.gltf#Mesh0/Primitive0").expect("valid"))
    );
    assert_eq!(
        body.material.as_ref().map(AssetPath::as_str),
        Some("models/car.gltf#Material0")
    );
    let second = world
        .get::<MeshInstance3D>(part(&world, "Car/#Primitive1"))
        .expect("the second primitive, a child");
    assert_eq!(
        second.material.as_ref().map(AssetPath::as_str),
        Some("models/car.gltf#Material1")
    );
    let light = world
        .get::<PointLight3D>(part(&world, "Car/Lamp"))
        .expect("the lamp's light");
    assert!((light.energy - 1.0).abs() < 1e-5);
    assert_eq!(light.range, 7.0);
    let eye = world
        .get::<Camera3D>(part(&world, "Car/Lamp/Eye"))
        .expect("the eye's camera");
    assert!(!eye.active, "a model's camera does not take the view");
    // The root, the import record, the car, its second primitive, two
    // wheels, the lamp and the eye.
    assert_eq!(world.query::<PrefabPart>().count(), 8);
}

#[test]
fn an_instances_ids_are_derived_from_its_root_and_each_record() {
    let root = scratch_root();
    write_car(&root, None, 0.5);
    let (_, world, model) = spawned(&root);
    let within = *world.get::<SceneId>(model).expect("an id");

    for path in ["Car", "Car/Wheel[0]", "Car/#Primitive1"] {
        let id = *world.get::<SceneId>(part(&world, path)).expect("an id");
        assert_eq!(id, SceneId::derived(within, record_id(path)), "{path}");
        assert_eq!(
            id.0.as_bytes()[..6],
            within.0.as_bytes()[..6],
            "{path} sorts with its root"
        );
    }
    assert_eq!(
        world.get::<PrefabInstance>(model).map(|l| l.source.clone()),
        Some(model_path())
    );
}

/// Colours `entity`'s mesh red and records it as an override.
fn override_colour(world: &mut World, prefabs: &mut Prefabs, entity: Entity) {
    world
        .get_mut::<MeshInstance3D>(entity)
        .expect("a mesh instance")
        .color = [1.0, 0.0, 0.0, 1.0];
    prefab::refresh_overrides(world, &registry(), prefabs, entity).expect("compared");
}

#[test]
fn a_reimport_keeps_an_override_and_takes_the_rest() {
    let root = scratch_root();
    write_car(&root, None, 0.5);
    let (mut prefabs, mut world, _) = spawned(&root);
    let wheel = part(&world, "Car/Wheel[1]");
    override_colour(&mut world, &mut prefabs, wheel);

    // Re-exported: the first wheel moved, the second untouched.
    write_car(&root, None, 0.75);
    let changed = prefabs.reload(&model_path());
    let report = prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);

    assert_eq!(report.changed, 1, "the moved wheel's transform only");
    let moved = world
        .get::<Transform3D>(part(&world, "Car/Wheel[0]"))
        .expect("a transform");
    assert!((moved.translation.x - 0.75).abs() < 1e-6);
    let kept = world.get::<MeshInstance3D>(wheel).expect("still there");
    assert_eq!(kept.color, [1.0, 0.0, 0.0, 1.0], "the override is kept");
}

#[test]
fn two_same_named_siblings_keep_their_ids_across_a_reexport() {
    let root = scratch_root();
    write_car(&root, None, 0.5);
    let (mut prefabs, mut world, _) = spawned(&root);
    let (first, second) = (part(&world, "Car/Wheel[0]"), part(&world, "Car/Wheel[1]"));
    assert_ne!(
        world.get::<PrefabPart>(first).map(|p| p.record),
        world.get::<PrefabPart>(second).map(|p| p.record)
    );
    override_colour(&mut world, &mut prefabs, second);

    write_car(&root, None, 0.6);
    let changed = prefabs.reload(&model_path());
    let report = prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);

    assert_eq!((report.spawned, report.despawned), (0, 0));
    assert!(world.is_alive(first) && world.is_alive(second));
    assert_eq!(
        world.get::<MeshInstance3D>(second).map(|m| m.color),
        Some([1.0, 0.0, 0.0, 1.0]),
        "the second wheel's override stays on the second wheel"
    );
    assert_eq!(
        world.get::<MeshInstance3D>(first).map(|m| m.color),
        Some([1.0; 4])
    );
}

#[test]
fn a_renamed_node_is_a_new_record_and_its_old_override_is_reported() {
    let root = scratch_root();
    write_car(&root, None, 0.5);
    let (mut prefabs, mut world, _) = spawned(&root);
    let lamp = part(&world, "Car/Lamp");
    world.get_mut::<PointLight3D>(lamp).expect("a light").energy = 3.0;
    prefab::refresh_overrides(&mut world, &registry(), &mut prefabs, lamp).expect("compared");
    // Its child is overridden too: despawned with it, and said as well.
    let eye = part(&world, "Car/Lamp/Eye");
    world.get_mut::<Camera3D>(eye).expect("a camera").priority = 4;
    prefab::refresh_overrides(&mut world, &registry(), &mut prefabs, eye).expect("compared");

    write_car(&root, Some("Torch"), 0.5);
    let changed = prefabs.reload(&model_path());
    let report = prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);

    assert!(!world.is_alive(lamp), "the old record's part is gone");
    let torch = part(&world, "Car/Torch");
    assert_eq!(
        world.get::<PointLight3D>(torch).map(|l| l.energy),
        Some(1.0),
        "the new record is the file's"
    );
    assert!(world.is_alive(part(&world, "Car/Torch/Eye")));
    let mut lost = report.lost.clone();
    lost.sort_by_key(|l| l.name.clone());
    assert_eq!(lost.len(), 2, "{lost:?}");
    assert_eq!(lost[0].name.as_deref(), Some("Eye"));
    assert_eq!(lost[0].record, record_id("Car/Lamp/Eye"));
    assert_eq!(lost[0].components, vec![Camera3D::NAME.to_owned()]);
    assert_eq!(lost[1].record, record_id("Car/Lamp"));
    assert_eq!(lost[1].name.as_deref(), Some("Lamp"));
    assert_eq!(lost[1].components, vec![PointLight3D::NAME.to_owned()]);
}

#[test]
fn saving_import_settings_resyncs_an_open_instance() {
    let root = scratch_root();
    let nodes = write_car(&root, None, 0.5);
    let (mut prefabs, mut world, model) = spawned(&root);
    let wheel = part(&world, "Car/Wheel[0]");
    override_colour(&mut world, &mut prefabs, wheel);
    // A top node moved in the instance: the scale is not on it, so a new
    // one still reaches it.
    let car = part(&world, "Car");
    world
        .get_mut::<Transform3D>(car)
        .expect("a transform")
        .translation
        .y = 9.0;
    prefab::refresh_overrides(&mut world, &registry(), &mut prefabs, car).expect("compared");

    let mut settings = ModelImport {
        scale: 0.5,
        ..ModelImport::default()
    };
    settings.materials.insert(
        "Wood".to_owned(),
        AssetPath::new("materials/oak.material.ron").expect("valid"),
    );
    super::write_import(&root, &model_path(), &settings).expect("saved");
    let changed = prefabs.reload(&ModelImport::path_for(&model_path()));
    assert_eq!(changed, vec![model_path()]);
    prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);

    let scaled = world
        .get::<Transform3D>(part_of(&world, super::record_path::import_id()))
        .expect("the import record");
    assert!((scaled.scale - Vec3::splat(0.5)).length() < 1e-6);
    let moved = world.get::<Transform3D>(car).expect("a transform");
    assert_eq!(
        moved.translation,
        Vec3::new(1.0, 9.0, 3.0),
        "the override kept"
    );
    let mut moved_car = local(&nodes[0]);
    moved_car.w_axis.y = 9.0;
    let want = Mat4::from_scale(Vec3::splat(0.5)) * moved_car;
    let error = largest_difference(Mat4::from(world_matrix_3d(&world, car)), want);
    assert!(
        error < 1e-5,
        "the car scaled under its override: off by {error}"
    );
    let want = Mat4::from_scale(Vec3::splat(0.5)) * moved_car * local(&nodes[1]);
    let error = largest_difference(Mat4::from(world_matrix_3d(&world, wheel)), want);
    assert!(
        error < 1e-5,
        "a child is scaled through its parent: off by {error}"
    );
    assert_eq!(
        world
            .get::<PointLight3D>(part(&world, "Car/Lamp"))
            .map(|l| l.range),
        Some(3.5),
        "a range in metres is scaled with the model"
    );
    assert_eq!(
        world
            .get::<MeshInstance3D>(car)
            .and_then(|m| m.material.clone()),
        Some(AssetPath::new("materials/oak.material.ron").expect("valid"))
    );
    assert_eq!(
        world.get::<MeshInstance3D>(wheel).map(|m| m.color),
        Some([1.0, 0.0, 0.0, 1.0]),
        "an override survives the settings too"
    );
    assert_eq!(
        world.get::<Transform3D>(model).copied(),
        Some(Transform3D::default()),
        "the placement is the instance's own"
    );
}

#[test]
fn a_model_that_will_not_read_spawns_nothing_and_broken_settings_fall_back() {
    let root = scratch_root();
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join("models/car.gltf"), "{ not json").expect("written");
    let mut prefabs = Prefabs::new(root.to_path_buf());
    let handle = prefabs.load(&model_path());
    assert!(prefabs.get(handle).is_empty());

    // Broken settings fall back to the defaults rather than losing the
    // model.
    write_car(&root, None, 0.5);
    std::fs::write(
        root.join(ModelImport::path_for(&model_path()).as_str()),
        "(scale: -1.0)",
    )
    .expect("written");
    let changed = prefabs.reload(&model_path());
    assert_eq!(changed, vec![model_path()]);
    assert_eq!(prefabs.get(handle).len(), 8);
}

#[test]
fn an_instance_of_a_model_is_never_written_over_its_file() {
    let root = scratch_root();
    write_car(&root, None, 0.5);
    let before = std::fs::read(root.join(model_path().as_str())).expect("read");
    let (mut prefabs, mut world, model) = spawned(&root);

    let applied = prefab::apply(&mut world, &registry(), &mut prefabs, model);
    assert!(matches!(applied, Err(prefab::WriteError::Model(_))));
    let written = prefab::write(&world, &registry(), &mut prefabs, model, &model_path());
    assert!(matches!(written, Err(prefab::WriteError::Model(_))));
    assert_eq!(
        std::fs::read(root.join(model_path().as_str())).expect("read"),
        before,
        "the glTF is untouched, byte for byte"
    );
}

mod compose;
mod robust;
