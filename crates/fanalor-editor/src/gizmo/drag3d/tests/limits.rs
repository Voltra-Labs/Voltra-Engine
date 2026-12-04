//! Where the 3D drag stops: a snapped centre move keeps to the view
//! plane, the uniform scale never mirrors.

use super::*;

#[test]
fn a_snapped_centre_move_stays_on_the_view_plane() {
    let screen = screen();
    let origin = Vec3::new(1.0, 0.5, -2.0);
    let grip = grip(
        Tool::Translate,
        Handle3D::Screen,
        frame(origin, Quat::IDENTITY),
        &screen,
    );
    let forward = grip.basis.forward;
    let mut drag = Drag3D::begin(grip, ray_at(&screen, origin)).expect("a grab");
    let aim = origin + grip.basis.right * 0.8 + grip.basis.up * 0.3;
    let delta = moved(drag.change(ray_at(&screen, aim), Some(0.5)));
    assert!(delta.length() > 0.1, "it moved: {delta}");
    assert!(delta.dot(forward).abs() < 1e-5, "no depth: {delta}");
}

#[test]
fn the_uniform_scale_shrinks_toward_nothing_and_no_further() {
    let screen = screen();
    let origin = Vec3::new(1.0, 0.5, -2.0);
    let grip = grip(
        Tool::Scale,
        Handle3D::Uniform,
        frame(origin, Quat::IDENTITY),
        &screen,
    );
    let (left, down) = (-grip.basis.right, -grip.basis.up);
    let mut drag = Drag3D::begin(grip, ray_at(&screen, origin)).expect("a grab");
    // Far down and left: three arms' length, a factor of 1 − 6 unclamped.
    let far = origin + (left + down) * 3.0 * AXIS_LENGTH * grip.basis.per_point;
    let factors = stretched(drag.change(ray_at(&screen, far), None));
    assert!(factors.min_element() > 0.0, "no mirror: {factors}");
}
