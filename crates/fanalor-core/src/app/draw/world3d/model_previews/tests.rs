use fanalor_render::read_rgba8;
use fanalor_testkit::gltf::GltfBuilder;

use super::*;

#[test]
fn a_model_is_framed_whole_from_any_size() {
    for half in [0.01f32, 1.0, 250.0] {
        let centre = Vec3::new(3.0, -half, 2.0);
        let bounds = Aabb3::new(centre - half, centre + half);
        let view = framing(Some(bounds));
        let clip = view.projection * view.view;
        for corner in 0..8u32 {
            let pick = |bit: u32, lo: f32, hi: f32| if corner & bit == 0 { lo } else { hi };
            let p = Vec3::new(
                pick(1, bounds.min.x, bounds.max.x),
                pick(2, bounds.min.y, bounds.max.y),
                pick(4, bounds.min.z, bounds.max.z),
            );
            let c = clip * p.extend(1.0);
            let ndc = c.truncate() / c.w;
            assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0, "{half}: {ndc:?}");
            assert!((0.0..=1.0).contains(&ndc.z), "{half}: depth {}", ndc.z);
        }
    }
}

/// A unit quad facing +Z, written as `models/quad.gltf`.
fn write_quad(root: &std::path::Path) -> AssetPath {
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    std::fs::create_dir_all(root.join("models")).expect("folder");
    std::fs::write(root.join("models/quad.gltf"), builder.to_gltf()).expect("written");
    AssetPath::new("models/quad.gltf").expect("valid")
}

#[test]
fn a_model_preview_is_drawn_once_framed_and_again_after_a_reload() {
    let Some(mut renderer) = Renderer::headless(64, 64) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let root = fanalor_testkit::scratch_root();
    let model = write_quad(root.path());
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let mut textures = Textures::new(&device, &queue, renderer.texture_layout(), root.path());
    let mut meshes = Meshes::new();
    let mut materials = Materials::new(root.path());
    let mut models = Models::new(root.path());
    let mut previews = ModelPreviews::default();
    let mut ids = 0;
    let mut register = |_: &RenderTarget| {
        ids += 1;
        TextureId::User(ids)
    };
    let mut free = |_: TextureId| {};
    let size = 64;

    let mut draw = |previews: &mut ModelPreviews,
                    renderer: &mut Renderer,
                    generation: u64,
                    models: &mut Models| {
        let stores = ModelStores {
            models,
            meshes: &mut meshes,
            materials: &mut materials,
            textures: &mut textures,
            generation,
        };
        previews.draw(renderer, stores, &mut register, &mut free)
    };
    assert_eq!(
        previews.ask("quad", size, &model),
        None,
        "no id the first frame"
    );
    assert_eq!(draw(&mut previews, &mut renderer, 0, &mut models), 1);
    assert!(previews.ask("quad", size, &model).is_some());
    assert_eq!(
        draw(&mut previews, &mut renderer, 0, &mut models),
        0,
        "unchanged"
    );

    let target = &previews.shown[&("quad".to_owned(), size)].target;
    let pixels = read_rgba8(&device, &queue, target.texture(), size, size);
    let alpha = |x: u32, y: u32| pixels[((y * size + x) * 4 + 3) as usize];
    assert!(
        alpha(size / 2, size / 2) >= 250,
        "the quad covers the middle"
    );
    assert_eq!(
        alpha(0, 0),
        0,
        "a corner is clear: the quad is framed, not filling"
    );

    previews.ask("quad", size, &model);
    assert_eq!(
        draw(&mut previews, &mut renderer, 1, &mut models),
        1,
        "a reload since: drawn again"
    );
}
