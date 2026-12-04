//! A file's outline — its tree, its primitives and their materials — read
//! from the JSON alone, the same as a whole read gives, and refused for
//! what the JSON alone shows.

use fanalor_gltf::{outline, parse, GltfError, Limits, PrimitiveOutline};
use fanalor_testkit::gltf::{primitive, GltfBuilder};

fn no_files(uri: &str, _allowed: usize) -> Result<Vec<u8>, String> {
    panic!("nothing should be fetched, but {uri} was")
}

/// A crate of two primitives (a triangle, then a line the read leaves
/// out, then a quad on material 0) holding a lid.
fn crate_with_lid() -> GltfBuilder {
    let mut builder = GltfBuilder::new();
    let material = builder.add_material_json(r#"{"name":"Wood"}"#);
    let positions = builder.add_positions(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let indices = builder.add_indices(&[0, 1, 2]);
    let triangle = primitive(&[("POSITION", positions)], Some(indices), None);
    let line = r#"{"attributes":{"POSITION":0},"mode":1}"#.to_owned();
    let on_wood = primitive(&[("POSITION", positions)], Some(indices), Some(material));
    let body = builder.add_mesh("Body", &[triangle, line, on_wood]);
    let lid_mesh = builder.add_quad(None);
    let lid = builder.add_node_json(format!(r#"{{"name":"Lid","mesh":{lid_mesh}}}"#));
    builder.add_node_json(format!(
        r#"{{"name":"Crate","mesh":{body},"children":[{lid}],"translation":[0,1,0]}}"#
    ));
    builder
}

#[test]
fn an_outline_is_the_whole_reads_tree_and_primitives() {
    let glb = crate_with_lid().to_glb();
    let shape = outline(&glb, &Limits::DEFAULT).expect("outlined");
    let model = parse(&glb, &Limits::DEFAULT, &mut no_files).expect("read");

    assert_eq!(shape.nodes, model.nodes);
    assert_eq!(shape.roots, model.roots);
    assert_eq!(shape.meshes.len(), 2);
    // The line (primitive 1) is left out by both, so the indices skip it.
    assert_eq!(
        shape.meshes[0].primitives,
        vec![
            PrimitiveOutline {
                index: 0,
                material: None
            },
            PrimitiveOutline {
                index: 2,
                material: Some(0)
            },
        ]
    );
    let read: Vec<(usize, Option<usize>)> = model.meshes[0]
        .primitives
        .iter()
        .map(|p| (p.index, p.material))
        .collect();
    assert_eq!(read, vec![(0, None), (2, Some(0))]);
    assert_eq!(shape.materials, vec![Some("Wood".to_owned())]);
    assert_eq!(shape.meshes[0].name.as_deref(), Some("Body"));
}

#[test]
fn an_outline_never_reads_a_buffer() {
    // The buffer is a file that does not exist: a whole read is refused
    // for it, the outline does not ask.
    let gltf = crate_with_lid().to_gltf_with_buffer_uri("missing.bin");
    let shape = outline(gltf.as_bytes(), &Limits::DEFAULT).expect("outlined");
    assert_eq!(shape.nodes.len(), 3);

    let refused = parse(gltf.as_bytes(), &Limits::DEFAULT, &mut |_, _| {
        Err("no such file".to_owned())
    });
    assert!(refused.is_err());
}

#[test]
fn an_outline_refuses_what_the_json_shows() {
    let mut draco = crate_with_lid();
    draco.require("KHR_draco_mesh_compression");
    match outline(&draco.to_glb(), &Limits::DEFAULT) {
        Err(GltfError::RequiredExtensions(names)) => {
            assert!(names[0].contains("Draco"), "{names:?}")
        }
        other => panic!("expected a refusal, got {other:?}"),
    }

    let few_nodes = Limits {
        nodes: 2,
        ..Limits::DEFAULT
    };
    assert!(matches!(
        outline(&crate_with_lid().to_glb(), &few_nodes),
        Err(GltfError::OverCap {
            size: 3,
            cap: 2,
            ..
        })
    ));

    let mut looped = GltfBuilder::new();
    looped.add_node_json(r#"{"name":"A","children":[1]}"#);
    looped.add_node_json(r#"{"name":"B","children":[0]}"#);
    assert!(matches!(
        outline(looped.to_gltf().as_bytes(), &Limits::DEFAULT),
        Err(GltfError::Nodes(_))
    ));
}
