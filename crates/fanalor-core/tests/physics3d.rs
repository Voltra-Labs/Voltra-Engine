//! Both physics worlds step in the app's one fixed tick, 2D then 3D, and
//! the 3D one only while there is a 3D body.

use fanalor_core::{App, Headless};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Collider2D, Collider3D, RigidBody2D, RigidBody3D, Transform2D, Transform3D};

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn a_2d_and_a_3d_body_both_fall_in_the_same_ticks() {
    // `App::default` has no gravity, as a headless test of anything else wants.
    let mut app = App::default();
    app.gravity = Vec2::new(0.0, -9.81);
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    let flat = app.world.spawn();
    app.world.insert(flat, Transform2D::default());
    app.world.insert(flat, Collider2D::Circle { radius: 0.5 });
    app.world.insert(flat, RigidBody2D::new_dynamic(1.0));
    let solid = app.world.spawn();
    app.world.insert(solid, Transform3D::default());
    app.world.insert(solid, Collider3D::sphere(0.5));
    app.world.insert(solid, RigidBody3D::new_dynamic(1.0));
    let mut headless = Headless::new(app);

    headless.step(60, FRAME);

    // A second of free fall at 9.81 m/s²: ½·g·t² = 4.905 m, give or take
    // the steps' rounding.
    let fell_2d = -headless
        .world()
        .get::<Transform2D>(flat)
        .expect("2D")
        .translation
        .y;
    let fell_3d = -headless
        .world()
        .get::<Transform3D>(solid)
        .expect("3D")
        .translation
        .y;
    assert!((fell_2d - 4.905).abs() < 0.1, "2D fell {fell_2d}");
    assert!((fell_3d - 4.905).abs() < 0.1, "3D fell {fell_3d}");
    assert!(
        (fell_2d - fell_3d).abs() < 1e-3,
        "the same ticks: {fell_2d} and {fell_3d}"
    );
    assert_eq!(headless.physics_3d().steps(), 60, "one 3D step a tick");
}

#[test]
fn a_3d_collider_with_no_body_is_not_stepped() {
    let mut app = App::default();
    let floor = app.world.spawn();
    app.world.insert(floor, Transform3D::default());
    app.world.insert(floor, Collider3D::cuboid(Vec3::ONE));
    let mut headless = Headless::new(app);

    headless.step(10, FRAME);

    assert_eq!(headless.physics_3d().steps(), 0, "the 3D world ran");
    assert_eq!(
        headless.world().get::<Transform3D>(floor),
        Some(&Transform3D::default())
    );
}

/// Acceptance 7 of stage 149: a model whose import settings say
/// `colliders: Convex` lands on a floor. Its prefab gives the cube's
/// primitive a convex `Collider3D` naming the model's mesh; a body on the
/// instance's root makes it a compound; the app loads the model before the
/// first step that builds the collider — through a renderer, as models
/// need one — and the hull of the mesh lands.
#[test]
fn acceptance_7_a_model_with_convex_colliders_lands_on_a_floor() {
    use fanalor_assets::fanalor_gltf::Limits;
    use fanalor_assets::{AssetPath, BuiltinMesh, ModelColliders, ModelImport};
    use fanalor_scene::format::ComponentRegistry;
    use fanalor_scene::prefab::{self, Prefab};
    use fanalor_testkit::gltf::{primitive, GltfBuilder};

    let root = fanalor_testkit::scratch_root();
    let cube = BuiltinMesh::Cube.generate();
    let mut builder = GltfBuilder::new();
    let points: Vec<[f32; 3]> = cube.vertices.iter().map(|v| v.position).collect();
    let indices: Vec<u16> = cube.indices.iter().map(|&i| i as u16).collect();
    let positions = builder.add_positions(&points);
    let indices = builder.add_indices(&indices);
    let mesh = builder.add_mesh(
        "Crate",
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    );
    builder.add_node_json(format!(r#"{{"name":"Crate","mesh":{mesh}}}"#));
    let gltf = builder.to_gltf();
    std::fs::create_dir_all(root.join("models")).expect("folder");
    std::fs::write(root.join("models/crate.gltf"), &gltf).expect("written");
    let model = AssetPath::new("models/crate.gltf").expect("valid");
    let import = ModelImport {
        colliders: ModelColliders::Convex,
        ..ModelImport::default()
    };
    fanalor_scene::model::write_import(root.path(), &model, &import).expect("settings saved");

    let mut app = App::default().with_asset_root(root.path());
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    let floor = app.world.spawn();
    app.world.insert(floor, fanalor_scene::SceneId::new());
    app.world.insert(
        floor,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    app.world
        .insert(floor, Collider3D::cuboid(Vec3::new(10.0, 0.5, 10.0)));
    let registry = ComponentRegistry::with_defaults();
    let outline =
        fanalor_assets::fanalor_gltf::outline(gltf.as_bytes(), &Limits::DEFAULT).expect("outlined");
    let file =
        fanalor_scene::model::scene_file(&model, &outline, &import, &registry).expect("a file");
    let instance = prefab::spawn(
        &mut app.world,
        &registry,
        &Prefab::new(file).expect("current").with_source(model),
        Transform3D::from_translation(Vec3::new(0.0, 3.0, 0.0)),
    )
    .expect("spawns");
    let crate_root = instance.root().expect("a root");
    assert_eq!(
        app.world.query::<Collider3D>().count(),
        2,
        "the floor and the hull"
    );
    let mut headless = Headless::new(app);
    // After the start brought the instance in step with its file, which
    // drops a component no override record names.
    headless
        .world_mut()
        .insert(crate_root, RigidBody3D::new_dynamic(1.0));
    // A renderer, which loads models: none where there is no adapter.
    if let Err(fanalor_core::ScreenshotError::NoDevice) = headless.screenshot(8, 8) {
        eprintln!("no adapter: skipping");
        return;
    }

    headless.step(120, FRAME);

    let at = headless
        .world()
        .get::<Transform3D>(crate_root)
        .expect("a transform")
        .translation;
    // The built-in cube is 1 m, centred on its origin: at rest on the
    // floor, its centre is half a metre up.
    assert!((at.y - 0.5).abs() < 0.02, "the crate rests at y = {}", at.y);
    assert!(headless.physics_3d().touching().contains(crate_root, floor));
}
