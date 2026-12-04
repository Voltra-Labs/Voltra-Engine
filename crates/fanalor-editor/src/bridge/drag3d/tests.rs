use fanalor_scene::{SceneId, Transform3D};

use super::*;
use crate::editor::Editor;

fn tools(editor: &mut Editor) -> Tools<'_> {
    Tools {
        view: &editor.view3d,
        snap: &editor.snap,
        hints: &mut editor.euler_hints,
    }
}

fn spawn(world: &mut World, transform: Transform3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, transform);
    e
}

fn local(world: &World, e: Entity) -> Transform3D {
    *world.get::<Transform3D>(e).expect("a transform")
}

#[test]
fn a_move_along_an_axis_takes_only_that_axis() {
    let mut editor = Editor::default();
    let mut world = World::new();
    let cube = spawn(
        &mut world,
        Transform3D::from_translation(Vec3::new(1.0, 0.0, 0.0)),
    );
    let points = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.5, 3.0, -1.0));
    drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Translate,
        points,
        Some("x"),
        None,
    )
    .expect("drags");
    assert!(
        local(&world, cube)
            .translation
            .distance(Vec3::new(2.5, 0.0, 0.0))
            < 1e-5
    );
    drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Translate,
        points,
        None,
        None,
    )
    .expect("drags");
    assert!(
        local(&world, cube)
            .translation
            .distance(Vec3::new(4.0, 3.0, -1.0))
            < 1e-5
    );
    drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Translate,
        points,
        Some("xz"),
        None,
    )
    .expect("drags");
    assert!(
        local(&world, cube)
            .translation
            .distance(Vec3::new(5.5, 3.0, -2.0))
            < 1e-5
    );
}

#[test]
fn a_turn_and_a_scale_snap_as_the_viewport_does() {
    let mut editor = Editor::default();
    editor.snap.enabled = true;
    editor.snap.angle = 15.0;
    editor.snap.scale = 0.25;
    let mut world = World::new();
    let cube = spawn(&mut world, Transform3D::default());
    let twenty = 20f32.to_radians();
    let points = (Vec3::X, Vec3::new(twenty.cos(), 0.0, -twenty.sin()));
    drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Rotate,
        points,
        Some("y"),
        None,
    )
    .expect("turns");
    let turned = local(&world, cube).rotation;
    let expected = Quat::from_rotation_y(15f32.to_radians());
    assert!(
        (turned - expected)
            .length()
            .min((turned + expected).length())
            < 1e-5
    );
    let degrees = editor.euler_hints.degrees(cube, turned);
    assert!(
        (degrees - Vec3::new(0.0, 15.0, 0.0)).length() < 1e-3,
        "{degrees}"
    );
    let points = (Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 1.6));
    drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Scale,
        points,
        Some("z"),
        None,
    )
    .expect("scales");
    assert!(local(&world, cube).scale.distance(Vec3::new(1.0, 1.0, 1.5)) < 1e-5);
}

#[test]
fn an_unknown_handle_or_space_is_refused_and_changes_nothing() {
    let mut editor = Editor::default();
    let mut world = World::new();
    let cube = spawn(&mut world, Transform3D::default());
    let points = (Vec3::ZERO, Vec3::X);
    assert!(drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Scale,
        points,
        Some("xy"),
        None
    )
    .is_err());
    assert!(drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Rotate,
        points,
        Some("w"),
        None
    )
    .is_err());
    assert!(drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Translate,
        points,
        None,
        Some("up")
    )
    .is_err());
    let nan = (Vec3::ZERO, Vec3::NAN);
    assert!(drag(
        tools(&mut editor),
        &mut world,
        cube,
        Tool::Translate,
        nan,
        None,
        None
    )
    .is_err());
    assert_eq!(local(&world, cube), Transform3D::default());
}
