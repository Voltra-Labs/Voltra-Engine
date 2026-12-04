use fanalor_render::render3d::View3D;

use super::*;

/// Somewhere that is not the default, so a gesture that ignores the state
/// cannot pass by coincidence.
fn placed() -> ViewportCamera3D {
    let mut camera = ViewportCamera3D::default();
    assert!(camera.look_at(Vec3::new(3.0, 4.0, 7.0), Vec3::new(-1.0, 0.5, 2.0)));
    camera
}

fn close(a: Vec3, b: Vec3, tolerance: f32) -> bool {
    (a - b).length() <= tolerance
}

#[test]
fn orbit_keeps_the_pivot_and_its_distance() {
    let mut camera = placed();
    let pivot = camera.pivot();
    let distance = (camera.eye() - pivot).length();
    for delta in [
        Vec2::new(40.0, 0.0),
        Vec2::new(0.0, -25.0),
        Vec2::new(-300.0, 170.0),
        Vec2::new(1.0e4, -1.0e4),
    ] {
        camera.orbit(delta);
        assert_eq!(camera.pivot(), pivot, "the pivot does not move");
        let now = (camera.eye() - camera.pivot()).length();
        assert!(
            (now - distance).abs() <= 1.0e-5 * distance.max(1.0),
            "{now} against {distance}"
        );
    }
}

#[test]
fn pan_moves_pivot_and_eye_together_by_the_pointer_at_the_pivot() {
    let mut camera = placed();
    let (pivot, eye) = (camera.pivot(), camera.eye());
    let height = 600.0;
    camera.pan(Vec2::new(30.0, -12.0), height);
    let moved_pivot = camera.pivot() - pivot;
    let moved_eye = camera.eye() - eye;
    assert!(moved_pivot.length() > 0.01);
    assert!(
        close(moved_pivot, moved_eye, 1.0e-5),
        "{moved_pivot} {moved_eye}"
    );
    // Dragging right moves the view left; a point at the pivot's depth
    // travels with the pointer: 30 points of 600 high is 1/20 of the
    // visible height.
    let per_point = 2.0 * camera.half_height_at_pivot() / height;
    assert!((moved_pivot.dot(camera.right()) + 30.0 * per_point).abs() < 1.0e-4);
    assert!((moved_pivot.dot(camera.up()) + 12.0 * per_point).abs() < 1.0e-4);
    assert!(moved_pivot.dot(camera.forward()).abs() < 1.0e-5, "no depth");
}

#[test]
fn dolly_scales_the_distance_and_leaves_the_pivot() {
    let mut camera = placed();
    let (pivot, distance) = (camera.pivot(), camera.distance());
    camera.dolly(2.0);
    assert_eq!(camera.pivot(), pivot);
    assert!((camera.distance() - distance * DOLLY_PER_NOTCH * DOLLY_PER_NOTCH).abs() < 1.0e-4);
    camera.dolly(-2.0);
    assert!((camera.distance() - distance).abs() < 1.0e-4);
}

#[test]
fn look_turns_about_the_eye() {
    let mut camera = placed();
    let eye = camera.eye();
    camera.look(Vec2::new(55.0, 20.0));
    assert!(close(camera.eye(), eye, 1.0e-4), "{} {eye}", camera.eye());
}

#[test]
fn fly_moves_along_the_view_at_its_speed() {
    let mut camera = ViewportCamera3D::default();
    let (eye, forward) = (camera.eye(), camera.forward());
    camera.fly(Vec3::Z, 0.5, false);
    let moved = camera.eye() - eye;
    assert!(
        close(moved, forward * camera.fly_speed() * 0.5, 1.0e-4),
        "{moved}"
    );
    let eye = camera.eye();
    camera.fly(Vec3::new(1.0, 0.0, 1.0), 1.0, true);
    let fast = (camera.eye() - eye).length();
    assert!(
        (fast - camera.fly_speed() * FAST).abs() < 1.0e-3,
        "diagonal is not faster"
    );
}

