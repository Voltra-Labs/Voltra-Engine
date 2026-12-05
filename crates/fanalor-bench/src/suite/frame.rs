//! A whole frame, drawn headless: the screenshot path of `fanalor-core` —
//! a 2D scene, and one frame of both worlds (stage 136).

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, ScreenshotError, WindowConfig};

use super::{assets, Bench, Outcome};
use crate::harness::{iter, measure};

/// The shot's size: small, so the time is the CPU's recording of the frame
/// more than a software rasterizer filling pixels.
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        // lavapipe rasterizes on every core, so a busy machine slows it most:
        // the noisiest benchmark measured (stage 107).
        frame("frame/headless/sandbox-640x360", "scenes/sandbox.ron", 65.0),
        // The 3D world into HDR, 4× MSAA, through AgX, a 2D overlay over it
        // and the HUD: the composite of both worlds.
        frame("frame/headless/mixed3d-640x360", "scenes/mixed3d.ron", 65.0),
    ]
}

/// A screenshot of `scene` a frame, `threshold` percent the regression
/// allowed.
fn frame(name: &'static str, scene: &'static str, threshold: f64) -> Bench {
    Bench::new(name, threshold, move |config| {
        let app = App::new(WindowConfig::default()).with_asset_root(assets());
        let scene = AssetPath::new(scene).expect("a valid asset path");
        let mut session = match Headless::open(app, &scene) {
            Ok(session) => session,
            Err(e) => return Outcome::Skipped(format!("{scene:?} would not load: {e}")),
        };
        // The first shot makes the device and uploads the textures:
        // a one-off, and where a machine with no adapter is found.
        match session.screenshot(WIDTH, HEIGHT) {
            Ok(_) => {}
            Err(ScreenshotError::NoDevice) => return Outcome::Skipped("no GPU adapter".to_owned()),
            Err(e) => return Outcome::Skipped(e.to_string()),
        }
        measure(
            config,
            1,
            iter(|| session.screenshot(WIDTH, HEIGHT).map(|shot| shot.width)),
        )
        .into()
    })
}
