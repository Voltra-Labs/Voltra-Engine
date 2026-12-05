//! The colliders a model's import settings make (stage 149): one beside
//! each primitive's `MeshInstance3D`, naming the same mesh.

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AssetPath, ModelColliders, ModelImport};
use fanalor_ecs::World;
use fanalor_testkit::gltf::{primitive, GltfBuilder};

use crate::format::ComponentRegistry;
use crate::prefab::{self, Prefab};
use crate::{Collider3D, ColliderShape3D, MeshInstance3D, Transform3D};

/// A model of one node whose mesh has two primitives, spawned with
/// `colliders`.
fn spawned(colliders: ModelColliders) -> World {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let indices = builder.add_indices(&[0, 1, 2]);
    let one = primitive(&[("POSITION", positions)], Some(indices), None);
    let mesh = builder.add_mesh("Rock", &[one.clone(), one]);
    builder.add_node_json(format!(r#"{{"name":"Rock","mesh":{mesh}}}"#));
    let gltf = builder.to_gltf();
    let outline =
        fanalor_assets::fanalor_gltf::outline(gltf.as_bytes(), &Limits::DEFAULT).expect("outlined");
    let model = AssetPath::new("models/rock.gltf").expect("valid");
    let import = ModelImport {
        colliders,
        ..ModelImport::default()
    };
    let registry = ComponentRegistry::with_defaults();
    let file = super::super::super::scene_file(&model, &outline, &import, &registry)
        .expect("a scene file");
    let mut world = World::new();
    prefab::spawn(
        &mut world,
        &registry,
        &Prefab::new(file).expect("current").with_source(model),
        Transform3D::default(),
    )
    .expect("spawns");
    world
}

/// Every collider spawned, beside the mesh instance on its entity.
fn colliders(world: &World) -> Vec<(Collider3D, MeshInstance3D)> {
    world
        .query::<Collider3D>()
        .map(|(entity, collider)| {
            let instance = world
                .get::<MeshInstance3D>(entity)
                .expect("a collider is made beside a mesh instance");
            (collider.clone(), instance.clone())
        })
        .collect()
}

#[test]
fn convex_and_mesh_settings_make_a_collider_per_primitive_and_none_makes_none() {
    for (setting, convex) in [
        (ModelColliders::Convex, true),
        (ModelColliders::Mesh, false),
    ] {
        let world = spawned(setting);
        let made = colliders(&world);

        // Two primitives, two mesh instances, two colliders.
        assert_eq!(world.query::<MeshInstance3D>().count(), 2, "{setting:?}");
        assert_eq!(made.len(), 2, "{setting:?}");
        for (collider, instance) in made {
            assert_eq!(
                collider.shape,
                ColliderShape3D::Mesh {
                    mesh: instance.mesh,
                    convex
                },
                "{setting:?}"
            );
            assert_eq!(collider.offset, fanalor_render::glam::Vec3::ZERO);
        }
    }

    let world = spawned(ModelColliders::None);
    assert_eq!(world.query::<MeshInstance3D>().count(), 2);
    assert_eq!(colliders(&world).len(), 0);
}
