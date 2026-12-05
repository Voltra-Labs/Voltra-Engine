//! A request and a response through their wire form.

use super::*;

#[test]
fn a_command_reads_back_from_its_line() {
    let request = Request {
        id: 7,
        command: Command::ComponentSet {
            entity: "Player".into(),
            component: "Sprite2D".into(),
            ron: "(color: (1.0, 0.0, 0.0, 1.0))".into(),
        },
    };
    let line = serde_json::to_string(&request).expect("writes");
    assert!(line.contains("\"op\":\"component_set\""), "{line}");
    assert_eq!(
        serde_json::from_str::<Request>(&line).expect("reads"),
        request
    );
    let response = Response::answer(7, Err("no such entity".into()));
    let back: Response =
        serde_json::from_str(&serde_json::to_string(&response).expect("writes")).expect("reads");
    assert_eq!(back.into_result(), Err("no such entity".to_owned()));
}

#[test]
fn the_3d_view_s_camera_is_view_camera_3d_on_the_wire_and_every_field_optional() {
    let request = Request {
        id: 3,
        command: Command::ViewCamera3D {
            position: Some([1.0, 2.0, 3.0]),
            target: None,
            projection: Some("orthographic".into()),
        },
    };
    let line = serde_json::to_string(&request).expect("writes");
    assert!(line.contains("\"op\":\"view_camera_3d\""), "{line}");
    assert_eq!(
        serde_json::from_str::<Request>(&line).expect("reads"),
        request
    );
    let bare: Request =
        serde_json::from_str(r#"{"id":4,"command":{"op":"view_camera_3d"}}"#).expect("reads");
    assert_eq!(
        bare.command,
        Command::ViewCamera3D {
            position: None,
            target: None,
            projection: None,
        }
    );
}

#[test]
fn a_drag_takes_two_numbers_a_point_in_2d_and_three_in_3d() {
    let flat: Request = serde_json::from_str(
        r#"{"id":5,"command":{"op":"drag","entity":"Box","tool":"move","from":[0,0],"to":[0.5,1]}}"#,
    )
    .expect("a 2D drag reads as it always has");
    assert_eq!(
        flat.command,
        Command::Drag {
            entity: "Box".into(),
            tool: "move".into(),
            from: DragPoint::D2([0.0, 0.0]),
            to: DragPoint::D2([0.5, 1.0]),
            axis: None,
            space: None,
        }
    );
    let deep = Request {
        id: 6,
        command: Command::Drag {
            entity: "Cube".into(),
            tool: "rotate".into(),
            from: [1.0, 0.0, 0.0].into(),
            to: [0.0, 0.0, -1.0].into(),
            axis: Some("y".into()),
            space: Some("local".into()),
        },
    };
    let line = serde_json::to_string(&deep).expect("writes");
    assert!(line.contains("\"from\":[1.0,0.0,0.0]"), "{line}");
    assert_eq!(serde_json::from_str::<Request>(&line).expect("reads"), deep);
    assert!(serde_json::from_str::<Request>(
        r#"{"id":7,"command":{"op":"drag","entity":"Box","tool":"move","from":[0],"to":[1]}}"#
    )
    .is_err());
}

#[test]
fn the_camera_inset_is_camera_inset_on_the_wire() {
    let request: Request =
        serde_json::from_str(r#"{"id":5,"command":{"op":"camera_inset"}}"#).expect("reads");
    assert_eq!(request.command, Command::CameraInset);
}

#[test]
fn a_drag_point_of_another_length_is_refused_by_name() {
    let error = serde_json::from_str::<DragPoint>("[1, 2, 3, 4]").expect_err("four numbers");
    assert!(error.to_string().contains("not 4 numbers"), "{error}");
    assert_eq!(
        serde_json::from_str::<DragPoint>("[1, 2]").expect("two"),
        DragPoint::D2([1.0, 2.0])
    );
}
