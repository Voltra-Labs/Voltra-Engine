//! The 3D drag's arithmetic: rays met with handles, turns, scales, snaps.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::Transform3D;

use super::super::handle3d::Axis3;
use super::super::screen3d::tests::{looking, same_turn};
use super::super::screen3d::Screen3D;
use super::*;

fn screen() -> Screen3D {
    looking(Vec3::new(4.0, 3.0, 6.0), Vec3::new(1.0, 0.5, -2.0))
}

fn frame(origin: Vec3, rotation: Quat) -> GizmoFrame3D {
    GizmoFrame3D { origin, rotation }
}

fn grip(tool: Tool, handle: Handle3D, frame: GizmoFrame3D, screen: &Screen3D) -> Grip3D {
    Grip3D {
        tool,
        handle,
        frame,
        space: HandleSpace::Global,
        basis: Basis3D::of(screen, frame.origin).expect("in front"),
        start_scale: Vec3::ONE,
    }
}

/// The ray under where `point` is drawn.
fn ray_at(screen: &Screen3D, point: Vec3) -> Ray3D {
    screen
        .ray(screen.project(point).expect("in front"))
        .expect("a ray")
}

fn moved(change: Change3D) -> Vec3 {
    match change {
        Change3D::Move(delta) => delta,
        other => panic!("not a move: {other:?}"),
    }
}

fn turned(change: Change3D) -> Quat {
    match change {
        Change3D::Turn(turn) => turn,
        other => panic!("not a turn: {other:?}"),
    }
}

fn stretched(change: Change3D) -> Vec3 {
    match change {
        Change3D::Stretch(factors) => factors,
        other => panic!("not a stretch: {other:?}"),
    }
}

#[test]
fn a_move_along_an_arm_lands_where_the_ray_maths_says() {
    let screen = screen();
    let origin = Vec3::new(1.0, 0.5, -2.0);
    for (axis, rotation) in [
        (Axis3::X, Quat::IDENTITY),
        (Axis3::Y, Quat::IDENTITY),
        (Axis3::X, Quat::from_rotation_y(0.7)),
    ] {
        let frame = frame(origin, rotation);
        let direction = frame.axis(axis);
        let (from, to) = (origin + direction * 0.3, origin + direction * 1.7);
        let mut drag = Drag3D::begin(
            grip(Tool::Translate, Handle3D::Axis(axis), frame, &screen),
            ray_at(&screen, from),
        )
        .expect("the arm is met");
        let delta = moved(drag.change(ray_at(&screen, to), None));
        assert!(delta.distance(to - from) < 1e-4, "{axis:?}: {delta}");
    }
}

#[test]
fn a_move_in_a_plane_lands_where_the_ray_maths_says() {
    let screen = screen();
    let origin = Vec3::new(1.0, 0.5, -2.0);
    let frame = frame(origin, Quat::IDENTITY);
    let from = origin + Vec3::new(0.2, 0.0, 0.3);
    let to = origin + Vec3::new(-1.1, 0.0, 0.8);
    let mut drag = Drag3D::begin(
        grip(Tool::Translate, Handle3D::Plane(Axis3::Y), frame, &screen),
        ray_at(&screen, from),
    )
    .expect("the plane is met");
    let delta = moved(drag.change(ray_at(&screen, to), None));
    assert!(delta.distance(to - from) < 1e-4, "{delta}");
    assert_eq!(delta.y, 0.0, "nothing off the plane");
}

#[test]
fn the_centre_moves_in_the_plane_facing_the_view() {
    let screen = screen();
    let origin = Vec3::new(1.0, 0.5, -2.0);
    let frame = frame(origin, Quat::IDENTITY);
    let mut drag = Drag3D::begin(
        grip(Tool::Translate, Handle3D::Screen, frame, &screen),
        ray_at(&screen, origin),
    )
    .expect("met");
    let target =
        screen.project(origin).expect("in front") + fanalor_render::glam::Vec2::new(40.0, -25.0);
    let delta = moved(drag.change(screen.ray(target).expect("a ray"), None));
    assert!(delta.dot(screen.view.forward).abs() < 1e-4);
    let landed = screen.project(origin + delta).expect("in front");
    assert!(landed.distance(target) < 0.01, "under the pointer");
}

