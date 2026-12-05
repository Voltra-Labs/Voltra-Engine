//! The running totals and count caps a file is held to: a file that names
//! a large thing many times — one accessor read by every primitive, one
//! `.bin` named by every buffer, one view by every image — is refused once
//! the total passes its cap, not read that many times.
//!
//! An accessor with no buffer view (and not sparse) never reaches the
//! reader: `gltf`'s validation refuses it as missing data, pinned below.

use base64::Engine;
use fanalor_gltf::{parse, GltfError, Limits, Model};
use fanalor_testkit::gltf::{primitive, GltfBuilder};

fn no_files(uri: &str, _allowed: usize) -> Result<Vec<u8>, String> {
    panic!("nothing should be fetched, but {uri} was")
}

fn read_with(bytes: &[u8], limits: Limits) -> Result<Model, GltfError> {
    parse(bytes, &limits, &mut no_files)
}

fn over_cap(e: &GltfError, named: &str) {
    match e {
        GltfError::OverCap { what, .. } => assert_eq!(what, named, "{e}"),
        other => panic!("not over a cap: {other}"),
    }
}

#[test]
fn a_viewless_accessor_is_refused_as_missing_data() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_accessor_json(
        r#"{"componentType":5126,"count":16000000,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}"#,
    );
    let one = primitive(&[("POSITION", positions)], None, None);
    builder.add_mesh("Many", &vec![one; 64]);
    let e = read_with(builder.to_gltf().as_bytes(), Limits::DEFAULT).expect_err("refused");
    assert!(
        matches!(&e, GltfError::Malformed(m) if m.contains("bufferView: Missing data")),
        "{e}"
    );
}

#[test]
fn an_accessor_read_by_many_primitives_is_charged_each_time() {
    let limits = Limits {
        vertices: 3_000,
        ..Limits::DEFAULT
    };
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&vec![[0.0, 0.0, 0.0]; 900]);
    let once = primitive(&[("POSITION", positions)], None, None);
    builder.add_mesh("Once", std::slice::from_ref(&once));
    // 900 read + 900 unwelded for flat normals: under 3 000.
    let model = read_with(builder.to_gltf().as_bytes(), limits).expect("read");
    assert_eq!(model.meshes[0].primitives[0].positions.len(), 900);

    // The same accessor read by a second primitive is charged again.
    builder.add_mesh("Twice", &[once.clone(), once]);
    let e = read_with(builder.to_gltf().as_bytes(), limits).expect_err("refused");
    over_cap(&e, "the vertices together");
}

#[test]
fn an_attribute_longer_than_position_is_refused_before_it_is_read() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let normals = builder.add_vec3(&vec![[0.0, 0.0, 1.0]; 300]);
    builder.add_mesh(
        "Lopsided",
        &[primitive(
            &[("POSITION", positions), ("NORMAL", normals)],
            None,
            None,
        )],
    );
    let e = read_with(builder.to_gltf().as_bytes(), Limits::DEFAULT).expect_err("refused");
    assert!(
        e.to_string()
            .contains("NORMAL has 300 elements; POSITION has 3"),
        "{e}"
    );
}

#[test]
fn a_strips_list_is_charged_against_the_indices() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ]);
    builder.add_mesh(
        "Strip",
        &[format!(
            r#"{{"attributes":{{"POSITION":{positions}}},"mode":5}}"#
        )],
    );
    let gltf = builder.to_gltf();
    // Four made for the unindexed strip, then its two triangles' six.
    let exact = Limits {
        indices: 10,
        ..Limits::DEFAULT
    };
    let model = read_with(gltf.as_bytes(), exact).expect("read");
    assert_eq!(model.meshes[0].primitives[0].indices.len(), 6);
    let tight = Limits {
        indices: 9,
        ..Limits::DEFAULT
    };
    let e = read_with(gltf.as_bytes(), tight).expect_err("refused");
    over_cap(&e, "the indices together");
}

