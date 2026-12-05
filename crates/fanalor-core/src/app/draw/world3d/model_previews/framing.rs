//! Where a model's thumbnail is seen from: all of it, whatever its size.

use fanalor_render::glam::{Affine3A, Mat3, Vec3};
use fanalor_render::render3d::{Aabb3, View3D};

/// The vertical field of view a model is framed with.
const FOV_Y_DEGREES: f32 = 30.0;

/// A view seeing all of `bounds` from the front, above and to the right;
/// a unit box at the origin when there is nothing to frame.
pub(super) fn framing(bounds: Option<Aabb3>) -> View3D {
    let bounds = bounds
        .filter(Aabb3::is_finite)
        .unwrap_or_else(|| Aabb3::new(Vec3::splat(-0.5), Vec3::splat(0.5)));
    let centre = bounds.center();
    let radius = bounds.half_extents().length().max(1e-3);
    let fov = FOV_Y_DEGREES.to_radians();
    let distance = radius / (fov * 0.5).sin() * 1.05;
    let eye = centre + Vec3::new(1.0, 0.8, 1.6).normalize() * distance;
    // Looking down its −Z at the centre, +Y up: never along Y, as the
    // direction above is fixed off it.
    let forward = (centre - eye).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let placement = Affine3A::from_mat3_translation(Mat3::from_cols(right, up, -forward), eye);
    View3D::perspective(
        placement,
        fov,
        1.0,
        (distance - radius * 1.5).max(distance * 0.01),
        Some(distance + radius * 1.5),
    )
}
