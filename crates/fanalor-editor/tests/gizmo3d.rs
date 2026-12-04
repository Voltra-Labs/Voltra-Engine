//! The 3D gizmo and the camera inset driven through the bridge: a 3D
//! `drag` along an arm lands where the viewport's own maths and snapping
//! put it, one undo entry taking it back; a selected `Camera3D` shows its
//! picture in the view's inset, which `camera_inset` answers with.
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored by
//! default. Under Xvfb with a software Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test gizmo3d -- --ignored

mod common;

use std::time::{Duration, Instant};

use base64::Engine;
use common::{call, launch, project_with, wait_for, WAIT};
use fanalor_bridge::{BridgeClient, Command};
use serde_json::Value;

/// A red cube half a metre up, a camera six metres in front of it looking
/// at it (down −Z), and a light and an environment for the camera's shot.
const SCENE: &str = r#"(version: 2, entities: [
(id: "019fe500-0000-7000-8000-000000000147", components: {"Name": "Cube", "Transform3D": (translation:(0.0,0.5,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:(0.9,0.1,0.1,1.0))}),
(id: "019fe500-0000-7000-8000-000000000148", components: {"Name": "Camera", "Transform3D": (translation:(0.0,0.5,6.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0)), "Camera3D": (projection:Perspective(fov_y_degrees:50.0,near:0.1),priority:0,active:true)}),
(id: "019fe500-0000-7000-8000-000000000149", components: {"Name": "Sun", "Transform3D": (translation:(0.0,5.0,0.0),rotation:(-0.403058,0.272532,0.127084,0.864361),scale:(1.0,1.0,1.0)), "DirectionalLight3D": (color:(1.0,1.0,1.0),energy:2.0)}),
(id: "019fe500-0000-7000-8000-00000000014a", components: {"Name": "Environment", "Environment3D": (ambient:(0.2,0.2,0.2))})
])"#;

fn decode(answer: &Value) -> image::RgbaImage {
    let png = base64::engine::general_purpose::STANDARD
        .decode(answer["png_base64"].as_str().expect("a png"))
        .expect("base64");
    image::load_from_memory(&png).expect("a png").to_rgba8()
}

/// How much of `picture` is the cube's red.
fn red_share(picture: &image::RgbaImage) -> f32 {
    let reds = picture
        .pixels()
        .filter(|p| {
            i32::from(p[0]) > i32::from(p[1]) + 40 && i32::from(p[0]) > i32::from(p[2]) + 40
        })
        .count();
    reds as f32 / (picture.width() * picture.height()).max(1) as f32
}

fn transform_of(answer: &Value) -> String {
    answer["components"]["Transform3D"]
        .as_str()
        .unwrap_or_else(|| panic!("a Transform3D: {answer}"))
        .to_owned()
}

fn drag_cube(client: &mut BridgeClient, to: [f32; 3], axis: &str) -> Value {
    call(
        client,
        Command::Drag {
            entity: "Cube".to_owned(),
            tool: "move".to_owned(),
            from: [0.0, 0.5, 0.0].into(),
            to: to.into(),
            axis: Some(axis.to_owned()),
            space: Some("global".to_owned()),
        },
    )
}

/// Asks for the inset until it answers, or `WAIT` passes: the camera
/// selected in one frame is drawn in the next.
fn inset_until_drawn(client: &mut BridgeClient) -> Value {
    let start = Instant::now();
    loop {
        match client.call(Command::CameraInset, WAIT) {
            Ok(answer) => return answer,
            Err(e) if start.elapsed() > WAIT => panic!("no inset came: {e}"),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn a_3d_drag_and_the_camera_inset_through_the_bridge() {
    let (_project, assets) = project_with("gizmo3d", SCENE);
    let (editor, mut client) = launch(&assets);
    wait_for(&mut client, "Cube");
    let status = call(&mut client, Command::Status);
    assert_eq!(status["view"], "3D", "{status}");

    // Snapped to a half-metre grid, a drag along X to x = 0.7 lands on 0.5
    // and leaves Y and Z where they were, wherever the pointer strayed.
    call(
        &mut client,
        Command::Snap {
            enabled: Some(true),
            step: Some(0.5),
            angle: None,
            scale: None,
        },
    );
    let moved = drag_cube(&mut client, [0.7, 0.9, 0.3], "x");
    assert!(
        transform_of(&moved).contains("translation:(0.5,0.5,0.0)"),
        "{}",
        transform_of(&moved)
    );
    // Along the XZ plane by (1.2, _, -0.8) from (0.5, 0.5, 0): both move,
    // snapped, and Y stays.
    let planed = drag_cube(&mut client, [1.2, 3.0, -0.8], "xz");
    assert!(
        transform_of(&planed).contains("translation:(1.5,0.5,-1.0)"),
        "{}",
        transform_of(&planed)
    );
    // One undo entry a drag: one undo takes back the plane drag alone.
    call(&mut client, Command::Undo);
    // A drag up Y that lands where it starts reads the transform back.
    let after_undo = drag_cube(&mut client, [0.0, 0.5, 0.0], "y");
    assert!(
        transform_of(&after_undo).contains("translation:(0.5,0.5,0.0)"),
        "the undo left the cube where the X drag put it: {}",
        transform_of(&after_undo)
    );

    // No camera selected: no inset.
    assert!(client.call(Command::CameraInset, WAIT).is_err());

    // The camera selected: its picture, a quarter of the view across and
    // down, the cube in the middle of it.
    call(
        &mut client,
        Command::Select {
            entities: vec!["Camera".to_owned()],
        },
    );
    let start = Instant::now();
    let (inset, share) = loop {
        let inset = decode(&inset_until_drawn(&mut client));
        let share = red_share(&inset);
        if share > 0.01 || start.elapsed() > WAIT {
            break (inset, share);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    assert!(
        share > 0.01,
        "the camera sees the cube: {share}; the editor logged:\n{}",
        editor.log()
    );
    let view = decode(&call(&mut client, Command::Screenshot));
    for (inset, view) in [
        (inset.width(), view.width()),
        (inset.height(), view.height()),
    ] {
        let quarter = view as f32 * 0.25;
        assert!(
            (inset as f32 - quarter).abs() <= 2.0,
            "a quarter of the view: {inset} of {view}"
        );
    }

    // Deselected, it is let go.
    call(&mut client, Command::Select { entities: vec![] });
    let start = Instant::now();
    while client.call(Command::CameraInset, WAIT).is_ok() {
        assert!(start.elapsed() < WAIT, "the inset was never let go");
        std::thread::sleep(Duration::from_millis(200));
    }
}
