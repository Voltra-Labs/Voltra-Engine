//! Image-based light through the engine's own frame, headless: the shipped
//! `scenes/sky3d.ron` — no lamp, a panorama (`skies/sky3d.hdr`, a blue sky
//! over warm ground) drawn behind and lighting a chrome sphere, a gold one
//! and a chalk one through `ambient: FromSky`. Its file reloaded swaps the
//! light; missing, the daylight gradient stands in, said once. Each skips
//! without a GPU adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

use std::path::{Path, PathBuf};

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::World;
use fanalor_render::glam::{Vec3, Vec4};
use fanalor_render::render3d::{Panorama, SkyIrradiance, Tonemap};
use fanalor_scene::{Background3D, Name};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;
const SCENE: &str = "scenes/sky3d.ron";
const SKY: &str = "skies/sky3d.hdr";
const FILES: [&str; 5] = [
    SCENE,
    SKY,
    "materials/chrome.material.ron",
    "materials/chalk.material.ron",
    "materials/gold.material.ron",
];

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// A copy of the sample under a scratch root — without its panorama when
/// `sky` is false — for a test that edits it.
fn sample_root(sky: bool) -> fanalor_testkit::Scratch {
    let root = fanalor_testkit::scratch_root();
    for file in FILES {
        if sky || file != SKY {
            fanalor_testkit::copy_workspace_asset(&root, file);
        }
    }
    root
}

fn open(root: &Path) -> Headless {
    let app = App::default().with_asset_root(root.to_path_buf());
    Headless::open(app, &AssetPath::new(SCENE).expect("valid")).expect("the sky sample loads")
}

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
        shot.save_png(&PathBuf::from(dir).join(format!("{name}.png")))
            .expect("the picture is written");
    }
    Some(shot)
}

/// Linear to the 8-bit sRGB the screenshot holds, through AgX.
fn agx(linear: Vec3) -> [u8; 3] {
    Tonemap::AgX.apply(linear.to_array()).map(|c| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    })
}

fn near(p: [u8; 4], rgb: [u8; 3], by: i32) -> bool {
    (0..3).all(|i| (i32::from(p[i]) - i32::from(rgb[i])).abs() <= by)
}

fn at(shot: &Screenshot, (x, y): (u32, u32)) -> [u8; 4] {
    shot.pixel(x, y).expect("on the picture")
}

fn view(world: &World) -> fanalor_render::render3d::View3D {
    fanalor_scene::camera3d::active_view(world, WIDTH as f32 / HEIGHT as f32)
        .expect("the scene has a 3D camera")
}

/// The pixel `point` lands on through the scene's camera.
fn pixel_of(world: &World, point: Vec3) -> (u32, u32) {
    let clip = view(world).view_projection() * point.extend(1.0);
    let ndc = clip / clip.w;
    let x = (ndc.x * 0.5 + 0.5) * WIDTH as f32;
    let y = (0.5 - ndc.y * 0.5) * HEIGHT as f32;
    (x as u32, y as u32)
}

/// The way the eye looks through pixel `(x, y)`'s centre.
fn ray(world: &World, (x, y): (u32, u32)) -> Vec3 {
    let view = view(world);
    let ndc_x = (x as f32 + 0.5) / WIDTH as f32 * 2.0 - 1.0;
    let ndc_y = 1.0 - (y as f32 + 0.5) / HEIGHT as f32 * 2.0;
    let near = view.view_projection().inverse() * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
    (near.truncate() / near.w - view.eye).normalize()
}

fn position(world: &World, name: &str) -> Vec3 {
    let entity = world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("{name} is in the scene"));
    fanalor_scene::hierarchy::world_matrix_3d(world, entity)
        .translation
        .into()
}

/// The point of the sphere named `name` (radius 0.6) whose normal is
/// `normal`.
fn on_sphere(world: &World, name: &str, normal: Vec3) -> (u32, u32) {
    pixel_of(world, position(world, name) + normal.normalize() * 0.6)
}

fn shipped_panorama() -> Panorama {
    let bytes = std::fs::read(assets().join(SKY)).expect("the panorama is shipped");
    Panorama::decode_hdr(&bytes).expect("the shipped panorama decodes")
}

/// A Radiance file of `width` × `height`, each texel `texel(u, v)`: flat
/// RGBE scanlines, as `image` and every reader takes.
fn hdr(width: u32, height: u32, texel: impl Fn(f32, f32) -> [f32; 3]) -> Vec<u8> {
    let mut out =
        format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n").into_bytes();
    for y in 0..height {
        for x in 0..width {
            let c = texel(
                (x as f32 + 0.5) / width as f32,
                (y as f32 + 0.5) / height as f32,
            );
            let v = c[0].max(c[1]).max(c[2]);
            if v < 1e-32 {
                out.extend([0, 0, 0, 0]);
                continue;
            }
            let exponent = v.log2().floor() as i32 + 1;
            let scale = 256.0 / 2f32.powi(exponent);
            out.extend([
                (c[0] * scale) as u8,
                (c[1] * scale) as u8,
                (c[2] * scale) as u8,
                (exponent + 128) as u8,
            ]);
        }
    }
    out
}

