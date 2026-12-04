//! Files written by the tests themselves — a triangle with a `data:`
//! buffer, a `.glb` of two meshes, a textured quad, and the files that
//! must be refused — read, or refused with the reason a person can act on.

use fanalor_gltf::{
    parse, AlphaMode, GltfError, ImageSource, LightKind, Limits, Model, Projection,
};
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::png_bytes;

fn no_files(uri: &str, _allowed: usize) -> Result<Vec<u8>, String> {
    panic!("nothing should be fetched, but {uri} was")
}

fn read(bytes: &[u8]) -> Result<Model, GltfError> {
    parse(bytes, &Limits::DEFAULT, &mut no_files)
}

fn triangle(builder: &mut GltfBuilder) -> usize {
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let indices = builder.add_indices(&[0, 1, 2]);
    builder.add_mesh(
        "Triangle",
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    )
}

#[test]
fn a_triangle_with_a_data_buffer_is_read_and_lit_flat() {
    let mut builder = GltfBuilder::new();
    let mesh = triangle(&mut builder);
    builder.add_node_json(format!(
        r#"{{"name":"Tri","mesh":{mesh},"translation":[1,2,3]}}"#
    ));
    let model = read(builder.to_gltf().as_bytes()).expect("read");

    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].name.as_deref(), Some("Triangle"));
    let p = &model.meshes[0].primitives[0];
    assert_eq!(p.positions.len(), 3);
    assert_eq!(p.indices, vec![0, 1, 2]);
    assert_eq!(p.material, None);
    // No NORMAL: flat, facing +Z for this counter-clockwise triangle.
    for n in &p.normals {
        assert!((n[2] - 1.0).abs() < 1e-6, "{n:?}");
    }
    assert_eq!(p.uvs, vec![[0.0, 0.0]; 3]);
    assert_eq!(p.tangents.len(), 3);
    assert_eq!(model.roots, vec![0]);
    assert_eq!(model.nodes[0].translation, [1.0, 2.0, 3.0]);
    assert_eq!(model.nodes[0].rotation, [0.0, 0.0, 0.0, 1.0]);
    assert!(model.warnings.is_empty(), "{:?}", model.warnings);
}

#[test]
fn a_glb_with_two_meshes_reads_both_and_their_tree() {
    let mut builder = GltfBuilder::new();
    let first = triangle(&mut builder);
    let second = builder.add_quad(None);
    let child = builder.add_node_json(format!(r#"{{"name":"Lid","mesh":{second}}}"#));
    builder.add_node_json(format!(
        r#"{{"name":"Crate","mesh":{first},"children":[{child}],"scale":[2,2,2]}}"#
    ));
    let glb = builder.to_glb();
    assert!(glb.starts_with(b"glTF"));
    let model = read(&glb).expect("read");

    assert_eq!(model.meshes.len(), 2);
    assert_eq!(model.meshes[1].name.as_deref(), Some("Quad"));
    assert_eq!(model.meshes[1].primitives[0].indices.len(), 6);
    // Two quad nodes (the builder's own and "Lid") plus "Crate".
    let crate_node = model
        .nodes
        .iter()
        .position(|n| n.name.as_deref() == Some("Crate"))
        .expect("Crate");
    assert_eq!(model.nodes[crate_node].children, vec![child]);
    assert_eq!(model.nodes[crate_node].scale, [2.0; 3]);
    assert!(model.roots.contains(&crate_node));
    assert!(!model.roots.contains(&child));
}

#[test]
fn a_textured_quad_names_its_embedded_image_and_gets_tangents() {
    let mut builder = GltfBuilder::new();
    let png = png_bytes(2, 2, [200, 100, 50, 255]);
    let image = builder.add_image_bytes(&png, "image/png");
    let texture = builder.add_texture(image);
    builder.uses("KHR_materials_unlit");
    builder.uses("KHR_texture_transform");
    let material = builder.add_material_json(format!(
        r#"{{"name":"Painted","pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture},
        "extensions":{{"KHR_texture_transform":{{"offset":[0.5,0],"scale":[2,2]}}}}}},
        "metallicFactor":0.0}},"alphaMode":"MASK","alphaCutoff":0.25,"doubleSided":true,
        "extensions":{{"KHR_materials_unlit":{{}}}}}}"#
    ));
    builder.add_quad(Some(material));
    let model = read(builder.to_gltf().as_bytes()).expect("read");

    assert_eq!(model.images.len(), 1);
    assert_eq!(
        model.images[0].source,
        ImageSource::Embedded {
            bytes: png,
            mime_type: Some("image/png".to_owned())
        }
    );
    let m = &model.materials[0];
    assert_eq!(m.name.as_deref(), Some("Painted"));
    assert_eq!(m.base_color_texture.map(|t| t.image), Some(0));
    assert_eq!(m.metallic, 0.0);
    assert_eq!(m.alpha, AlphaMode::Mask(0.25));
    assert!(m.double_sided && m.unlit);
    assert_eq!(m.uv_transform.offset, [0.5, 0.0]);
    assert_eq!(m.uv_transform.scale, [2.0, 2.0]);

    let p = &model.meshes[0].primitives[0];
    assert_eq!(p.material, Some(0));
    // Generated MikkTSpace tangents against the reference: +X along U,
    // bitangent up the image (w = +1), within 1e-4.
    for t in &p.tangents {
        let reference = [1.0, 0.0, 0.0, 1.0];
        assert!(
            t.iter().zip(reference).all(|(a, b)| (a - b).abs() <= 1e-4),
            "{t:?}"
        );
    }
}