#[test]
fn frame_fits_a_sphere_touching_the_nearer_edges() {
    for (aspect, orthographic) in [(16.0 / 9.0, false), (0.5, false), (1.5, true), (0.6, true)] {
        let mut camera = placed();
        camera.orthographic = orthographic;
        let center = Vec3::new(4.0, -2.0, 9.0);
        let radius = 3.0;
        assert!(camera.frame(center, radius, aspect));
        assert_eq!(camera.pivot(), center);
        let view = view_of(&camera, aspect);
        let clip = view.view_projection();
        // Every point of the sphere's silhouette inside the picture, and the
        // furthest out on the narrow axis at its edge.
        let mut widest = 0.0f32;
        for i in 0..720 {
            let angle = i as f32 / 720.0 * std::f32::consts::TAU;
            // The silhouette of a sphere seen in perspective lies nearer
            // the eye than its centre; sample the whole sphere instead.
            for j in 0..90 {
                let polar = j as f32 / 89.0 * PI;
                let direction = Vec3::new(
                    polar.sin() * angle.cos(),
                    polar.cos(),
                    polar.sin() * angle.sin(),
                );
                let point = clip.project_point3(center + direction * radius);
                let narrow = if aspect < 1.0 { point.x } else { point.y };
                assert!(point.x.abs() <= 1.0 + 1.0e-3 && point.y.abs() <= 1.0 + 1.0e-3);
                widest = widest.max(narrow.abs());
            }
        }
        assert!(
            widest > 0.99,
            "aspect {aspect}, orthographic {orthographic}: the sphere fills {widest} of the narrow axis"
        );
    }
}

#[test]
fn frame_refuses_what_is_not_a_number_and_frames_a_point() {
    let mut camera = placed();
    let before = camera;
    assert!(!camera.frame(Vec3::NAN, 1.0, 1.0));
    assert!(!camera.frame(Vec3::ZERO, f32::INFINITY, 1.0));
    assert_eq!(camera, before);
    assert!(camera.frame(Vec3::ONE, 0.0, 1.0));
    assert!(camera.distance() >= MIN_DISTANCE);
    assert!(
        camera.distance() > MIN_FRAME_RADIUS,
        "a point is framed as a small sphere"
    );
}

#[test]
fn clamps_hold_at_the_extremes() {
    let mut camera = placed();
    camera.dolly(1.0e4);
    assert_eq!(camera.distance(), MIN_DISTANCE);
    camera.dolly(-1.0e4);
    assert_eq!(camera.distance(), MAX_DISTANCE);
    camera.change_fly_speed(1.0e4);
    assert_eq!(camera.fly_speed(), MAX_FLY_SPEED);
    camera.change_fly_speed(-1.0e4);
    assert_eq!(camera.fly_speed(), MIN_FLY_SPEED);
    camera.orbit(Vec2::new(0.0, -1.0e6));
    let up = camera.forward();
    assert!(up.y > 0.999_99, "straight up and no further: {up}");
    camera.orbit(Vec2::new(0.0, 1.0e6));
    assert!(camera.forward().y < -0.999_99);
    for _ in 0..10 {
        camera.pan(Vec2::new(1.0e9, 1.0e9), 1.0);
        camera.fly(Vec3::X, 1.0e6, true);
    }
    assert!(camera.pivot().abs().max_element() <= MAX_COORDINATE);
    // What is not a number changes nothing.
    let before = camera;
    camera.orbit(Vec2::NAN);
    camera.look(Vec2::new(f32::INFINITY, 0.0));
    camera.pan(Vec2::ONE, 0.0);
    camera.dolly(f32::NAN);
    camera.fly(Vec3::NAN, 1.0, false);
    camera.change_fly_speed(f32::NAN);
    assert!(!camera.look_at(Vec3::NAN, Vec3::ZERO));
    assert_eq!(camera, before);
    assert!(view_of(&camera, 1.0).view_projection().is_finite());
}

