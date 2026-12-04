use fanalor_ecs::World;
use fanalor_render::Renderer;
use fanalor_scene::MeshInstance3D;
use fanalor_testkit::gltf::GltfBuilder;

use super::*;

#[test]
fn a_scene_change_lets_go_of_models_no_instance_names() {
    let Some(renderer) = Renderer::headless(16, 16) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let root = fanalor_testkit::scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    std::fs::create_dir_all(root.join("models")).expect("folder");
    for name in ["kept", "gone"] {
        std::fs::write(root.join(format!("models/{name}.gltf")), builder.to_gltf())
            .expect("written");
    }
    let kept = AssetPath::new("models/kept.gltf").expect("valid");
    let gone = AssetPath::new("models/gone.gltf").expect("valid");
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let mut textures = Textures::new(&device, &queue, renderer.texture_layout(), root.path());
    let mut materials = Materials::new(root.path());
    let mut world = World::new();
    let mut world3d = World3D::default();
    let mut instances = Vec::new();
    for model in [&kept, &gone] {
        let part = AssetPath::new(&format!("{}#Mesh0/Primitive0", model.as_str())).expect("valid");
        let entity = world.spawn();
        world.insert(entity, MeshInstance3D::new(MeshPath::File(part)));
        instances.push(entity);
    }
    world3d.resolve_models(&world, &mut materials, &mut textures, &device, &queue);
    assert!(world3d.has_model(&kept) && world3d.has_model(&gone));
    let gone_part = AssetPath::new("models/gone.gltf#Mesh0/Primitive0").expect("valid");
    let meshes = world3d.meshes.as_mut().expect("made");
    assert!(!meshes.resolve(&MeshPath::File(gone_part.clone())).missing);

    world.despawn(instances[1]);
    assert_eq!(world3d.forget_unused_models(&world), 1);
    assert!(world3d.has_model(&kept));
    assert!(!world3d.has_model(&gone));
    assert!(
        world3d.models.seen.is_empty(),
        "every path is judged afresh"
    );
    let meshes = world3d.meshes.as_mut().expect("made");
    assert!(
        meshes.resolve(&MeshPath::File(gone_part)).missing,
        "its triangles left"
    );

    // Named again, it is read again.
    let entity = world.spawn();
    world.insert(
        entity,
        MeshInstance3D::new(MeshPath::File(
            AssetPath::new("models/gone.gltf#Mesh0/Primitive0").expect("valid"),
        )),
    );
    world3d.resolve_models(&world, &mut materials, &mut textures, &device, &queue);
    assert!(world3d.has_model(&gone));
}
