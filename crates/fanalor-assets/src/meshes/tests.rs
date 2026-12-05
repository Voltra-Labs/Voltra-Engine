use super::*;

#[test]
fn a_builtin_resolves_to_its_mesh_and_a_file_to_the_magenta_cube() {
    let mut meshes = Meshes::new();
    let sphere = meshes.resolve(&MeshPath::Builtin(BuiltinMesh::Sphere));
    assert!(!sphere.missing);
    assert_eq!(sphere.handle, meshes.builtin(BuiltinMesh::Sphere));
    let file = MeshPath::File(AssetPath::new("models/crate.glb").expect("a path"));
    let missing = meshes.resolve(&file);
    assert!(missing.missing);
    assert_eq!(missing.handle, meshes.builtin(BuiltinMesh::Cube));
    // Said once, however often asked.
    meshes.resolve(&file);
    assert_eq!(meshes.warned.len(), 1);
    let bounds = meshes.bounds(sphere.handle).expect("current");
    assert!((bounds.max.y - 0.5).abs() < 1e-5);
    assert!(meshes.gpu(sphere.handle).is_none(), "not uploaded yet");
}

#[test]
fn a_model_primitive_resolves_keeps_its_handle_when_replaced_and_goes_when_removed() {
    let mut meshes = Meshes::new();
    let path = AssetPath::new("models/crate.glb#Mesh0/Primitive0").expect("a path");
    let triangle = |x: f32| MeshData3D {
        vertices: [[0.0, 0.0], [x, 0.0], [0.0, 1.0]]
            .map(|[px, py]| fanalor_render::render3d::Vertex3D {
                position: [px, py, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .to_vec(),
        indices: vec![0, 1, 2],
    };
    let handle = meshes.insert_file(&path, triangle(1.0)).expect("drawable");
    let resolved = meshes.resolve(&MeshPath::File(path.clone()));
    assert_eq!(
        resolved,
        ResolvedMesh {
            handle,
            missing: false
        }
    );
    // Re-imported wider: the same handle, the new bounds.
    let again = meshes.insert_file(&path, triangle(3.0)).expect("drawable");
    assert_eq!(again, handle);
    assert!((meshes.bounds(handle).expect("current").max.x - 3.0).abs() < 1e-6);
    let by_path = meshes.bounds_of(&MeshPath::File(path.clone()));
    assert!((by_path.expect("stored").max.x - 3.0).abs() < 1e-6);
    // Triangles that cannot be drawn change nothing.
    let mut broken = triangle(2.0);
    broken.indices = vec![0, 1, 9];
    assert!(meshes.insert_file(&path, broken).is_err());
    assert!((meshes.bounds(handle).expect("current").max.x - 3.0).abs() < 1e-6);
    // Gone from its model: the magenta cube.
    assert!(meshes.remove_file(&path));
    assert!(meshes.bounds(handle).is_none());
    assert_eq!(meshes.bounds_of(&MeshPath::File(path.clone())), None);
    assert!(meshes.resolve(&MeshPath::File(path)).missing);
}

#[test]
fn a_builtin_s_bounds_are_its_own_and_an_unread_file_has_none() {
    let meshes = Meshes::new();
    let plane = meshes
        .bounds_of(&MeshPath::Builtin(BuiltinMesh::Plane))
        .expect("a built-in");
    assert!((plane.max.x - 0.5).abs() < 1e-5 && plane.max.y.abs() < 1e-5);
    let file = MeshPath::File(AssetPath::new("models/crate.glb").expect("a path"));
    assert_eq!(meshes.bounds_of(&file), None);
    assert!(meshes.warned.is_empty(), "reading bounds warns of nothing");
}

#[test]
fn the_builtins_upload_once() {
    let Some((device, _queue)) = fanalor_testkit::headless_device() else {
        return;
    };
    let mut meshes = Meshes::new();
    meshes.upload(&device);
    for mesh in BuiltinMesh::ALL {
        let gpu = meshes.gpu(meshes.builtin(mesh)).expect("uploaded");
        assert_eq!(gpu.index_count() as usize, mesh.generate().indices.len());
    }
    meshes.upload(&device);
}

#[test]
fn a_mesh_s_revision_changes_with_its_triangles_and_never_comes_back() {
    let mut meshes = Meshes::new();
    let path = AssetPath::new("models/level.glb#Mesh0/Primitive0").expect("a path");
    let file = MeshPath::File(path.clone());
    let cube = MeshPath::Builtin(BuiltinMesh::Cube);
    let data = || BuiltinMesh::Plane.generate();
    assert_eq!(meshes.revision_of(&file), None, "not stored");
    assert!(meshes.data_of(&file).is_none());
    assert_eq!(meshes.revision_of(&cube), Some(0));
    assert!(meshes.data_of(&cube).is_some());

    meshes.insert_file(&path, data()).expect("drawable");
    let first = meshes.revision_of(&file).expect("stored");
    meshes.insert_file(&path, data()).expect("drawable");
    let second = meshes.revision_of(&file).expect("stored");
    meshes.remove_file(&path);
    meshes.insert_file(&path, data()).expect("drawable");
    let third = meshes.revision_of(&file).expect("stored");

    // Three stores, three revisions: a re-import or a reload after a let
    // go is new triangles to whatever was built from the old ones.
    assert!(first != second && second != third && first != third);
    assert_eq!(
        meshes.data_of(&file).map(|d| d.indices.len()),
        Some(data().indices.len())
    );
}