#[test]
fn a_bad_index_is_refused_with_the_index_and_the_vertex_count() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let indices = builder.add_indices(&[0, 1, 7]);
    builder.add_mesh(
        "Bad",
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    );
    let e = read(builder.to_gltf().as_bytes()).expect_err("refused");
    assert_eq!(
        e,
        GltfError::IndexOutOfRange {
            mesh: 0,
            primitive: 0,
            index: 7,
            vertices: 3
        }
    );
    assert!(e
        .to_string()
        .contains("index 7 is past the last of 3 vertices"));
}

#[test]
fn an_accessor_reaching_past_its_buffer_view_is_refused() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    // 1000 positions over a view holding 3.
    let oversized = builder.add_accessor_json(
        r#"{"bufferView":0,"componentType":5126,"count":1000,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}"#,
    );
    builder.add_mesh(
        "Oversized",
        &[primitive(&[("POSITION", oversized)], None, None)],
    );
    let _ = positions;
    let e = read(builder.to_gltf().as_bytes()).expect_err("refused");
    match &e {
        GltfError::Accessor { accessor, reason } => {
            assert_eq!(*accessor, oversized);
            assert!(reason.contains("1000 elements"), "{reason}");
            assert!(
                reason.contains("reach past buffer view 0's 36 bytes"),
                "{reason}"
            );
        }
        other => panic!("{other}"),
    }
}