#[test]
fn a_ray_along_the_arm_holds_the_last_move() {
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let frame = frame(Vec3::ZERO, Quat::IDENTITY);
    let mut drag = Drag3D::begin(
        grip(Tool::Translate, Handle3D::Axis(Axis3::X), frame, &screen),
        ray_at(&screen, Vec3::new(0.2, 0.0, 0.0)),
    )
    .expect("met");
    let first = moved(drag.change(ray_at(&screen, Vec3::new(0.7, 0.0, 0.0)), None));
    let along = Ray3D {
        origin: Vec3::new(-10.0, 0.0, 0.0),
        direction: Vec3::X,
    };
    assert_eq!(moved(drag.change(along, None)), first);
}

#[test]
fn a_ring_turns_about_the_global_or_the_local_axis() {
    // Turned a quarter about Y, the entity's own X is the world's −Z. The
    // X ring dragged a quarter turn turns it about world X in global space
    // and about its own X in local: start then the turn, or the turn then
    // start.
    let start = Quat::from_rotation_y(FRAC_PI_2);
    let entity = Transform3D::default().with_rotation(start);
    let quarter = Quat::from_rotation_x(FRAC_PI_2);
    for (space, expected) in [
        (HandleSpace::Global, quarter * start),
        (HandleSpace::Local, start * quarter),
    ] {
        let rotation = match space {
            HandleSpace::Global => Quat::IDENTITY,
            HandleSpace::Local => start,
        };
        let frame = frame(Vec3::ZERO, rotation);
        let screen = screen();
        let mut grip = grip(Tool::Rotate, Handle3D::Ring(Axis3::X), frame, &screen);
        grip.space = space;
        let mut drag = Drag3D::begin_at(grip, frame.axis(Axis3::Y));
        drag.change_at(frame.axis(Axis3::Y) + frame.axis(Axis3::Z), None);
        let turn = turned(drag.change_at(frame.axis(Axis3::Z), None));
        let after = Change3D::Turn(turn).apply(&frame, &entity);
        assert!(
            same_turn(after.rotation, expected, 1e-4),
            "{space:?}: {:?}",
            after.rotation
        );
    }
}

#[test]
fn a_turn_from_the_pointer_follows_the_ring_and_keeps_going() {
    // The Y ring seen from above at an angle: the pointer carried round it
    // three quarters of a turn reads 270°, not −90°.
    let screen = looking(Vec3::new(0.0, 6.0, 4.0), Vec3::ZERO);
    let frame = frame(Vec3::ZERO, Quat::IDENTITY);
    let on_ring = |angle: f32| Vec3::new(angle.cos(), 0.0, -angle.sin());
    let mut drag = Drag3D::begin(
        grip(Tool::Rotate, Handle3D::Ring(Axis3::Y), frame, &screen),
        ray_at(&screen, on_ring(0.0)),
    )
    .expect("met");
    let mut turn = Quat::IDENTITY;
    for step in 1..=6 {
        turn = turned(drag.change(ray_at(&screen, on_ring(step as f32 * FRAC_PI_4)), None));
    }
    let expected = Quat::from_rotation_y(6.0 * FRAC_PI_4);
    assert!(same_turn(turn, expected, 1e-4), "{turn:?}");
    let (axis, angle) = turn.to_axis_angle();
    assert!(axis.distance(Vec3::Y) < 1e-4 && (angle - 6.0 * FRAC_PI_4).abs() < 1e-4);
}

