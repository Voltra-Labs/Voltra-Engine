use super::super::handle::CENTRE_HALF;
use super::super::handle3d::Handle3D;
use fanalor_render::glam::Quat;

use super::super::screen3d::tests::looking;
use super::*;

fn frame_at(origin: Vec3) -> GizmoFrame3D {
    GizmoFrame3D {
        origin,
        rotation: Quat::IDENTITY,
    }
}

/// The view from a little above and to the side, `distance` away, so
/// no axis is end-on.
fn oblique(distance: f32) -> Screen3D {
    looking(Vec3::new(0.6, 0.5, 0.62).normalize() * distance, Vec3::ZERO)
}

#[test]
fn the_arms_are_the_same_size_on_screen_near_and_far() {
    // Looking straight down −Z, X and Y lie across the view: each arm
    // is 60 points whatever the distance, to a point.
    for distance in [0.5, 500.0] {
        let screen = looking(Vec3::new(0.0, 0.0, distance), Vec3::ZERO);
        let layout =
            Layout3D::new(Tool::Translate, &screen, &frame_at(Vec3::ZERO)).expect("in front");
        for axis in [Axis3::X, Axis3::Y] {
            let arm = layout.arms[axis.index()];
            let length = arm.tip.distance(layout.origin);
            assert!(
                (length - AXIS_LENGTH).abs() <= 1.0,
                "{distance} m: {length}"
            );
        }
    }
}

#[test]
fn the_layout_is_the_same_in_points_at_half_a_metre_and_five_hundred() {
    for tool in Tool::ALL {
        let near = Layout3D::new(tool, &oblique(0.5), &frame_at(Vec3::ZERO)).expect("near");
        let far = Layout3D::new(tool, &oblique(500.0), &frame_at(Vec3::ZERO)).expect("far");
        for (a, b) in near.arms.iter().zip(&far.arms) {
            assert!(a.tip.distance(b.tip) <= 1.0, "{tool:?} arm {:?}", a.axis);
        }
        for (a, b) in near.rings.iter().zip(&far.rings) {
            for (p, q) in a.points.iter().zip(&b.points) {
                assert!(p.0.distance(q.0) <= 1.0, "{tool:?} ring {:?}", a.axis);
            }
        }
        for (a, b) in near.planes.iter().zip(&far.planes) {
            for (p, q) in a.corners.iter().zip(&b.corners) {
                assert!(p.distance(*q) <= 1.0, "{tool:?} plane {:?}", a.normal);
            }
        }
    }
}

#[test]
fn a_ring_seen_face_on_is_its_radius_round() {
    for distance in [0.5, 500.0] {
        let screen = looking(Vec3::new(0.0, 0.0, distance), Vec3::ZERO);
        let layout = Layout3D::new(Tool::Rotate, &screen, &frame_at(Vec3::ZERO)).expect("in front");
        let z = &layout.rings[Axis3::Z.index()];
        for (point, front) in &z.points {
            assert!((point.distance(layout.origin) - RING_RADIUS).abs() <= 1.0);
            assert!(front, "a ring facing the eye is all front");
        }
    }
}

#[test]
fn an_axis_seen_end_on_fades_and_cannot_be_grabbed() {
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let layout = Layout3D::new(Tool::Translate, &screen, &frame_at(Vec3::ZERO)).expect("in front");
    let z = layout.arms[Axis3::Z.index()];
    assert!(z.tip.distance(layout.origin) < 1.0, "Z points at the eye");
    assert_eq!(z.alpha, 0.0);
    assert!(!z.grabbable);
    assert_eq!(layout.arms[Axis3::X.index()].alpha, 1.0);
    // The planes holding Z are seen edge-on; the XY one faces the eye.
    assert!(!layout.planes[Axis3::X.index()].grabbable);
    assert!(!layout.planes[Axis3::Y.index()].grabbable);
    assert!(layout.planes[Axis3::Z.index()].grabbable);
    // Half-way along the end-on arm is the centre square; just past it,
    // nothing — not Z.
    let past = layout.origin + Vec2::new(CENTRE_HALF + 1.0, CENTRE_HALF + 1.0);
    assert_ne!(layout.handle_at(past), Some(Handle3D::Axis(Axis3::Z)));
}

#[test]
fn an_arm_fades_between_its_two_lengths() {
    assert_eq!(fade(FADE_OUT, FADE_OUT, FADE_IN), 0.0);
    assert_eq!(fade(FADE_IN, FADE_OUT, FADE_IN), 1.0);
    assert!((fade(GRAB_FROM, FADE_OUT, FADE_IN) - 0.5).abs() < 1e-6);
    // Turned 80° toward the eye, an arm is cos 80° ≈ 0.17 long: faded,
    // not grabbable; turned 60°, half long and whole.
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    for (degrees, grabbable) in [(80.0f32, false), (60.0, true)] {
        let frame = GizmoFrame3D {
            origin: Vec3::ZERO,
            rotation: Quat::from_rotation_y(degrees.to_radians()),
        };
        let layout = Layout3D::new(Tool::Scale, &screen, &frame).expect("in front");
        let x = layout.arms[Axis3::X.index()];
        assert_eq!(x.grabbable, grabbable, "{degrees}°");
        assert!(x.alpha < 1.0 || grabbable);
    }
}

