//! The 3D view driven through the bridge, as a tool drives it: a scene
//! holding a 3D entity opens in the 3D view, `view_camera_3d` places the
//! camera, a screenshot shows the cube lit by the preview sun in front of
//! the preview sky — in perspective and orthographic — a save writes none
//! of the preview, and prefab mode keeps the scene's view to come back to.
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

/// A 2D prefab: what opens in the 2D view in prefab mode.
const BADGE: &str = r#"(version: 2, entities: [(id: "019fe500-0000-7000-8000-000000000146", components: {"Name": "Badge", "Transform2D": (translation:(0.0,0.0),rotation:0.0,scale:(1.0,1.0)), "Sprite2D": (color:(0.2,0.4,1.0,1.0),sort_order:0)})])"#;

/// The screenshot as RGBA rows.
fn screenshot(client: &mut BridgeClient) -> image::RgbaImage {
    let shot = call(client, Command::Screenshot);
    let png = base64::engine::general_purpose::STANDARD
        .decode(shot["png_base64"].as_str().expect("a png"))
        .expect("base64");
    image::load_from_memory(&png).expect("a png").to_rgba8()
}

/// What a test reads off a screenshot.
#[derive(Debug, Clone, Copy)]
struct Measure {
    /// How much of the picture is the cube's red.
    share: f32,
    /// The red pixels' mean column, as a share of the width.
    centre_x: f32,
    /// The cube's mean brightness (r + g + b) along its top edge, its top
    /// face seen from above, and along its bottom, its sides: the sun
    /// comes from above, so the top is the brighter.
    top: f32,
    sides: f32,
    /// The top left corner: the sky, over the camera's head.
    corner: [u8; 4],
}

fn measure(picture: &image::RgbaImage) -> Measure {
    // The cube's red, lit or not, and not the grid's faint red axis.
    let reds: Vec<(u32, u32, f32)> = picture
        .enumerate_pixels()
        .filter(|(_, _, p)| {
            i32::from(p[0]) > i32::from(p[1]) + 40 && i32::from(p[0]) > i32::from(p[2]) + 40
        })
        .map(|(x, y, p)| (x, y, f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])))
        .collect();
    let total = (picture.width() * picture.height()).max(1) as f32;
    let count = reds.len().max(1) as f32;
    let (low, high) = reds
        .iter()
        .fold((u32::MAX, 0), |(lo, hi), &(_, y, _)| (lo.min(y), hi.max(y)));
    let band = |keep: &dyn Fn(u32) -> bool| {
        let (sum, n) = reds
            .iter()
            .filter(|(_, y, _)| keep(*y))
            .fold((0.0, 0.0), |(s, n), (_, _, l)| (s + l, n + 1.0));
        sum / f32::max(n, 1.0)
    };
    let height = high.saturating_sub(low);
    Measure {
        share: reds.len() as f32 / total,
        centre_x: reds.iter().map(|&(x, _, _)| x as f32).sum::<f32>()
            / count
            / picture.width().max(1) as f32,
        top: band(&|y| y <= low + height / 8),
        sides: band(&|y| y >= high - height / 3),
        corner: picture.get_pixel(2, 2).0,
    }
}