#[test]
fn a_ring_seen_edge_on_turns_by_the_drag_along_its_near_side() {
    // Looking straight along −Z, the X ring is a vertical line on screen:
    // no angle round it can be read off the pointer. Dragging down by the
    // ring's radius turns it a radian, its near side (+Z) going down.
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let frame = frame(Vec3::ZERO, Quat::IDENTITY);
    let grip = grip(Tool::Rotate, Handle3D::Ring(Axis3::X), frame, &screen);
    let radius = RING_RADIUS * grip.basis.per_point;
    let mut drag = Drag3D::begin(grip, ray_at(&screen, Vec3::new(0.0, 0.2, 0.0))).expect("met");
    let turn = turned(drag.change(ray_at(&screen, Vec3::new(0.0, 0.2 - radius, 0.0)), None));
    assert!(
        same_turn(turn, Quat::from_rotation_x(1.0), 1e-4),
        "{turn:?}"
    );
    assert!(
        (turn * Vec3::Z).y < 0.0,
        "the near side follows the pointer"
    );
}

#[test]
fn the_view_ring_turns_about_the_line_of_sight() {
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let frame = frame(Vec3::ZERO, Quat::IDENTITY);
    let mut drag = Drag3D::begin(
        grip(Tool::Rotate, Handle3D::ViewRing, frame, &screen),
        ray_at(&screen, Vec3::new(1.0, 0.0, 0.0)),
    )
    .expect("met");
    // From +X to +Y, seen from +Z: a quarter counter-clockwise, about +Z.
    let turn = turned(drag.change(ray_at(&screen, Vec3::new(0.0, 1.0, 0.0)), None));
    assert!(same_turn(turn, Quat::from_rotation_z(FRAC_PI_2), 1e-4));
}

#[test]
fn a_free_turn_rolls_the_front_toward_the_drag() {
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let frame = frame(Vec3::ZERO, Quat::IDENTITY);
    let mut drag = Drag3D::begin(
        grip(Tool::Rotate, Handle3D::Trackball, frame, &screen),
        ray_at(&screen, Vec3::ZERO),
    )
    .expect("met");
    let turn = turned(drag.change(ray_at(&screen, Vec3::new(0.1, 0.0, 0.0)), None));
    let front = turn * Vec3::Z;
    assert!(
        front.x > 0.0 && front.y.abs() < 1e-5,
        "the front went right: {front}"
    );
}

#[test]
fn an_arm_scales_by_the_ratio_of_distances_and_the_centre_by_the_drag() {
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let frame = frame(Vec3::ZERO, Quat::IDENTITY);
    let mut drag = Drag3D::begin_at(
        grip(Tool::Scale, Handle3D::Axis(Axis3::X), frame, &screen),
        Vec3::new(0.4, 0.0, 0.0),
    );
    let factors = stretched(drag.change_at(Vec3::new(0.8, 0.3, 0.0), None));
    assert!(
        factors.distance(Vec3::new(2.0, 1.0, 1.0)) < 1e-5,
        "{factors}"
    );
    let mut uniform = Drag3D::begin(
        grip(Tool::Scale, Handle3D::Uniform, frame, &screen),
        ray_at(&screen, Vec3::ZERO),
    )
    .expect("met");
    let o = screen.project(Vec3::ZERO).expect("in front");
    let right = screen
        .ray(o + fanalor_render::glam::Vec2::new(AXIS_LENGTH, 0.0))
        .expect("a ray");
    let factors = stretched(uniform.change(right, None));
    assert!(factors.distance(Vec3::splat(2.0)) < 1e-3, "{factors}");
}

