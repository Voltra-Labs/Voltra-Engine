//! Files written to break the importer: names that pose as the root, trees
//! deep and wide enough to make per-path work quadratic, a sibling that
//! shifts the others' indices.

use std::time::{Duration, Instant};

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::ModelImport;
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::scratch_root;

use super::{model_path, override_colour, part, registry, spawned, write_car, write_car_with};
use crate::prefab::{self, PrefabPart};
use crate::{MeshInstance3D, Name, Parent, SceneId, Transform3D};

/// `json` written as the model, then spawned.
fn spawn_json(
    json: &str,
) -> (
    fanalor_testkit::Scratch,
    crate::prefab::Prefabs,
    fanalor_ecs::World,
    fanalor_ecs::Entity,
) {
    let root = scratch_root();
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join(model_path().as_str()), json).expect("written");
    let (prefabs, world, model) = spawned(&root);
    (root, prefabs, world, model)
}

#[test]
fn an_empty_name_is_a_node_never_the_root() {
    let json = r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0,1]}],
        "nodes":[{"name":"","children":[2]},{"name":"Wheel"},{"name":"Wheel"}]}"#;
    let outline =
        fanalor_assets::fanalor_gltf::outline(json.as_bytes(), &Limits::DEFAULT).expect("outlined");
    let file = super::super::scene_file(
        &model_path(),
        &outline,
        &ModelImport::default(),
        &registry(),
    )
    .expect("a scene file");
    // The root, the import record and the three nodes, each its own id.
    let ids: std::collections::HashSet<SceneId> = file.entities.iter().map(|r| r.id).collect();
    assert_eq!((file.entities.len(), ids.len()), (5, 5));

    let (root, mut prefabs, mut world, model) = spawn_json(json);
    let unnamed = part(&world, "Node");
    let child = part(&world, "Node/Wheel");
    let parent = world.get::<Parent>(child).map(|p| p.id);
    assert_eq!(
        parent,
        world.get::<SceneId>(unnamed).copied(),
        "under its own parent"
    );
    assert_eq!(
        world.get::<Name>(unnamed).map(|n| n.0.as_str()),
        Some("Node")
    );

    let changed = prefabs.reload(&model_path());
    prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);
    assert_eq!(
        world.get::<Name>(model).map(|n| n.0.as_str()),
        Some("car"),
        "a sync leaves the root its name"
    );
    drop(root);
}

/// A chain `depth` deep of nodes named with `name_bytes` bytes each, the
/// last holding `siblings` children. Written by hand: the test builder
/// is not made for tens of thousands of nodes.
fn deep_and_wide(depth: usize, name_bytes: usize, siblings: usize) -> String {
    let name = "x".repeat(name_bytes);
    let mut nodes = Vec::with_capacity(depth + siblings);
    for n in 0..depth {
        let children: Vec<String> = if n + 1 < depth {
            vec![(n + 1).to_string()]
        } else {
            (depth..depth + siblings).map(|c| c.to_string()).collect()
        };
        nodes.push(format!(
            r#"{{"name":"{name}","children":[{}]}}"#,
            children.join(",")
        ));
    }
    nodes.extend((0..siblings).map(|_| r#"{"name":"Leaf"}"#.to_owned()));
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],"nodes":[{}]}}"#,
        nodes.join(",")
    )
}

#[test]
fn a_deep_tree_of_long_names_with_many_siblings_is_read_in_linear_time() {
    // Past the default depth on purpose: what is measured is the work per
    // node, which a quadratic path would make 4000 × 1000 bytes each.
    let limits = Limits {
        node_depth: 4_096,
        ..Limits::DEFAULT
    };
    let json = deep_and_wide(4_000, 1_000, 20_000);
    let started = Instant::now();
    let outline =
        fanalor_assets::fanalor_gltf::outline(json.as_bytes(), &limits).expect("outlined");
    let file = super::super::scene_file(
        &model_path(),
        &outline,
        &ModelImport::default(),
        &registry(),
    )
    .expect("a scene file");
    let took = started.elapsed();
    assert_eq!(file.entities.len(), 2 + 4_000 + 20_000);
    // About 0.3 s in a debug build; generous for a slow runner. Quadratic
    // took 20 s for the chain alone and aborted on the siblings.
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn a_sibling_inserted_before_same_named_ones_shifts_their_indices() {
    // The documented limit (`record_path`): an index is a place. The
    // override on the second wheel stays on whichever wheel is second.
    let root = scratch_root();
    write_car(&root, None, 0.5);
    let (mut prefabs, mut world, _) = spawned(&root);
    let second = part(&world, "Car/Wheel[1]");
    override_colour(&mut world, &mut prefabs, second);

    write_car_with(&root, None, 0.5, true);
    let changed = prefabs.reload(&model_path());
    let report = prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);

    assert_eq!(report.spawned, 1, "Wheel[2] is new");
    assert!(world.is_alive(second));
    assert_eq!(
        world.get::<MeshInstance3D>(second).map(|m| m.color),
        Some([1.0, 0.0, 0.0, 1.0])
    );
    assert_eq!(
        world.get::<Transform3D>(second).map(|t| t.translation.x),
        Some(0.5),
        "Wheel[1] now holds what was the first wheel"
    );
    let front = part(&world, "Car/Wheel[0]");
    assert_eq!(
        world.get::<Transform3D>(front).map(|t| t.translation.x),
        Some(9.0)
    );
    assert!(world
        .get::<PrefabPart>(part(&world, "Car/Wheel[2]"))
        .is_some());
}

#[test]
fn a_model_named_like_a_path_still_reads() {
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r##"{"name":"#Import"}"##);
    builder.add_node_json(r#"{"name":"a/b"}"#);
    let (_root, _, world, _) = spawn_json(&builder.to_gltf());
    assert!(world.is_alive(part(&world, "%23Import")));
    assert!(world.is_alive(part(&world, "a%2Fb")));
}
