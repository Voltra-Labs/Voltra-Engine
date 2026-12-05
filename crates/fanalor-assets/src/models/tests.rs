//! A model prepared on the CPU: read through the funnel, its parts named
//! by sub-asset paths, files beside it confined to the root.

use fanalor_gltf::Limits;
use fanalor_render::texture::decode_image;
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::{jpeg_bytes, png_bytes, scratch_root};

use super::prepare::prepare;
use crate::path::AssetPath;

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

fn write(root: &std::path::Path, name: &str, bytes: &[u8]) {
    let at = root.join(name);
    std::fs::create_dir_all(at.parent().expect("a folder")).expect("folder");
    std::fs::write(at, bytes).expect("written");
}

#[test]
fn a_glb_of_two_meshes_becomes_primitives_and_materials_by_label() {
    let root = scratch_root();
    let mut builder = GltfBuilder::new();
    let red = builder.add_material_json(
        r#"{"name":"Red","pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1]}}"#,
    );
    builder.add_quad(Some(red));
    let positions = builder.add_positions(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    builder.add_mesh("Tri", &[primitive(&[("POSITION", positions)], None, None)]);
    write(&root, "models/two.glb", &builder.to_glb());

    let prepared = prepare(&root, &path("models/two.glb"), &Limits::DEFAULT).expect("read");
    assert_eq!(prepared.meshes.len(), 2);
    let quad = &prepared.meshes[0].1[0];
    assert_eq!(quad.path.as_str(), "models/two.glb#Mesh0/Primitive0");
    assert_eq!(quad.data.vertices.len(), 4);
    assert_eq!(
        quad.material.as_ref().map(AssetPath::as_str),
        Some("models/two.glb#Material0")
    );
    let tri = &prepared.meshes[1].1[0];
    assert_eq!(tri.path.as_str(), "models/two.glb#Mesh1/Primitive0");
    assert_eq!(tri.material, None);
    let (name, at, file) = &prepared.materials[0];
    assert_eq!(name.as_deref(), Some("Red"));
    assert_eq!(at.as_str(), "models/two.glb#Material0");
    assert_eq!(file.standard.base_color, [1.0, 0.0, 0.0, 1.0]);
    assert!(prepared.dependencies.is_empty());
}

#[test]
fn a_gltf_with_a_bin_and_a_texture_beside_it_names_both_under_the_root() {
    let root = scratch_root();
    let mut builder = GltfBuilder::new();
    let image = builder.add_image_uri("../textures/wood%20grain.png");
    let texture = builder.add_texture(image);
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}},
        "normalTexture":{{"index":{texture},"scale":0.5}}}}"#
    ));
    builder.add_quad(Some(material));
    write(&root, "models/crate.bin", builder.bin());
    write(
        &root,
        "models/crate.gltf",
        builder.to_gltf_with_buffer_uri("crate.bin").as_bytes(),
    );

    let prepared = prepare(&root, &path("models/crate.gltf"), &Limits::DEFAULT).expect("read");
    assert_eq!(prepared.dependencies, vec![path("models/crate.bin")]);
    assert_eq!(prepared.images.len(), 1);
    let (at, decoded) = &prepared.images[0];
    assert_eq!(at.as_str(), "textures/wood grain.png");
    assert!(
        decoded.is_none(),
        "a file beside the model is Textures' to load"
    );
    let standard = &prepared.materials[0].2.standard;
    assert_eq!(standard.base_color_texture, "textures/wood grain.png");
    assert_eq!(standard.normal_texture, "textures/wood grain.png");
    assert_eq!(standard.normal_scale, 0.5);
}

#[test]
fn a_uri_escaping_the_root_refuses_the_model() {
    let root = scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    write(
        &root,
        "models/sneaky.gltf",
        builder
            .to_gltf_with_buffer_uri("../../outside.bin")
            .as_bytes(),
    );
    let e = prepare(&root, &path("models/sneaky.gltf"), &Limits::DEFAULT)
        .expect_err("refused")
        .reason;
    assert!(e.contains("buffer 0's URI \"../../outside.bin\""), "{e}");
    assert!(e.contains("escapes the asset root"), "{e}");

    let mut builder = GltfBuilder::new();
    let image = builder.add_image_uri("../../../etc/passwd");
    let texture = builder.add_texture(image);
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}}}}"#
    ));
    builder.add_quad(Some(material));
    write(&root, "models/peek.gltf", builder.to_gltf().as_bytes());
    let e = prepare(&root, &path("models/peek.gltf"), &Limits::DEFAULT)
        .expect_err("refused")
        .reason;
    assert!(e.contains("image 0's URI"), "{e}");
    assert!(e.contains("escapes the asset root"), "{e}");
}