#[test]
fn snapping_moves_onto_the_grid_turns_by_the_angle_and_scales_by_the_step() {
    let screen = screen();
    // Global: the origin lands on the half-metre grid, on X alone.
    let origin = Vec3::new(0.3, 0.1, 0.0);
    let mut drag = Drag3D::begin_at(
        grip(
            Tool::Translate,
            Handle3D::Axis(Axis3::X),
            frame(origin, Quat::IDENTITY),
            &screen,
        ),
        origin,
    );
    let delta = moved(drag.change_at(origin + Vec3::new(0.4, 0.0, 0.0), Some(0.5)));
    assert!(
        (origin + delta).distance(Vec3::new(0.5, 0.1, 0.0)) < 1e-6,
        "{delta}"
    );
    // Local: whole steps along the turned arm, wherever that lands.
    let turned_frame = frame(origin, Quat::from_rotation_z(0.3));
    let mut local = grip(
        Tool::Translate,
        Handle3D::Axis(Axis3::X),
        turned_frame,
        &screen,
    );
    local.space = HandleSpace::Local;
    let mut drag = Drag3D::begin_at(local, origin);
    let along = turned_frame.axis(Axis3::X);
    let delta = moved(drag.change_at(origin + along * 0.7, Some(0.5)));
    assert!(delta.distance(along * 0.5) < 1e-6, "{delta}");
    // A turn of 20° lands on 15°.
    let mut drag = Drag3D::begin_at(
        grip(
            Tool::Rotate,
            Handle3D::Ring(Axis3::Y),
            frame(Vec3::ZERO, Quat::IDENTITY),
            &screen,
        ),
        Vec3::X,
    );
    let twenty = 20f32.to_radians();
    let turn = turned(drag.change_at(
        Vec3::new(twenty.cos(), 0.0, -twenty.sin()),
        Some(15f32.to_radians()),
    ));
    assert!(same_turn(
        turn,
        Quat::from_rotation_y(15f32.to_radians()),
        1e-5
    ));
    // A scale of 1.6 lands on 1.5, by quarters.
    let mut drag = Drag3D::begin_at(
        grip(
            Tool::Scale,
            Handle3D::Axis(Axis3::X),
            frame(Vec3::ZERO, Quat::IDENTITY),
            &screen,
        ),
        Vec3::new(1.0, 0.0, 0.0),
    );
    let factors = stretched(drag.change_at(Vec3::new(1.6, 0.0, 0.0), Some(0.25)));
    assert!(
        factors.distance(Vec3::new(1.5, 1.0, 1.0)) < 1e-6,
        "{factors}"
    );
}

#[test]
fn the_selection_turns_and_stretches_about_the_origin() {
    let pivot = frame(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY);
    let other = Transform3D::from_translation(Vec3::new(2.0, 0.0, 0.0));
    let turned = Change3D::Turn(Quat::from_rotation_y(FRAC_PI_2)).apply(&pivot, &other);
    assert!(turned.translation.distance(Vec3::new(1.0, 0.0, -1.0)) < 1e-5);
    assert!(same_turn(
        turned.rotation,
        Quat::from_rotation_y(FRAC_PI_2),
        1e-5
    ));
    let stretched = Change3D::Stretch(Vec3::new(3.0, 1.0, 1.0)).apply(&pivot, &other);
    assert!(stretched.translation.distance(Vec3::new(4.0, 0.0, 0.0)) < 1e-5);
    assert_eq!(stretched.scale, Vec3::new(3.0, 1.0, 1.0));
    let moved = Change3D::Move(Vec3::Y).apply(&pivot, &other);
    assert_eq!(moved.translation, Vec3::new(2.0, 1.0, 0.0));
    // Never to exactly nothing.
    let flat = Change3D::Stretch(Vec3::new(0.0, 1.0, 1.0)).apply(&pivot, &other);
    assert!(flat.scale.x.abs() >= 1e-3);
}

#[test]
fn a_free_drag_moves_by_the_difference_and_scales_by_the_ratio() {
    let screen = screen();
    let mut drag = grip(
        Tool::Translate,
        Handle3D::Screen,
        frame(Vec3::ZERO, Quat::IDENTITY),
        &screen,
    )
    .free(Vec3::new(1.0, 1.0, 1.0));
    let delta = moved(drag.change_at(Vec3::new(2.0, -1.0, 4.0), None));
    assert_eq!(delta, Vec3::new(1.0, -2.0, 3.0));
    let mut grown = grip(
        Tool::Scale,
        Handle3D::Uniform,
        frame(Vec3::ZERO, Quat::IDENTITY),
        &screen,
    )
    .free(Vec3::new(0.0, 1.0, 0.0));
    let factors = stretched(grown.change_at(Vec3::new(3.0, 0.0, 0.0), None));
    assert!(factors.distance(Vec3::splat(3.0)) < 1e-6, "{factors}");
}

mod limits;