#[test]
fn the_panorama_is_drawn_behind_and_lights_the_spheres() {
    let mut session = open(&assets());
    let Some(shot) = shoot(&mut session, "sky3d") else {
        return;
    };
    let world = session.world();
    let panorama = shipped_panorama();
    // The sky above and the ground below the spheres: the panorama's
    // texels along each ray, within 8 of 255 (the sky is drawn filtered,
    // the CPU reads the nearest texel).
    for pixel in [(240, 12), (60, 30), (420, 30), (240, 255), (40, 240)] {
        let p = at(&shot, pixel);
        let want = agx(panorama.radiance(ray(world, pixel)));
        assert!(near(p, want, 8), "sky at {pixel:?}: {p:?}, want {want:?}");
    }
    // The chrome mirrors it: the half facing up the blue zenith, the half
    // facing down the warm ground, within 24 of the mirror's.
    let up = Vec3::new(0.0, 1.0, 1.0);
    let down = Vec3::new(0.0, -1.0, 1.0);
    let top = at(&shot, on_sphere(world, "Chrome", up));
    let bottom = at(&shot, on_sphere(world, "Chrome", down));
    assert!(top[2] > top[0] + 60, "chrome's top: {top:?}");
    assert!(bottom[0] > bottom[2] + 60, "chrome's bottom: {bottom:?}");
    let mirror = |direction: Vec3| agx(panorama.radiance(direction) * 0.95);
    assert!(near(top, mirror(Vec3::Y), 24), "{top:?}");
    assert!(near(bottom, mirror(-Vec3::Y), 24), "{bottom:?}");
    // The chalk is lit by the irradiance alone: bluish above, warm below,
    // each within 16 of its diffuse.
    let irradiance = SkyIrradiance::of(&panorama);
    for normal in [up, down, Vec3::Z] {
        let p = at(&shot, on_sphere(world, "Chalk", normal));
        let want = agx(irradiance.at(normal.normalize()) * 0.9);
        assert!(
            near(p, want, 16),
            "chalk toward {normal}: {p:?}, want {want:?}"
        );
    }
    let top = at(&shot, on_sphere(world, "Chalk", up));
    let bottom = at(&shot, on_sphere(world, "Chalk", down));
    assert!(top[2] > top[0] + 20, "the chalk's top: {top:?}");
    assert!(bottom[0] > bottom[2] + 20, "the chalk's bottom: {bottom:?}");
}

#[test]
fn reloading_the_panorama_swaps_the_light() {
    fanalor_core::logging::init(false);
    let root = sample_root(true);
    let mut session = open(&root);
    let Some(before) = shoot(&mut session, "sky3d-before") else {
        return;
    };
    let chalk = on_sphere(session.world(), "Chalk", Vec3::Z);
    let chrome = on_sphere(session.world(), "Chrome", Vec3::new(0.0, 1.0, 1.0));
    let p = at(&before, chalk);
    assert!(p[2] > p[0], "blue sky first: {p:?}");
    // Red every way, written under the running session and reloaded as
    // the watch would.
    std::fs::write(root.join(SKY), hdr(32, 16, |_, _| [1.5, 0.05, 0.05])).expect("written");
    session.reload(&AssetPath::new(SKY).expect("valid"));
    let Some(after) = shoot(&mut session, "sky3d-after") else {
        return;
    };
    let red = |p: [u8; 4]| p[0] > p[1] + 80 && p[0] > p[2] + 80;
    for (what, pixel) in [("chalk", chalk), ("chrome", chrome), ("sky", (240, 12))] {
        let p = at(&after, pixel);
        assert!(red(p), "{what} after the reload: {p:?}");
    }
    // The chalk's diffuse is the new irradiance's, within 16.
    let new = Panorama::uniform([1.5, 0.05, 0.05], 32, 16).expect("a panorama");
    let want = agx(SkyIrradiance::of(&new).at(Vec3::Z) * 0.9);
    assert!(near(at(&after, chalk), want, 16), "{want:?}");
}

#[test]
fn a_missing_panorama_draws_the_daylight_gradient_said_once() {
    fanalor_core::logging::init(false);
    let root = sample_root(false);
    let mut session = open(&root);
    session.take_logs();
    let Some(shot) = shoot(&mut session, "sky3d-missing") else {
        return;
    };
    for frame in 0..3 {
        let _ = shoot(&mut session, &format!("sky3d-missing-{frame}"));
    }
    let said: Vec<_> = session
        .take_logs()
        .into_iter()
        .filter(|l| l.level == log::Level::Warn && l.message.contains(SKY))
        .collect();
    assert_eq!(said.len(), 1, "said once over four frames: {said:?}");
    assert!(said[0].message.contains("gradient"), "{}", said[0].message);
    // The daylight gradient behind, within 2 of 255.
    let world = session.world();
    let daylight = Background3D::DAYLIGHT.sky().expect("a gradient");
    for pixel in [(240, 12), (240, 255)] {
        let p = at(&shot, pixel);
        let want = agx(daylight.color(ray(world, pixel)));
        assert!(
            near(p, want, 2),
            "daylight at {pixel:?}: {p:?}, want {want:?}"
        );
    }
    // It lights, too: the chalk is not black.
    let chalk = at(&shot, on_sphere(world, "Chalk", Vec3::Z));
    assert!(chalk[0] > 40 && chalk[2] > 40, "{chalk:?}");
    // The file arriving and its reload mend it.
    fanalor_testkit::copy_workspace_asset(&root, SKY);
    session.reload(&AssetPath::new(SKY).expect("valid"));
    let Some(mended) = shoot(&mut session, "sky3d-mended") else {
        return;
    };
    let panorama = shipped_panorama();
    let p = at(&mended, (240, 255));
    let want = agx(panorama.radiance(ray(session.world(), (240, 255))));
    assert!(
        near(p, want, 8),
        "the ground after the mend: {p:?}, want {want:?}"
    );
}
