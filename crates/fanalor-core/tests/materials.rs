//! The shipped materials drawn through the engine's own frame: three coins
//! — plain, hit-flashed white, outlined green — in `scenes/materials.ron`,
//! screenshotted headless. Skips without a GPU adapter.

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, ScreenshotError};

const W: u32 = 480;
const H: u32 = 160;

/// Where each coin's centre lands, in pixels across: the camera shows 9
/// units across 480 pixels, and the coins are at -2, 0 and 2.
const CENTRES: [u32; 3] = [133, 240, 347];

/// How many pixels within 52 of coin `coin`'s centre are close to `rgb`.
fn count(shot: &fanalor_core::Screenshot, coin: usize, rgb: [u8; 3]) -> usize {
    let mut n = 0;
    for y in 0..H {
        for x in CENTRES[coin] - 52..CENTRES[coin] + 52 {
            let p = shot.pixel(x, y).expect("inside");
            let near = (0..3).all(|i| (i32::from(p[i]) - i32::from(rgb[i])).abs() < 60);
            n += usize::from(near);
        }
    }
    n
}

#[test]
fn a_hit_flash_and_an_outline_draw_and_a_plain_coin_does_not() {
    let path = AssetPath::new("scenes/materials.ron").expect("a path");
    let mut session = Headless::open(App::default(), &path).expect("the scene loads");
    session.step(1, 1.0 / 60.0);
    let shot = match session.screenshot(W, H) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let white = [255, 255, 255];
    // Linear (0.1, 1.0, 0.2) written to an sRGB target.
    let green = [89, 255, 124];
    let (plain_white, flash_white, outline_white) = (
        count(&shot, 0, white),
        count(&shot, 1, white),
        count(&shot, 2, white),
    );
    let (plain_green, flash_green, outline_green) = (
        count(&shot, 0, green),
        count(&shot, 1, green),
        count(&shot, 2, green),
    );
    println!("white {plain_white} {flash_white} {outline_white}; green {plain_green} {flash_green} {outline_green}");
    assert!(
        flash_white > 1000,
        "the flashed coin is white: {flash_white}"
    );
    assert!(plain_white < flash_white / 10, "the plain coin is not");
    assert!(outline_green > 100, "the outline is drawn: {outline_green}");
    assert!(plain_green < 10 && flash_green < 10, "and only there");
}