/// A document of `count` buffers, each a byte of `a.bin`.
fn buffers_naming_one_file(count: usize) -> String {
    let buffers = vec![r#"{"uri":"a.bin","byteLength":1}"#; count].join(",");
    format!(r#"{{"asset":{{"version":"2.0"}},"buffers":[{buffers}]}}"#)
}

#[test]
fn a_file_named_by_many_buffers_is_fetched_once_and_charged_as_read() {
    let gltf = buffers_naming_one_file(10);
    let mut asked = Vec::new();
    let mut fetch = |uri: &str, allowed: usize| {
        asked.push(allowed);
        assert_eq!(uri, "a.bin");
        Ok(vec![7; 50])
    };
    parse(gltf.as_bytes(), &Limits::DEFAULT, &mut fetch).expect("read");
    assert_eq!(asked, vec![Limits::DEFAULT.buffer_bytes], "fetched once");

    // A fetch that hands back more than it was allowed is refused anyway.
    let small = Limits {
        buffer_bytes: 40,
        ..Limits::DEFAULT
    };
    let mut fetch = |_: &str, allowed: usize| {
        assert_eq!(allowed, 40);
        Ok(vec![7; 50])
    };
    let e = parse(gltf.as_bytes(), &small, &mut fetch).expect_err("refused");
    over_cap(&e, "the buffers read");

    let few = Limits {
        buffers: 5,
        ..Limits::DEFAULT
    };
    let e = read_with(gltf.as_bytes(), few).expect_err("refused");
    over_cap(&e, "the buffer count");
}

#[test]
fn images_sharing_one_view_are_each_charged() {
    let data = base64::engine::general_purpose::STANDARD.encode([0u8; 100]);
    let images = |count: usize| {
        let images = vec![r#"{"bufferView":0,"mimeType":"image/png"}"#; count].join(",");
        format!(
            r#"{{"asset":{{"version":"2.0"}},
            "buffers":[{{"uri":"data:application/octet-stream;base64,{data}","byteLength":100}}],
            "bufferViews":[{{"buffer":0,"byteLength":100}}],"images":[{images}]}}"#
        )
    };
    let limits = Limits {
        image_bytes: 250,
        ..Limits::DEFAULT
    };
    let model = read_with(images(2).as_bytes(), limits).expect("read");
    assert_eq!(model.images.len(), 2);
    let e = read_with(images(3).as_bytes(), limits).expect_err("refused");
    over_cap(&e, "the embedded images");
}

#[test]
fn the_json_and_the_counts_are_capped() {
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    let small_json = Limits {
        json_bytes: 64,
        ..Limits::DEFAULT
    };
    for file in [builder.to_gltf().into_bytes(), builder.to_glb()] {
        let e = read_with(&file, small_json).expect_err("refused");
        over_cap(&e, "the JSON");
    }
    let no_accessors = Limits {
        accessors: 0,
        ..Limits::DEFAULT
    };
    let e = read_with(builder.to_gltf().as_bytes(), no_accessors).expect_err("refused");
    over_cap(&e, "the accessor count");
}

#[test]
fn a_root_listed_twice_is_one_root() {
    let gltf = r#"{"asset":{"version":"2.0"},"nodes":[{}],"scenes":[{"nodes":[0,0]}],"scene":0}"#;
    let model = read_with(gltf.as_bytes(), Limits::DEFAULT).expect("read");
    assert_eq!(model.roots, vec![0]);
}

#[test]
fn uvs_that_are_not_numbers_read_as_zero_and_are_warned_about() {
    let mut builder = GltfBuilder::new();
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let uvs = builder.add_vec2(&[[f32::NAN, 0.5], [1.0, 0.0], [0.0, f32::INFINITY]]);
    builder.add_mesh(
        "Odd",
        &[primitive(
            &[("POSITION", positions), ("TEXCOORD_0", uvs)],
            None,
            None,
        )],
    );
    let model = read_with(builder.to_gltf().as_bytes(), Limits::DEFAULT).expect("read");
    let p = &model.meshes[0].primitives[0];
    assert!(p.uvs.iter().flatten().all(|c| c.is_finite()));
    assert!(p.tangents.iter().flatten().all(|c| c.is_finite()));
    assert!(
        model
            .warnings
            .iter()
            .any(|w| w.starts_with("TEXCOORD_0 values") && w.ends_with("(2×)")),
        "{:?}",
        model.warnings
    );
}

/// A chain of `depth` nodes, each the only child of the one before, every
/// one named `name`.
fn chain(depth: usize, name: &str) -> GltfBuilder {
    let mut builder = GltfBuilder::new();
    for n in 0..depth {
        let children = if n + 1 < depth {
            format!(r#","children":[{}]"#, n + 1)
        } else {
            String::new()
        };
        builder.add_node_json(format!(r#"{{"name":"{name}"{children}}}"#));
    }
    builder
}

#[test]
fn a_tree_deeper_than_its_cap_is_refused_and_one_at_it_read() {
    let limits = Limits {
        node_depth: 8,
        ..Limits::DEFAULT
    };
    let model = read_with(chain(8, "Bone").to_gltf().as_bytes(), limits).expect("read");
    assert_eq!(model.nodes.len(), 8);
    let e = read_with(chain(9, "Bone").to_gltf().as_bytes(), limits).expect_err("refused");
    assert!(
        matches!(
            &e,
            GltfError::OverCap {
                size: 9,
                cap: 8,
                unit: "levels",
                ..
            }
        ),
        "{e}"
    );
}

#[test]
fn a_node_name_longer_than_its_cap_is_refused() {
    let limits = Limits {
        node_name_bytes: 16,
        ..Limits::DEFAULT
    };
    read_with(chain(2, &"x".repeat(16)).to_gltf().as_bytes(), limits).expect("at the cap");
    let e = read_with(chain(2, &"x".repeat(17)).to_gltf().as_bytes(), limits).expect_err("refused");
    over_cap(&e, "node 0's name");
}

#[test]
fn a_rotation_with_no_direction_is_the_identity_and_warned_about() {
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"name":"Zero","rotation":[0,0,0,0]}"#);
    builder.add_node_json(r#"{"name":"Long","rotation":[0,0,0,2]}"#);
    builder.add_node_json(r#"{"name":"Flat","matrix":[0,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]}"#);
    let model = read_with(builder.to_gltf().as_bytes(), Limits::DEFAULT).expect("read");
    assert_eq!(model.nodes[0].rotation, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(model.nodes[1].rotation, [0.0, 0.0, 0.0, 1.0], "made unit");
    assert_eq!(model.nodes[2].rotation, [0.0, 0.0, 0.0, 1.0]);
    assert!(
        model.warnings.iter().any(|w| w.contains("not rotated")),
        "{:?}",
        model.warnings
    );
}
