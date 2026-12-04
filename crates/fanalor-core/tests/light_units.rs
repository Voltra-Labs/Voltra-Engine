//! Light units through the engine's own frame, headless: a project in
//! physical units draws every shipped 3D scene byte for byte as simple
//! units do at the default exposure, and only then does a camera's
//! exposure take effect. Skips without a GPU adapter.
//!
//! That simple units draw as before light units existed is pinned where
//! it is decided: the post pass multiplies by a scale made on the CPU,
//! bit for bit 1.0 at EV100 15 (`post::uniform`'s test), and bloom's
//! threshold by exactly 1 (`bloom::settings`'s). The seven scenes were
//! also checked byte-identical against frames drawn at the stage 141
//! tip. That switching writes no scene is the editor's switch's test
//! (`fanalor-editor`'s `light_units`).

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError, DEFAULT_RENDER_SETTINGS};
use fanalor_render::render3d::Exposure3D;
use fanalor_scene::Camera3D;

const WIDTH: u32 = 192;
const HEIGHT: u32 = 108;

/// The shipped 3D scenes.
const SCENES: [&str; 7] = [
    "lights3d",
    "shadows3d",
    "sky3d",
    "materials3d",
    "custom3d",
    "shapes3d",
    "mixed3d",
];

/// A project holding a copy of the shipped scenes and what they name,
/// with `render` as its render settings.
fn project(render: &str) -> fanalor_testkit::Scratch {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let root = fanalor_testkit::scratch_root();
    for dir in ["scenes", "materials", "skies", "textures", "sprites"] {
        copy_dir(&shipped.join(dir), &root.join(dir));
    }
    std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), render).expect("writes");
    root
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("a shipped folder") {
        let entry = entry.expect("an entry");
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).expect("copies");
        }
    }
}

fn shoot(root: &Path, scene: &str, edit: impl FnOnce(&mut Headless)) -> Option<Screenshot> {
    let app = App::default().with_asset_root(root.to_path_buf());
    let path = AssetPath::new(&format!("scenes/{scene}.ron")).expect("valid");
    let mut session = Headless::open(app, &path).expect("the scene loads");
    edit(&mut session);
    session.step(1, 1.0 / 60.0);
    match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => Some(shot),
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            None
        }
        Err(e) => panic!("{scene}: {e}"),
    }
}

#[test]
fn physical_units_change_no_pixel_at_the_default_exposure() {
    let simple = project("(version: 1, msaa: 1)");
    let physical = project("(version: 1, msaa: 1, light_units: Physical)");
    for scene in SCENES {
        let Some(a) = shoot(&simple, scene, |_| {}) else {
            return;
        };
        let b = shoot(&physical, scene, |_| {}).expect("a device, as above");
        let differ = a.rgba.iter().zip(&b.rgba).filter(|(x, y)| x != y).count();
        assert_eq!(differ, 0, "{scene}: {differ} bytes differ (±0/255 wanted)");
    }
}

#[test]
fn a_cameras_exposure_is_read_only_in_physical_units() {
    let darker = |session: &mut Headless| {
        let world = session.world_mut();
        let cameras: Vec<_> = world.query::<Camera3D>().map(|(e, _)| e).collect();
        for camera in cameras {
            if let Some(c) = world.get_mut::<Camera3D>(camera) {
                c.exposure = Exposure3D::Manual { ev100: 17.0 };
            }
        }
    };
    let simple = project("(version: 1, msaa: 1)");
    let physical = project("(version: 1, msaa: 1, light_units: Physical)");
    let Some(plain) = shoot(&simple, "lights3d", |_| {}) else {
        return;
    };
    let ignored = shoot(&simple, "lights3d", darker).expect("a device");
    assert_eq!(plain.rgba, ignored.rgba, "simple units expose at 15");
    let exposed = shoot(&physical, "lights3d", darker).expect("a device");
    let sum = |shot: &Screenshot| -> u64 { shot.rgba.iter().map(|&b| u64::from(b)).sum() };
    // Two EV down is a quarter of the light: well under the picture's sum.
    assert!(
        sum(&exposed) * 10 < sum(&plain) * 8,
        "EV100 17 darkens: {} vs {}",
        sum(&exposed),
        sum(&plain)
    );
}