#[test]
fn embedded_png_and_jpeg_images_decode_under_their_labels() {
    let root = scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_image_bytes(&png_bytes(2, 2, [10, 20, 30, 255]), "image/png");
    builder.add_image_bytes(&jpeg_bytes(8, 8, [200, 100, 50]), "image/jpeg");
    builder.add_image_bytes(b"not an image", "image/webp");
    builder.add_quad(None);
    write(&root, "m.glb", &builder.to_glb());

    let prepared = prepare(&root, &path("m.glb"), &Limits::DEFAULT).expect("read");
    // Kept encoded, decoded one at a time as the model is installed.
    let decoded = |i: usize| decode_image(prepared.images[i].1.as_ref().expect("embedded"));
    assert_eq!(prepared.images[0].0.as_str(), "m.glb#Image0");
    let png = decoded(0).expect("a PNG");
    assert_eq!(&png.rgba[..4], &[10, 20, 30, 255]);
    let jpeg = decoded(1).expect("a JPEG");
    assert_eq!((jpeg.width, jpeg.height), (8, 8));
    assert!(jpeg.rgba[0].abs_diff(200) <= 3);
    // An image that will not decode is the checker's to draw, not a
    // refusal: the model still loads.
    assert!(decoded(2).is_err());
}

#[test]
fn a_model_in_a_mounted_pack_is_read_with_no_disk() {
    // The web build's funnel: every byte from a pack mounted in memory.
    let root = std::env::temp_dir().join(format!("fanalor-model-pack-{}", std::process::id()));
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    crate::fs::mount(
        &root,
        [
            (
                "models/q.gltf".to_owned(),
                builder.to_gltf_with_buffer_uri("q.bin").into_bytes(),
            ),
            ("models/q.bin".to_owned(), builder.bin().to_vec()),
        ],
    );
    let prepared = prepare(&root, &path("models/q.gltf"), &Limits::DEFAULT);
    crate::fs::unmount(&root);
    let prepared = prepared.expect("read from the pack");
    assert_eq!(prepared.meshes[0].1[0].data.indices.len(), 6);
    assert!(!root.exists(), "nothing was on disk");
}

#[test]
fn a_file_over_the_caps_or_requiring_draco_is_refused_with_its_reason() {
    let root = scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    builder.require("KHR_draco_mesh_compression");
    write(&root, "draco.gltf", builder.to_gltf().as_bytes());
    let e = prepare(&root, &path("draco.gltf"), &Limits::DEFAULT).expect_err("refused");
    assert!(e.reason.contains("Draco"), "{}", e.reason);

    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    write(&root, "big.gltf", builder.to_gltf().as_bytes());
    let tight = Limits {
        accessor_elements: 3,
        ..Limits::DEFAULT
    };
    let e = prepare(&root, &path("big.gltf"), &tight).expect_err("refused");
    assert!(e.reason.contains("over the cap of 3"), "{}", e.reason);
    let e = prepare(&root, &path("missing.glb"), &Limits::DEFAULT).expect_err("refused");
    assert!(e.reason.contains("cannot be read"), "{}", e.reason);
    // Over the file cap: refused from its size, before it is read.
    let small = Limits {
        file_bytes: 32,
        ..Limits::DEFAULT
    };
    let e = prepare(&root, &path("big.gltf"), &small).expect_err("refused");
    assert!(e.reason.contains("over the 32 it may be"), "{}", e.reason);
}

#[test]
fn a_missing_buffer_refuses_the_model_and_is_still_its_dependency() {
    let root = scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    write(
        &root,
        "models/later.gltf",
        builder.to_gltf_with_buffer_uri("later.data").as_bytes(),
    );
    let e = prepare(&root, &path("models/later.gltf"), &Limits::DEFAULT).expect_err("refused");
    assert!(e.reason.contains("cannot be read"), "{}", e.reason);
    assert_eq!(e.dependencies, vec![path("models/later.data")]);

    // A buffer over what is left of the buffer cap is refused from its
    // size, never read whole.
    write(&root, "models/later.data", &vec![0; 4096]);
    let small = Limits {
        buffer_bytes: 1024,
        ..Limits::DEFAULT
    };
    let e = prepare(&root, &path("models/later.gltf"), &small).expect_err("refused");
    assert!(
        e.reason.contains("4096 bytes, over the 1024"),
        "{}",
        e.reason
    );
}
