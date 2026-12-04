//! The 3D view driven through the bridge, as a tool drives it: a scene
//! holding a 3D entity opens in the 3D view, `view_camera_3d` places the
//! camera, and a screenshot shows the cube it looks at lit by the preview
//! sun in front of the preview sky — in perspective and orthographic.
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored by
//! default. Under Xvfb with a software Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test view3d -- --ignored

mod common;

use std::time::{Duration, Instant};

use base64::Engine;
use common::{call, launch, project_with, wait_for, WAIT};
use fanalor_bridge::{BridgeClient, Command};

/// A red cube at the origin, half a metre up, with no light or
/// environment: what the preview lights.
const CUBE: &str = r#"(version: 2, entities: [(id: "019fe500-0000-7000-8000-000000000145", components: {"Name": "Cube", "Transform3D": (translation:(0.0,0.5,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:(0.9,0.1,0.1,1.0))})])"#;

/// The screenshot as RGBA rows.
fn screenshot(client: &mut BridgeClient) -> image::RgbaImage {
    let shot = call(client, Command::Screenshot);
    let png = base64::engine::general_purpose::STANDARD
        .decode(shot["png_base64"].as_str().expect("a png"))
        .expect("base64");
    image::load_from_memory(&png).expect("a png").to_rgba8()
}

/// How much of the picture is the cube's red, and the colour at its top
/// left corner (the sky, over the camera's head).
fn measure(picture: &image::RgbaImage) -> (f32, [u8; 4]) {
    let red = picture
        .pixels()
        .filter(|p| {
            i32::from(p[0]) > i32::from(p[1]) + 60 && i32::from(p[0]) > i32::from(p[2]) + 60
        })
        .count();
    let share = red as f32 / (picture.width() * picture.height()).max(1) as f32;
    (share, picture.get_pixel(2, 2).0)
}

/// Takes screenshots until `ready` holds of one, or `WAIT` passes: the
/// camera placed in one frame is drawn in the next.
fn shot_until(client: &mut BridgeClient, ready: impl Fn(f32, [u8; 4]) -> bool) -> (f32, [u8; 4]) {
    let start = Instant::now();
    loop {
        let (share, corner) = measure(&screenshot(client));
        if ready(share, corner) || start.elapsed() > WAIT {
            return (share, corner);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn the_3d_view_s_camera_and_screenshot_through_the_bridge() {
    let (_project, assets) = project_with("view3d", CUBE);
    let (editor, mut client) = launch(&assets);
    wait_for(&mut client, "Cube");

    // A scene holding a Transform3D opens in the 3D view.
    let status = call(&mut client, Command::Status);
    assert_eq!(status["view"], "3D", "{status}");

    let placed = call(
        &mut client,
        Command::ViewCamera3D {
            position: Some([3.0, 2.5, 4.0]),
            target: Some([0.0, 0.5, 0.0]),
            projection: Some("perspective".to_owned()),
        },
    );
    assert_eq!(placed["view"], "3D");
    assert_eq!(placed["projection"], "perspective");
    let position: Vec<f64> = placed["position"]
        .as_array()
        .expect("a position")
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect();
    for (got, want) in position.iter().zip([3.0, 2.5, 4.0]) {
        assert!((got - want).abs() < 1.0e-3, "{position:?}");
    }

    // The cube fills a good part of the middle; the corner is sky, not
    // the renderer's flat background — the preview sky is drawn.
    let (share, corner) = shot_until(&mut client, |share, _| share > 0.03);
    assert!(
        share > 0.03,
        "the cube covers {share} of the picture; the editor logged:\n{}",
        editor.log()
    );
    assert!(
        corner[2] >= corner[0],
        "the sky's corner is blue-grey, not red: {corner:?}"
    );

    // Orthographic: the same cube, still in view.
    let flat = call(
        &mut client,
        Command::ViewCamera3D {
            position: None,
            target: None,
            projection: Some("orthographic".to_owned()),
        },
    );
    assert_eq!(flat["projection"], "orthographic");
    let (share, _) = shot_until(&mut client, |share, _| share > 0.03);
    assert!(share > 0.03, "orthographic: the cube covers {share}");

    // A projection it does not know is refused, and changes nothing.
    assert!(client
        .call(
            Command::ViewCamera3D {
                position: None,
                target: None,
                projection: Some("fisheye".to_owned()),
            },
            WAIT,
        )
        .is_err());
    let status = call(&mut client, Command::Status);
    assert_eq!(status["view"], "3D");
}