/// Takes screenshots until `ready` holds of one, or `WAIT` passes: the
/// camera placed in one frame is drawn in the next.
fn shot_until(client: &mut BridgeClient, ready: impl Fn(&Measure) -> bool) -> Measure {
    let start = Instant::now();
    loop {
        let seen = measure(&screenshot(client));
        if ready(&seen) || start.elapsed() > WAIT {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn place(
    client: &mut BridgeClient,
    position: Option<[f32; 3]>,
    target: Option<[f32; 3]>,
    projection: Option<&str>,
) -> serde_json::Value {
    call(
        client,
        Command::ViewCamera3D {
            position,
            target,
            projection: projection.map(str::to_owned),
        },
    )
}

fn numbers(value: &serde_json::Value) -> Vec<f64> {
    value
        .as_array()
        .expect("an array")
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn the_3d_view_s_camera_and_screenshot_through_the_bridge() {
    let (project, assets) = project_with("view3d", CUBE);
    std::fs::create_dir_all(assets.join("prefabs")).expect("prefabs");
    std::fs::write(assets.join("prefabs/badge.prefab.ron"), BADGE).expect("the prefab");
    let (editor, mut client) = launch(&assets);
    wait_for(&mut client, "Cube");

    // A scene holding a Transform3D opens in the 3D view.
    let status = call(&mut client, Command::Status);
    assert_eq!(status["view"], "3D", "{status}");

    let placed = place(
        &mut client,
        Some([3.0, 2.5, 4.0]),
        Some([0.0, 0.5, 0.0]),
        Some("perspective"),
    );
    assert_eq!(placed["view"], "3D");
    assert_eq!(placed["projection"], "perspective");
    let position = numbers(&placed["position"]);
    for (got, want) in position.iter().zip([3.0, 2.5, 4.0]) {
        assert!((got - want).abs() < 1.0e-3, "{position:?}");
    }

    // The cube fills a good part of the middle.
    let perspective = shot_until(&mut client, |m| m.share > 0.015);
    assert!(
        perspective.share > 0.015,
        "the cube covers {perspective:?}; the editor logged:\n{}",
        editor.log()
    );
    // The corner is the preview sky, bright, which the renderer's flat
    // background (0.1, 0.1, 0.12: some 90 a channel) is not.
    let corner = perspective.corner;
    assert!(
        corner[..3].iter().all(|&c| c > 140),
        "the corner is the preview sky, not the flat background: {corner:?}"
    );
    // Lit by the preview sun from above: the top face brighter than the
    // sides, as a cube lit by an ambient alone would not be.
    assert!(
        perspective.top > perspective.sides + 15.0,
        "the sun lights the top more than the sides: {perspective:?}"
    );

    // Orthographic, looking a metre and a half to the side: the cube moves
    // across the picture, so the frame read is the new one.
    let flat = place(
        &mut client,
        None,
        Some([1.5, 0.5, 0.0]),
        Some("orthographic"),
    );
    assert_eq!(flat["projection"], "orthographic");
    let moved = |m: &Measure| m.share > 0.0 && (m.centre_x - perspective.centre_x).abs() > 0.05;
    let orthographic = shot_until(&mut client, moved);
    assert!(
        moved(&orthographic),
        "the orthographic frame was drawn: {perspective:?} then {orthographic:?}"
    );
    assert!(
        orthographic.share > 0.015,
        "orthographic: the cube covers {orthographic:?}"
    );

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

    // Saved through the editor's own Save As with the preview lighting the
    // view: the file holds the cube and nothing of the preview, and the
    // user's state remembers the new file.
    let saved = call(
        &mut client,
        Command::Save {
            path: Some("scenes/saved3d.ron".into()),
        },
    );
    assert_eq!(saved["saved"], "scenes/saved3d.ron", "{saved}");
    let text = std::fs::read_to_string(assets.join("scenes/saved3d.ron")).expect("saved");
    assert!(text.contains("MeshInstance3D"), "{text}");
    for absent in [
        "DirectionalLight3D",
        "PointLight3D",
        "Environment3D",
        "Preview",
    ] {
        assert!(!text.contains(absent), "{absent} saved: {text}");
    }
    let state = std::fs::read_to_string(project.join(".fanalor/editor-state.ron"))
        .expect("the user's state");
    assert!(state.contains("scenes/saved3d.ron"), "{state}");

    // Into a 2D prefab: it opens in the 2D view. Back: the scene's 3D view
    // and its camera, where they were.
    let open = call(
        &mut client,
        Command::PrefabOpen {
            path: Some("prefabs/badge.prefab.ron".into()),
            entity: None,
        },
    );
    assert_eq!(open["editing"], "prefabs/badge.prefab.ron", "{open}");
    let status = call(&mut client, Command::Status);
    assert_eq!(status["view"], "2D", "a 2D prefab opens in 2D: {status}");
    call(
        &mut client,
        Command::PrefabClose {
            discard_changes: false,
        },
    );
    let status = call(&mut client, Command::Status);
    assert_eq!(status["view"], "3D", "back to the scene's view: {status}");
    let back = place(&mut client, None, None, None);
    assert_eq!(back["projection"], "orthographic");
    let target = numbers(&back["target"]);
    for (got, want) in target.iter().zip([1.5, 0.5, 0.0]) {
        assert!(
            (got - want).abs() < 1.0e-3,
            "the camera came back: {target:?}"
        );
    }
    let state = std::fs::read_to_string(project.join(".fanalor/editor-state.ron"))
        .expect("the user's state");
    assert!(
        !state.contains("badge"),
        "opening a prefab remembers nothing; a toggle in it would: {state}"
    );
}
