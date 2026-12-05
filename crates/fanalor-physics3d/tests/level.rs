//! Acceptance 3 of stage 149: a level's generated mesh colliders under a
//! moved root collide where drawn.
//!
//! The level is a glTF model whose import settings ask for `colliders:
//! Mesh`: its prefab gives each primitive a `Collider3D` naming the same
//! mesh as its `MeshInstance3D` (`fanalor-scene`'s model records). Spawned
//! under a root moved, turned and scaled, no body anywhere: every collider
//! is static, placed by the hierarchy — exactly where each mesh is drawn.

mod common;

use common::Scene;
use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath, ModelColliders, ModelImport};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::format::ComponentRegistry;
use fanalor_scene::prefab::{self, Prefab};
use fanalor_scene::{hierarchy, Collider3D, ColliderShape3D, MeshInstance3D, Transform3D};
use fanalor_testkit::gltf::{primitive, GltfBuilder};

/// A model of two nodes: a ground plane scaled to 20 m, and a 1 m block
/// on it 3 m along x. Its meshes are the built-in plane's and cube's
/// triangles, stored under the model's sub-asset paths as a loaded model's
/// are.
fn level(scene: &mut Scene, at: Transform3D) -> (Entity, Entity) {
    let mut builder = GltfBuilder::new();
    let add = |builder: &mut GltfBuilder, name: &str, mesh: BuiltinMesh| {
        let data = mesh.generate();
        let points: Vec<[f32; 3]> = data.vertices.iter().map(|v| v.position).collect();
        let indices: Vec<u16> = data.indices.iter().map(|&i| i as u16).collect();
        let positions = builder.add_positions(&points);
        let indices = builder.add_indices(&indices);
        builder.add_mesh(
            name,
            &[primitive(&[("POSITION", positions)], Some(indices), None)],
        )
    };
    let ground = add(&mut builder, "Ground", BuiltinMesh::Plane);
    let block = add(&mut builder, "Block", BuiltinMesh::Cube);
    builder.add_node_json(format!(
        r#"{{"name":"Ground","mesh":{ground},"scale":[20,1,20]}}"#
    ));
    builder.add_node_json(format!(
        r#"{{"name":"Block","mesh":{block},"translation":[3,0.5,0]}}"#
    ));
    let gltf = builder.to_gltf();
    let outline =
        fanalor_assets::fanalor_gltf::outline(gltf.as_bytes(), &Limits::DEFAULT).expect("outlined");
    let model = AssetPath::new("models/level.gltf").expect("valid");
    let import = ModelImport {
        colliders: ModelColliders::Mesh,
        ..ModelImport::default()
    };
    let registry = ComponentRegistry::with_defaults();
    let file = fanalor_scene::model::scene_file(&model, &outline, &import, &registry)
        .expect("a scene file");
    let instance = prefab::spawn(
        &mut scene.world,
        &registry,
        &Prefab::new(file).expect("current").with_source(model),
        at,
    )
    .expect("spawns");
    let root = instance.root().expect("a root");

    // The meshes, as a loaded model leaves them in the store.
    let mut by_name = |name: &str| -> Entity {
        let entity = instance
            .entities
            .iter()
            .copied()
            .find(|&e| {
                scene
                    .world
                    .get::<fanalor_scene::Name>(e)
                    .is_some_and(|n| n.as_str() == name)
            })
            .expect("the node's record");
        let Some(MeshInstance3D {
            mesh: MeshPath::File(path),
            ..
        }) = scene.world.get::<MeshInstance3D>(entity).cloned()
        else {
            panic!("{name} draws a model mesh");
        };
        let builtin = if name == "Ground" {
            BuiltinMesh::Plane
        } else {
            BuiltinMesh::Cube
        };
        scene
            .meshes
            .insert_file(&path, builtin.generate())
            .expect("valid triangles");
        // The collider the import settings made names the mesh drawn.
        assert_eq!(
            scene.world.get::<Collider3D>(entity).map(|c| &c.shape),
            Some(&ColliderShape3D::Mesh {
                mesh: MeshPath::File(path),
                convex: false
            })
        );
        entity
    };
    let ground = by_name("Ground");
    let block = by_name("Block");
    assert!(hierarchy::parent_of(&scene.world, ground).is_some());
    let _ = root;
    (ground, block)
}

#[test]
fn acceptance_3_a_levels_mesh_colliders_under_a_moved_root_collide_where_drawn() {
    let mut scene = Scene::new();
    let at = Transform3D {
        translation: Vec3::new(10.0, -2.0, 4.0),
        rotation: Quat::from_rotation_y(30f32.to_radians()),
        scale: Vec3::splat(2.0),
    };
    let (ground, block) = level(&mut scene, at);
    // Where each part is drawn: its world transform, through the root.
    let drawn = |scene: &Scene, entity| hierarchy::world_transform_3d(&scene.world, entity);
    let ground_at = drawn(&scene, ground);
    let block_at = drawn(&scene, block);
    // The block: a 1 m cube centred half a metre up, all of it doubled.
    let block_top = block_at.translation.y + 0.5 * block_at.scale.y;
    assert!((ground_at.translation.y - -2.0).abs() < 1e-5);
    assert!(
        (block_top - 0.0).abs() < 1e-4,
        "the block's top is at {block_top}"
    );

    // A ball over open ground, 4 m from the block, and one over the block.
    let radius = 0.25;
    let open = ground_at.translation + at.rotation * Vec3::new(-4.0, 0.0, 2.0) + Vec3::Y * 3.0;
    let over_block = Vec3::new(block_at.translation.x, 3.0, block_at.translation.z);
    let on_ground = scene.body(open, Collider3D::sphere(radius), 1.0);
    let on_block = scene.body(over_block, Collider3D::sphere(radius), 1.0);

    scene.run(3.0);

    let landed = scene.position(on_ground);
    assert!(
        (landed.y - (-2.0 + radius)).abs() < 0.02,
        "the ball over the ground rests at y = {}, not on the ground drawn at -2",
        landed.y
    );
    assert!((landed.x - open.x).abs() < 0.05 && (landed.z - open.z).abs() < 0.05);
    let landed = scene.position(on_block);
    assert!(
        (landed.y - (block_top + radius)).abs() < 0.02,
        "the ball over the block rests at y = {}, not on its top at {block_top}",
        landed.y
    );
}