#[test]
fn axis_views_look_down_their_axes() {
    let mut camera = placed();
    let pivot = camera.pivot();
    for (view, forward) in [
        (AxisView::Front, Vec3::NEG_Z),
        (AxisView::Back, Vec3::Z),
        (AxisView::Right, Vec3::NEG_X),
        (AxisView::Left, Vec3::X),
        (AxisView::Top, Vec3::NEG_Y),
        (AxisView::Bottom, Vec3::Y),
    ] {
        camera.set_axis_view(view);
        assert!(close(camera.forward(), forward, 1.0e-6), "{view:?}");
        assert_eq!(camera.pivot(), pivot);
        assert_eq!(view.opposite().opposite(), view);
        assert!(
            view_of(&camera, 1.0).view_projection().is_finite(),
            "{view:?}"
        );
    }
}

#[test]
fn look_at_stands_at_the_position() {
    let mut camera = ViewportCamera3D::default();
    let (position, target) = (Vec3::new(2.0, 5.0, -3.0), Vec3::new(-4.0, 1.0, 6.0));
    assert!(camera.look_at(position, target));
    assert!(close(camera.eye(), position, 1.0e-4), "{}", camera.eye());
    assert_eq!(camera.pivot(), target);
    // Straight down keeps a yaw.
    assert!(camera.look_at(Vec3::new(0.0, 10.0, 0.0), Vec3::ZERO));
    assert!(close(camera.forward(), Vec3::NEG_Y, 1.0e-6));
}

#[test]
fn the_orthographic_view_shows_what_the_perspective_one_shows_at_the_pivot() {
    let mut camera = placed();
    let aspect = 1.5;
    let edge = camera.pivot() + camera.up() * camera.half_height_at_pivot();
    let perspective = view_of(&camera, aspect)
        .view_projection()
        .project_point3(edge);
    camera.orthographic = true;
    let orthographic = view_of(&camera, aspect)
        .view_projection()
        .project_point3(edge);
    assert!((perspective.y - 1.0).abs() < 1.0e-4, "{perspective}");
    assert!((orthographic.y - 1.0).abs() < 1.0e-4, "{orthographic}");
    // And something between the eye and the pivot is still drawn.
    let near = camera.eye() + camera.forward() * 0.01;
    let depth = view_of(&camera, aspect)
        .view_projection()
        .project_point3(near)
        .z;
    assert!((0.0..=1.0).contains(&depth), "{depth}");
}

#[test]
fn angles_wrap_into_one_turn() {
    for angle in [0.0, PI, -PI, 3.0 * PI, -7.5, 1.0e3] {
        let wrapped = wrap_angle(angle);
        assert!(wrapped > -PI && wrapped <= PI, "{angle} → {wrapped}");
        let turns = (wrapped - angle) / (2.0 * PI);
        assert!(
            (turns.round() - turns).abs() < 1.0e-3,
            "{angle} → {wrapped}"
        );
    }
}

/// The view `camera` draws through at `aspect`, as the core builds it.
fn view_of(camera: &ViewportCamera3D, aspect: f32) -> View3D {
    camera.projection().view(camera.placement(), aspect)
}

#[test]
fn the_field_of_view_stays_within_1_and_179_degrees() {
    for (set, used) in [
        (0.0, MIN_FOV_Y_DEGREES),
        (180.0, MAX_FOV_Y_DEGREES),
        (f32::NAN, 60.0),
    ] {
        let mut camera = placed();
        camera.fov_y_degrees = set;
        let half = camera.half_height_at_pivot() / camera.distance();
        let want = if set.is_nan() {
            (Projection3D::DEFAULT_FOV_Y_DEGREES.to_radians() * 0.5).tan()
        } else {
            (used.to_radians() * 0.5).tan()
        };
        assert!((half - want).abs() < 1.0e-4, "{set}: {half} vs {want}");
        assert!(view_of(&camera, 1.5).view_projection().is_finite(), "{set}");
        // A gesture that clamps (a dolly does) mends the field itself.
        camera.dolly(0.0);
        assert!(camera.fov_y_degrees.is_finite());
        assert!((MIN_FOV_Y_DEGREES..=MAX_FOV_Y_DEGREES).contains(&camera.fov_y_degrees));
    }
}
