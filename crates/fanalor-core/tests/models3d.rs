//! A glTF model through the engine's own frame, headless: a textured quad
//! written by the test — its image a PNG inside the file, its material
//! `KHR_materials_unlit` — named by its sub-asset paths from a
//! `MeshInstance3D`, loaded on demand, sampled in sRGB, and re-imported
//! under the same handles when its file changes. Skips without a GPU
//! adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

use std::path::{Path, PathBuf};

use fanalor_assets::{AssetPath, MeshPath};
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Tonemap;
use fanalor_scene::{Camera3D, CameraClear, Environment3D, MeshInstance3D, SceneId, Transform3D};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::{png_bytes, scratch_root};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const MODEL: &str = "models/painted.gltf";

fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    session.step(1, 1.0 / 60.0);
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        let path = PathBuf::from(dir).join(format!("{name}.png"));
        shot.save_png(&path).expect("the picture is written");
    }
    Some(shot)
}

/// An unlit quad whose base colour texture is one sRGB colour.
fn write_model(root: &Path, srgb: [u8; 3]) {
    let mut builder = GltfBuilder::new();
    let png = png_bytes(4, 4, [srgb[0], srgb[1], srgb[2], 255]);
    let image = builder.add_image_bytes(&png, "image/png");
    let texture = builder.add_texture(image);
    builder.uses("KHR_materials_unlit");
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}},
        "extensions":{{"KHR_materials_unlit":{{}}}}}}"#
    ));
    builder.add_quad(Some(material));
    let at = root.join(MODEL);
    std::fs::create_dir_all(at.parent().expect("a folder")).expect("folder");
    std::fs::write(at, builder.to_gltf()).expect("written");
}

fn scene(root: &Path) -> App {
    let mut app = App::default().with_asset_root(root);
    let world = &mut app.world;
    let camera = world.spawn();
    world.insert(camera, SceneId::new());
    world.insert(
        camera,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 2.0)),
    );
    world.insert(
        camera,
        Camera3D {
            tonemap: Tonemap::None,
            clear: CameraClear::Color([0.0, 0.0, 0.0, 1.0]),
            ..Camera3D::default()
        },
    );
    world.insert(camera, Environment3D::with_ambient([0.0; 3]));
    let quad = world.spawn();
    world.insert(quad, SceneId::new());
    world.insert(quad, Transform3D::default());
    let part = |label: &str| AssetPath::new(&format!("{MODEL}#{label}")).expect("a path");
    let mut instance =
        MeshInstance3D::new(fanalor_assets::BuiltinMesh::Cube).with_material(part("Material0"));
    instance.mesh = MeshPath::File(part("Mesh0/Primitive0"));
    world.insert(quad, instance);
    app
}

fn near(p: [u8; 4], rgb: [u8; 3], by: u8) -> bool {
    (0..3).all(|i| p[i].abs_diff(rgb[i]) <= by)
}

/// sRGB-encoded `byte / 255`, what the picture would hold if the image
/// were sampled as linear and encoded on the way out.
fn encoded_twice(byte: u8) -> u8 {
    let c = f32::from(byte) / 255.0;
    let s = 1.055 * c.powf(1.0 / 2.4) - 0.055;
    (s * 255.0).round() as u8
}

#[test]
fn a_models_textured_quad_samples_its_image_in_srgb_and_follows_its_file() {
    let root = scratch_root();
    let paint = [200, 100, 50];
    write_model(&root, paint);
    let mut session = Headless::new(scene(&root));
    let Some(shot) = shoot(&mut session, "model-quad") else {
        return;
    };
    let middle = shot.pixel(WIDTH / 2, HEIGHT / 2).expect("on the picture");
    // Decoded from sRGB when sampled, encoded to sRGB when written, with
    // no light and no tone curve between: the image's own bytes, ±2.
    assert!(near(middle, paint, 2), "{middle:?}, the image's {paint:?}");
    // Read as linear it would be far brighter (200 → 228).
    assert!(middle[0].abs_diff(encoded_twice(200)) > 10);
    // Outside the quad: the clear colour, not a magenta stand-in.
    let corner = shot.pixel(2, 2).expect("on the picture");
    assert!(near(corner, [0, 0, 0], 2), "{corner:?}");

    // The file saved again in another colour: the same instance draws it,
    // through the handles it already had.
    let repaint = [40, 160, 220];
    write_model(&root, repaint);
    session.reload(&AssetPath::new(MODEL).expect("a path"));
    let Some(shot) = shoot(&mut session, "model-quad-reloaded") else {
        return;
    };
    let middle = shot.pixel(WIDTH / 2, HEIGHT / 2).expect("on the picture");
    assert!(near(middle, repaint, 2), "{middle:?}, the new {repaint:?}");
}

/// The pixel `point` lands on through the scene's 3D camera.
fn pixel_of(world: &fanalor_ecs::World, point: Vec3) -> (u32, u32) {
    let view = fanalor_scene::camera3d::active_view(world, WIDTH as f32 / HEIGHT as f32)
        .expect("the scene has a 3D camera");
    let clip = view.view_projection() * point.extend(1.0);
    let ndc = clip / clip.w;
    let x = (ndc.x * 0.5 + 0.5) * WIDTH as f32;
    let y = (0.5 - ndc.y * 0.5) * HEIGHT as f32;
    (x as u32, y as u32)
}

#[test]
fn the_model_sample_draws_both_meshes_in_their_own_colours() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(assets);
    let mut session = Headless::open(app, &AssetPath::new("scenes/models3d.ron").expect("a path"))
        .expect("the sample opens");
    let Some(shot) = shoot(&mut session, "models3d") else {
        return;
    };
    let world = session.world();
    // What web/test/models3d.mjs requires on both backends.
    let panel = shot
        .pixel(
            pixel_of(world, Vec3::new(-0.8, 0.0, 0.0)).0,
            pixel_of(world, Vec3::new(-0.8, 0.0, 0.0)).1,
        )
        .expect("on the picture");
    assert!(near(panel, [200, 100, 50], 2), "panel {panel:?}");
    // The tile's linear (0.05, 0.4, 0.3), encoded.
    let tile = shot
        .pixel(
            pixel_of(world, Vec3::new(0.8, 0.0, 0.0)).0,
            pixel_of(world, Vec3::new(0.8, 0.0, 0.0)).1,
        )
        .expect("on the picture");
    assert!(near(tile, [63, 170, 149], 2), "tile {tile:?}");
}
