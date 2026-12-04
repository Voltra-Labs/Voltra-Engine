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

/// A unit quad facing +Z, written as `models/{name}.gltf`.
fn write_quad(root: &std::path::Path, name: &str) -> AssetPath {
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    std::fs::create_dir_all(root.join("models")).expect("folder");
    let path = format!("models/{name}.gltf");
    std::fs::write(root.join(&path), builder.to_gltf()).expect("written");
    AssetPath::new(&path).expect("valid")
}

/// The stores a preview draw fills, for one renderer.
struct Stores {
    textures: Textures,
    meshes: Meshes,
    materials: Materials,
    models: Models,
}

impl Stores {
    fn new(renderer: &Renderer, root: &std::path::Path) -> Self {
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        Self {
            textures: Textures::new(&device, &queue, renderer.texture_layout(), root),
            meshes: Meshes::new(),
            materials: Materials::new(root),
            models: Models::new(root),
        }
    }

    /// One frame's draw of `previews`.
    fn draw(&mut self, previews: &mut ModelPreviews, renderer: &mut Renderer) -> usize {
        let stores = ModelStores {
            models: &mut self.models,
            meshes: &mut self.meshes,
            materials: &mut self.materials,
            textures: &mut self.textures,
        };
        let mut ids = previews.shown.len() as u64;
        let mut register = |_: &RenderTarget| {
            ids += 1;
            TextureId::User(ids)
        };
        previews.draw(renderer, stores, &mut register, &mut |_| {})
    }
}

#[test]
fn a_model_preview_is_drawn_once_framed_and_again_when_its_file_changes() {
    let Some(mut renderer) = Renderer::headless(64, 64) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let root = fanalor_testkit::scratch_root();
    let model = write_quad(root.path(), "quad");
    let other = write_quad(root.path(), "other");
    let mut stores = Stores::new(&renderer, root.path());
    let mut previews = ModelPreviews::default();
    let size = 64;

    assert_eq!(
        previews.ask("quad", size, &model),
        None,
        "no id the first frame"
    );
    assert_eq!(stores.draw(&mut previews, &mut renderer), 1);
    assert!(previews.ask("quad", size, &model).is_some());
    assert_eq!(stores.draw(&mut previews, &mut renderer), 0, "unchanged");

    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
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

    previews.file_changed(&other);
    previews.ask("quad", size, &model);
    assert_eq!(
        stores.draw(&mut previews, &mut renderer),
        0,
        "another model's file: not redrawn"
    );
    previews.file_changed(&model);
    previews.ask("quad", size, &model);
    assert_eq!(
        stores.draw(&mut previews, &mut renderer),
        1,
        "its own file: drawn again"
    );
}

#[test]
fn thumbnails_are_spread_over_frames_and_let_their_models_go() {
    let Some(mut renderer) = Renderer::headless(64, 64) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let root = fanalor_testkit::scratch_root();
    let models: Vec<AssetPath> = ["a", "b", "c"]
        .iter()
        .map(|name| write_quad(root.path(), name))
        .collect();
    let mut stores = Stores::new(&renderer, root.path());
    let mut previews = ModelPreviews::default();
    let ask_all = |previews: &mut ModelPreviews| {
        for model in &models {
            previews.ask(model.as_str(), 32, model);
        }
    };

    ask_all(&mut previews);
    assert_eq!(stores.draw(&mut previews, &mut renderer), DRAWS_PER_FRAME);
    ask_all(&mut previews);
    assert_eq!(
        stores.draw(&mut previews, &mut renderer),
        models.len() - DRAWS_PER_FRAME
    );
    assert!(
        stores.models.is_empty(),
        "loaded for a thumbnail, let go once drawn"
    );

    // One a scene holds is the scene's: drawn from, and kept.
    let mut sinks = ModelSinks {
        meshes: &mut stores.meshes,
        materials: &mut stores.materials,
        textures: &mut stores.textures,
        device: renderer.context().device(),
        queue: renderer.context().queue(),
    };
    stores.models.load(&models[0], &mut sinks);
    previews.file_changed(&models[0]);
    ask_all(&mut previews);
    assert_eq!(stores.draw(&mut previews, &mut renderer), 1);
    assert!(stores.models.by_path_handle(&models[0]).is_some());
}