#[test]
fn sizes_over_the_caps_are_refused() {
    // The accessor's count is refused before it is read; the file's size
    // before it is parsed; the buffers' declared total before any fetch.
    let mut builder = GltfBuilder::new();
    let mesh = triangle(&mut builder);
    builder.add_node_json(format!(r#"{{"mesh":{mesh}}}"#));
    let gltf = builder.to_gltf();
    let tight = Limits {
        accessor_elements: 2,
        ..Limits::DEFAULT
    };
    let e = parse(gltf.as_bytes(), &tight, &mut no_files).expect_err("refused");
    assert_eq!(
        e,
        GltfError::OverCap {
            what: "accessor 0".to_owned(),
            size: 3,
            cap: 2,
            unit: "elements"
        }
    );
    let small = Limits {
        file_bytes: 16,
        ..Limits::DEFAULT
    };
    let e = parse(gltf.as_bytes(), &small, &mut no_files).expect_err("refused");
    assert!(e.to_string().contains("the file is"), "{e}");
    let buffers = Limits {
        buffer_bytes: 8,
        ..Limits::DEFAULT
    };
    let e = parse(gltf.as_bytes(), &buffers, &mut no_files).expect_err("refused");
    assert!(e.to_string().contains("the buffers together"), "{e}");
}

#[test]
fn a_file_requiring_draco_is_refused_naming_it() {
    let mut builder = GltfBuilder::new();
    triangle(&mut builder);
    builder.require("KHR_draco_mesh_compression");
    builder.require("KHR_texture_transform");
    let e = read(builder.to_gltf().as_bytes()).expect_err("refused");
    assert_eq!(
        e,
        GltfError::RequiredExtensions(vec![
            "Draco mesh compression (KHR_draco_mesh_compression)".to_owned()
        ])
    );
    assert!(e.to_string().contains("requires Draco"), "{e}");
}

#[test]
fn a_scheme_is_refused_before_anything_is_fetched_and_a_fetch_refusal_is_the_reason() {
    let mut builder = GltfBuilder::new();
    triangle(&mut builder);
    let mut asked = Vec::new();
    let mut fetch = |uri: &str, _allowed: usize| {
        asked.push(uri.to_owned());
        Err::<Vec<u8>, _>("it escapes the asset root".to_owned())
    };
    let web = builder.to_gltf_with_buffer_uri("https://example.com/a.bin");
    let e = parse(web.as_bytes(), &Limits::DEFAULT, &mut fetch).expect_err("refused");
    assert!(e.to_string().contains("`https:` scheme"), "{e}");
    let up = builder.to_gltf_with_buffer_uri("../../secret.bin");
    let e = parse(up.as_bytes(), &Limits::DEFAULT, &mut fetch).expect_err("refused");
    assert_eq!(
        e,
        GltfError::Uri {
            what: "buffer 0".to_owned(),
            uri: "../../secret.bin".to_owned(),
            reason: "it escapes the asset root".to_owned()
        }
    );
    assert_eq!(asked, vec!["../../secret.bin".to_owned()]);
}

#[test]
fn an_external_buffer_is_fetched_and_a_short_one_refused() {
    let mut builder = GltfBuilder::new();
    let mesh = triangle(&mut builder);
    builder.add_node_json(format!(r#"{{"mesh":{mesh}}}"#));
    let bin = builder.bin().to_vec();
    let gltf = builder.to_gltf_with_buffer_uri("crate%20data.bin");
    let model = parse(gltf.as_bytes(), &Limits::DEFAULT, &mut |uri, allowed| {
        assert_eq!(uri, "crate data.bin");
        assert_eq!(allowed, Limits::DEFAULT.buffer_bytes, "nothing read yet");
        Ok(bin.clone())
    })
    .expect("read");
    assert_eq!(model.meshes[0].primitives[0].positions.len(), 3);
    let e = parse(gltf.as_bytes(), &Limits::DEFAULT, &mut |_, _| {
        Ok(vec![0; 4])
    })
    .expect_err("short");
    assert!(
        matches!(e, GltfError::BufferTooShort { actual: 4, .. }),
        "{e}"
    );
}

#[test]
fn colours_extra_uvs_and_morph_targets_are_warned_once_each_and_ignored() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let colors = builder.add_vec4(&[[1.0; 4]; 3]);
    let uv = builder.add_vec2(&[[0.0; 2]; 3]);
    let offsets = builder.add_vec3(&[[0.0; 3]; 3]);
    let with_extras = || {
        let mut p = primitive(
            &[
                ("POSITION", positions),
                ("COLOR_0", colors),
                ("TEXCOORD_1", uv),
            ],
            None,
            None,
        );
        p.pop();
        p.push_str(&format!(r#","targets":[{{"POSITION":{offsets}}}]}}"#));
        p
    };
    builder.add_mesh("Extras", &[with_extras(), with_extras()]);
    let model = read(builder.to_gltf().as_bytes()).expect("read");
    assert_eq!(model.meshes[0].primitives.len(), 2);
    assert_eq!(model.warnings.len(), 3, "{:?}", model.warnings);
    assert!(model
        .warnings
        .iter()
        .any(|w| w.starts_with("COLOR_0") && w.ends_with("(2×)")));
    assert!(model.warnings.iter().any(|w| w.starts_with("TEXCOORD_1")));
    assert!(model
        .warnings
        .iter()
        .any(|w| w.starts_with("morph targets")));
}

#[test]
fn a_cut_glb_header_and_a_looping_tree_are_refused_not_panicked_on() {
    let mut glb = b"glTF".to_vec();
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&4u32.to_le_bytes());
    let e = read(&glb).expect_err("refused");
    assert!(e.to_string().contains("declares 4 bytes"), "{e}");
    assert!(read(b"glTF\x02").is_err());
    assert!(read(b"{not json").is_err());

    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"children":[1]}"#);
    builder.add_node_json(r#"{"children":[0]}"#);
    let e = read(builder.to_gltf().as_bytes()).expect_err("refused");
    assert!(matches!(e, GltfError::Nodes(_)), "{e}");
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"children":[2]}"#);
    builder.add_node_json(r#"{"children":[2]}"#);
    builder.add_node_json("{}");
    let e = read(builder.to_gltf().as_bytes()).expect_err("refused");
    assert!(e.to_string().contains("two parents"), "{e}");
}

#[test]
fn cameras_and_lights_are_read_in_the_files_units() {
    let gltf = r#"{
        "asset": {"version": "2.0"},
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": {"KHR_lights_punctual": {"lights": [
            {"type": "spot", "intensity": 800, "color": [1, 0.5, 0],
             "spot": {"innerConeAngle": 0.2, "outerConeAngle": 0.6}, "range": 12},
            {"type": "directional", "intensity": 3}
        ]}},
        "cameras": [{"type": "perspective", "perspective": {"yfov": 0.8, "znear": 0.1}}],
        "nodes": [
            {"name": "Eye", "camera": 0, "rotation": [0, 0.7071068, 0, 0.7071068]},
            {"name": "Lamp", "extensions": {"KHR_lights_punctual": {"light": 0}}}
        ],
        "scenes": [{"nodes": [0, 1]}]
    }"#;
    let model = read(gltf.as_bytes()).expect("read");
    assert_eq!(model.cameras.len(), 1);
    assert_eq!(
        model.cameras[0].projection,
        Projection::Perspective {
            yfov: 0.8,
            znear: 0.1,
            zfar: None,
            aspect_ratio: None
        }
    );
    assert_eq!(model.lights.len(), 2);
    assert_eq!(
        model.lights[0].kind,
        LightKind::Spot {
            inner_cone_angle: 0.2,
            outer_cone_angle: 0.6
        }
    );
    assert_eq!(model.lights[0].intensity, 800.0);
    assert_eq!(model.lights[0].range, Some(12.0));
    assert_eq!(model.lights[1].kind, LightKind::Directional);
    assert_eq!(model.nodes[0].camera, Some(0));
    assert_eq!(model.nodes[1].light, Some(0));
    assert_eq!(model.roots, vec![0, 1]);
}
