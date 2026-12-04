//! Models into the stores: a model's primitives into `Meshes`, its
//! materials into `Materials`, its images into `Textures`, each under its
//! sub-asset path — and a re-import swapping new contents in under every
//! handle the old one had.
//!
//! Like `hot_reload.rs`, this cannot read pixels back (a texture keeps no
//! `COPY_SRC`); it watches a texture's dimensions. The pixel proof — the
//! textured quad sampled in sRGB — is `fanalor-core`'s `tests/models3d.rs`,
//! through the engine's own frame.
//!
//! Skips itself when no GPU adapter is available.

use fanalor_assets::{
    AssetPath, Materials, MeshPath, Meshes, ModelAsset, ModelSinks, Models, Textures,
};
use fanalor_render::wgpu;
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::{headless_device, png_bytes, scratch_root};

macro_rules! device_or_skip {
    () => {
        match headless_device() {
            Some(pair) => pair,
            None => {
                eprintln!("no GPU adapter; skipping");
                return;
            }
        }
    };
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

struct Stores {
    meshes: Meshes,
    materials: Materials,
    textures: Textures,
    models: Models,
}

impl Stores {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, root: &std::path::Path) -> Self {
        let layout = fanalor_render::texture::bind_group_layout(device);
        Self {
            meshes: Meshes::new(),
            materials: Materials::new(root),
            textures: Textures::new(device, queue, &layout, root),
            models: Models::new(root),
        }
    }

    fn load(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, raw: &str) -> &ModelAsset {
        let mut sinks = ModelSinks {
            meshes: &mut self.meshes,
            materials: &mut self.materials,
            textures: &mut self.textures,
            device,
            queue,
        };
        let handle = self.models.load(&path(raw), &mut sinks);
        self.models.get(handle).expect("current")
    }

    fn reload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, raw: &str) -> bool {
        let mut sinks = ModelSinks {
            meshes: &mut self.meshes,
            materials: &mut self.materials,
            textures: &mut self.textures,
            device,
            queue,
        };
        !self.models.reload(&path(raw), &mut sinks).is_empty()
    }
}

/// A textured quad whose image is `size` pixels square and whose base
/// colour is `tint`, plus a triangle mesh when `triangle`.
fn crate_model(size: u32, tint: f32, triangle: bool) -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    let image = builder.add_image_bytes(&png_bytes(size, size, [200, 100, 50, 255]), "image/png");
    let texture = builder.add_texture(image);
    let material = builder.add_material_json(format!(
        r#"{{"name":"Paint","pbrMetallicRoughness":{{"baseColorFactor":[{tint},1,1,1],
        "baseColorTexture":{{"index":{texture}}}}}}}"#
    ));
    builder.add_quad(Some(material));
    if triangle {
        let positions = builder.add_positions(&[[0.0; 3], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]]);
        builder.add_mesh("Tri", &[primitive(&[("POSITION", positions)], None, None)]);
    }
    builder.to_glb()
}

#[test]
fn a_model_fills_the_stores_under_its_sub_asset_paths() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    std::fs::create_dir_all(root.join("models")).expect("folder");
    std::fs::write(root.join("models/crate.glb"), crate_model(4, 0.5, true)).expect("written");
    let mut stores = Stores::new(&device, &queue, &root);

    let model = stores.load(&device, &queue, "models/crate.glb");
    assert_eq!(model.error, None);
    assert_eq!(model.meshes.len(), 2);
    let quad = model.meshes[0].primitives[0].clone();
    let image = model.images[0];
    let material = model.materials[0].clone();
    assert_eq!(material.name.as_deref(), Some("Paint"));

    // The primitive resolves by its path, as a MeshInstance3D names it.
    let resolved = stores
        .meshes
        .resolve(&MeshPath::File(path("models/crate.glb#Mesh0/Primitive0")));
    assert!(!resolved.missing);
    assert_eq!(resolved.handle, quad.mesh);
    assert_eq!(
        stores.meshes.data(quad.mesh).map(|d| d.indices.len()),
        Some(6)
    );
    // The material is a surface material naming the model's image, which
    // `Textures` already holds: loading it by that path is a cache hit.
    let surface = stores
        .materials
        .get(material.handle)
        .and_then(|m| m.surface())
        .expect("a surface");
    let named: Vec<&AssetPath> = surface.textures.iter().collect();
    assert_eq!(named, vec![&path("models/crate.glb#Image0")]);
    assert_eq!(
        stores
            .textures
            .load(&device, &queue, &path("models/crate.glb#Image0")),
        image
    );
    assert_eq!(stores.textures.get(image).width(), 4);
    assert!(!stores.textures.is_broken(image));
    // And by path, as a MeshInstance3D's material field names it.
    assert_eq!(
        stores
            .materials
            .by_path_handle(&path("models/crate.glb#Material0")),
        Some(material.handle)
    );
}