#[test]
fn each_part_grabs_where_it_is_drawn() {
    let screen = oblique(5.0);
    let frame = frame_at(Vec3::ZERO);
    let moving = Layout3D::new(Tool::Translate, &screen, &frame).expect("in front");
    assert_eq!(moving.handle_at(moving.origin), Some(Handle3D::Screen));
    for arm in &moving.arms {
        let on = moving.origin.lerp(arm.tip, 0.9);
        assert_eq!(moving.handle_at(on), Some(Handle3D::Axis(arm.axis)));
    }
    for square in &moving.planes {
        let middle = square.corners.iter().copied().sum::<Vec2>() / 4.0;
        assert_eq!(
            moving.handle_at(middle),
            Some(Handle3D::Plane(square.normal))
        );
    }
    let scaling = Layout3D::new(Tool::Scale, &screen, &frame).expect("in front");
    assert_eq!(scaling.handle_at(scaling.origin), Some(Handle3D::Uniform));
    let turning = Layout3D::new(Tool::Rotate, &screen, &frame).expect("in front");
    for ring in &turning.rings {
        // Where two rings cross either could be meant: test the front
        // point furthest from every other ring.
        let others: Vec<Vec2> = turning
            .rings
            .iter()
            .filter(|other| other.axis != ring.axis)
            .flat_map(|other| other.points.iter().map(|p| p.0))
            .collect();
        let clear = |p: Vec2| {
            others
                .iter()
                .map(|q| q.distance(p))
                .fold(f32::INFINITY, f32::min)
        };
        let on = ring
            .points
            .windows(2)
            .filter(|pair| pair[0].1 && pair[1].1)
            .map(|pair| pair[0].0.lerp(pair[1].0, 0.5))
            .max_by(|a, b| clear(*a).total_cmp(&clear(*b)))
            .expect("a front half");
        assert_eq!(turning.handle_at(on), Some(Handle3D::Ring(ring.axis)));
    }
    let outer = turning.origin + Vec2::new(0.0, -VIEW_RING_RADIUS);
    assert_eq!(turning.handle_at(outer), Some(Handle3D::ViewRing));
    let far_out = turning.origin + Vec2::new(0.0, -VIEW_RING_RADIUS * 2.0);
    assert_eq!(turning.handle_at(far_out), None);
}

#[test]
fn the_far_half_of_a_ring_is_not_grabbed() {
    // From above at 45°, the Y ring is an ellipse whose half toward the
    // eye (+Z) is the lower one on screen; its far half is drawn but not
    // grabbed.
    let screen = looking(Vec3::new(0.0, 3.0, 3.0), Vec3::ZERO);
    let layout = Layout3D::new(Tool::Rotate, &screen, &frame_at(Vec3::ZERO)).expect("front");
    let y = &layout.rings[Axis3::Y.index()];
    let front = y.points.iter().filter(|(_, front)| *front).count();
    assert!(
        (RING_SEGMENTS / 2..=RING_SEGMENTS / 2 + 3).contains(&front),
        "{front} of {} in front",
        y.points.len()
    );
    let furthest_back = y.points[RING_SEGMENTS / 2];
    assert!(!furthest_back.1, "−Z is the far side");
    assert!(
        furthest_back.0.y < layout.origin.y,
        "drawn above the centre"
    );
    assert_ne!(
        layout.handle_at(furthest_back.0),
        Some(Handle3D::Ring(Axis3::Y))
    );
    // Off the X ring, which crosses the Y ring at +Z.
    let nearest_front = y.points[RING_SEGMENTS / 8];
    assert!(nearest_front.1 && nearest_front.0.y > layout.origin.y);
    assert_eq!(
        layout.handle_at(nearest_front.0),
        Some(Handle3D::Ring(Axis3::Y))
    );
}

#[test]
fn nothing_is_laid_out_behind_the_eye() {
    let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    assert!(Layout3D::new(Tool::Rotate, &screen, &frame_at(Vec3::new(0.0, 0.0, 9.0))).is_none());
}

#[test]
fn a_part_behind_the_eye_is_left_out_and_the_rest_kept() {
    use fanalor_render::glam::Affine3A;
    use fanalor_scene::Projection3D;
    // A 170° view five metres off: the Z arm, toward the eye, is some
    // eleven metres long at this depth and reaches behind it.
    let view = Projection3D::Perspective {
        fov_y_degrees: 170.0,
        near: 0.1,
        far: None,
    }
    .view(
        Affine3A::from_translation(Vec3::new(0.0, 0.0, 5.0)),
        800.0 / 600.0,
    );
    let screen = Screen3D::new(view, Vec2::new(800.0, 600.0)).expect("an area");
    let layout =
        Layout3D::new(Tool::Translate, &screen, &frame_at(Vec3::ZERO)).expect("origin in front");
    let arms: Vec<Axis3> = layout.arms.iter().map(|arm| arm.axis).collect();
    assert_eq!(arms, vec![Axis3::X, Axis3::Y]);
    assert!(layout.planes.iter().all(|square| square.normal == Axis3::Z));
}