#[test]
fn a_re_import_swaps_every_part_under_the_handles_it_had() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    let file = root.join("crate.glb");
    std::fs::write(&file, crate_model(4, 0.5, true)).expect("written");
    let mut stores = Stores::new(&device, &queue, &root);

    let before = stores.load(&device, &queue, "crate.glb");
    let quad = before.meshes[0].primitives[0].mesh;
    let triangle = before.meshes[1].primitives[0].mesh;
    let image = before.images[0];
    let material = before.materials[0].handle;
    let revision = stores.materials.get(material).expect("current").revision;

    // Saved again: a bigger image, another tint, the triangle gone.
    std::fs::write(&file, crate_model(8, 0.25, false)).expect("written");
    assert!(stores.reload(&device, &queue, "crate.glb"));
    let after = stores
        .models
        .get(
            stores
                .models
                .by_path_handle(&path("crate.glb"))
                .expect("loaded"),
        )
        .expect("current");
    assert_eq!(after.meshes[0].primitives[0].mesh, quad);
    assert_eq!(after.images[0], image);
    assert_eq!(after.materials[0].handle, material);
    assert_eq!(stores.textures.get(image).width(), 8);
    let m = stores.materials.get(material).expect("current");
    assert!(m.revision > revision, "its pipelines are made again");
    assert_eq!(
        m.surface().expect("a surface").standard.base_color,
        [0.25, 1.0, 1.0, 1.0]
    );
    // The primitive the file no longer has draws the magenta cube.
    assert!(stores.meshes.data(triangle).is_none());
    assert!(
        stores
            .meshes
            .resolve(&MeshPath::File(path("crate.glb#Mesh1/Primitive0")))
            .missing
    );

    // A re-import that is refused keeps everything.
    std::fs::write(&file, b"glTF\x02\x00\x00\x00\x04\x00\x00\x00").expect("written");
    assert!(stores.reload(&device, &queue, "crate.glb"));
    assert_eq!(stores.textures.get(image).width(), 8);
    assert!(stores.meshes.data(quad).is_some());
    // A file no model read is not a model's to reload.
    assert!(!stores.reload(&device, &queue, "other.glb"));
}

/// A triangle `size` across, its buffer kept beside the file: the JSON is
/// the same for every size, so only the buffer changes.
fn triangle_beside(size: f32) -> GltfBuilder {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0; 3], [size, 0.0, 0.0], [0.0, size, 0.0]]);
    let indices = builder.add_indices(&[0, 1, 2]);
    builder.add_mesh(
        "Tri",
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    );
    builder
}

#[test]
fn a_buffer_beside_the_model_reloads_it_and_a_refused_model_says_why() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    let small = triangle_beside(1.0);
    std::fs::write(root.join("q.bin"), small.bin()).expect("written");
    std::fs::write(root.join("q.gltf"), small.to_gltf_with_buffer_uri("q.bin")).expect("written");
    let mut stores = Stores::new(&device, &queue, &root);
    let loaded = stores.load(&device, &queue, "q.gltf");
    assert_eq!(loaded.error, None);
    let mesh = loaded.meshes[0].primitives[0].mesh;
    let width = |stores: &Stores| stores.meshes.bounds(mesh).expect("current").max.x;
    assert!((width(&stores) - 1.0).abs() < 1e-6);

    // The buffer rewritten, the file untouched: the new triangles, under
    // the handle the old ones had.
    std::fs::write(root.join("q.bin"), triangle_beside(3.0).bin()).expect("written");
    assert!(stores.reload(&device, &queue, "q.bin"));
    assert!((width(&stores) - 3.0).abs() < 1e-6);

    let mut draco = GltfBuilder::new();
    draco.add_quad(None);
    draco.require("KHR_draco_mesh_compression");
    std::fs::write(root.join("d.gltf"), draco.to_gltf()).expect("written");
    let refused = stores.load(&device, &queue, "d.gltf");
    let error = refused.error.clone().expect("refused");
    assert!(error.contains("Draco"), "{error}");
    assert!(refused.meshes.is_empty());
    assert!(
        stores
            .meshes
            .resolve(&MeshPath::File(path("d.gltf#Mesh0/Primitive0")))
            .missing
    );
}

#[test]
fn a_model_refused_for_a_missing_buffer_loads_when_the_buffer_appears() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    let builder = triangle_beside(2.0);
    std::fs::write(
        root.join("late.gltf"),
        builder.to_gltf_with_buffer_uri("late.data"),
    )
    .expect("written");
    let mut stores = Stores::new(&device, &queue, &root);
    assert!(stores.load(&device, &queue, "late.gltf").error.is_some());
    // Named even though missing, so a watcher passes it on.
    assert_eq!(
        stores.models.take_new_dependencies(),
        vec![path("late.data")]
    );
    assert!(
        stores.models.take_new_dependencies().is_empty(),
        "said once"
    );

    std::fs::write(root.join("late.data"), builder.bin()).expect("written");
    assert!(stores.reload(&device, &queue, "late.data"));
    let handle = stores
        .models
        .by_path_handle(&path("late.gltf"))
        .expect("loaded");
    let model = stores.models.get(handle).expect("current");
    assert_eq!(model.error, None);
    assert_eq!(model.meshes[0].primitives.len(), 1);
}
