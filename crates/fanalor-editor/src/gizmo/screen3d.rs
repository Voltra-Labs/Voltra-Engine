//! The 3D view as the gizmo sees it: points projected to the view's
//! points, the pointer's ray back into the world, and how many metres a
//! point covers at a depth — the one number that keeps a handle the same
//! size on screen however far away it is.
//!
//! Points are the view rectangle's own, from its top left, y down — the
//! frame the 2D gizmo's handles are in, so the grab margin and the
//! handle sizes in [`super::handle`] mean the same thing in both views.

use fanalor_render::glam::{Vec2, Vec3};
use fanalor_render::render3d::View3D;

/// A ray: where it starts and which way it goes, unit length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray3D {
    /// Where it starts: the eye in perspective, the eye's plane in
    /// orthographic.
    pub origin: Vec3,
    /// Which way it goes, unit length.
    pub direction: Vec3,
}

impl Ray3D {
    /// The point `t` metres along it.
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }
}

/// A 3D view and the size of the rectangle it is shown in, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen3D {
    /// The camera's view and projection.
    pub view: View3D,
    /// The view rectangle's size, points.
    pub size: Vec2,
}

impl Screen3D {
    /// `view` shown `size` points across; `None` for a size with no area,
    /// which every conversion below would divide by.
    pub fn new(view: View3D, size: Vec2) -> Option<Self> {
        (size.x >= 1.0 && size.y >= 1.0 && size.is_finite()).then_some(Self { view, size })
    }

    /// Where `point` lands, in points from the rectangle's top left; `None`
    /// behind the eye or not a number. Off the rectangle is still an
    /// answer: half an arm may be on screen.
    pub fn project(&self, point: Vec3) -> Option<Vec2> {
        let clip = self.view.view_projection() * point.extend(1.0);
        if !clip.is_finite() || clip.w <= 1.0e-6 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(Vec2::new(
            (ndc.x + 1.0) * 0.5 * self.size.x,
            (1.0 - ndc.y) * 0.5 * self.size.y,
        ))
    }

    /// The ray under the point `at`, from the eye (perspective) or the
    /// eye's plane (orthographic), through the view's own matrices rather
    /// than by unprojecting two depths: two points a near plane apart lose
    /// the direction's precision a few hundred metres out.
    pub fn ray(&self, at: Vec2) -> Option<Ray3D> {
        let ndc = Vec2::new(
            at.x / self.size.x * 2.0 - 1.0,
            1.0 - at.y / self.size.y * 2.0,
        );
        let projection = self.view.projection;
        let (sx, sy) = (projection.x_axis.x, projection.y_axis.y);
        if sx.abs() <= f32::EPSILON || sy.abs() <= f32::EPSILON || !ndc.is_finite() {
            return None;
        }
        let across = Vec2::new(ndc.x / sx, ndc.y / sy);
        let (origin, direction) = if self.view.is_orthographic() {
            (across.extend(0.0), Vec3::NEG_Z)
        } else {
            (Vec3::ZERO, across.extend(-1.0))
        };
        let to_world = self.view.view.inverse();
        let ray = Ray3D {
            origin: to_world.transform_point3(origin),
            direction: to_world.transform_vector3(direction).normalize_or_zero(),
        };
        (ray.origin.is_finite() && ray.direction != Vec3::ZERO && ray.direction.is_finite())
            .then_some(ray)
    }

    /// How many metres one point covers at `point`'s depth, across the
    /// view's plane; `None` behind or at the eye. Exact for both
    /// projections: a perspective view shows `2·depth·tan(fov/2)` metres
    /// over its height, an orthographic one its height whatever the depth.
    pub fn metres_per_point(&self, point: Vec3) -> Option<f32> {
        let sy = self.view.projection.y_axis.y;
        if sy.abs() <= f32::EPSILON {
            return None;
        }
        let height = 2.0 / sy.abs();
        let metres = if self.view.is_orthographic() {
            height
        } else {
            let depth = self.view.depth(point);
            if depth <= 1.0e-4 {
                return None;
            }
            height * depth
        };
        let per_point = metres / self.size.y;
        (per_point.is_finite() && per_point > 0.0).then_some(per_point)
    }

    /// The unit vector from `point` toward the eye: what decides which side
    /// of a handle faces the viewer.
    pub fn toward_eye(&self, point: Vec3) -> Vec3 {
        if self.view.is_orthographic() {
            -self.view.forward
        } else {
            (self.view.eye - point)
                .try_normalize()
                .unwrap_or(-self.view.forward)
        }
    }

    /// The view's right and up in the world, unit length.
    pub fn right_up(&self) -> (Vec3, Vec3) {
        let to_world = self.view.view.inverse();
        (
            to_world.transform_vector3(Vec3::X).normalize_or_zero(),
            to_world.transform_vector3(Vec3::Y).normalize_or_zero(),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use fanalor_render::glam::{Affine3A, Quat};

    use super::*;

    /// The editor camera's perspective view from `eye` looking at
    /// `target`, 800 × 600.
    pub(crate) fn looking(eye: Vec3, target: Vec3) -> Screen3D {
        let mut camera = crate::view3d::camera::ViewportCamera3D::default();
        assert!(camera.look_at(eye, target), "a view");
        let view = camera.projection().view(camera.placement(), 800.0 / 600.0);
        Screen3D::new(view, Vec2::new(800.0, 600.0)).expect("an area")
    }

    /// Whether two quaternions are the same turn, to `tolerance` in their
    /// components (`q` and `−q` alike). Not `angle_between`, whose `f32`
    /// arc cosine is about 10⁻³ wrong for two equal turns.
    pub(crate) fn same_turn(a: Quat, b: Quat, tolerance: f32) -> bool {
        (a - b).length().min((a + b).length()) < tolerance
    }

    #[test]
    fn a_projected_point_casts_a_ray_back_through_itself() {
        let screen = looking(Vec3::new(3.0, 4.0, 10.0), Vec3::ZERO);
        for point in [
            Vec3::ZERO,
            Vec3::new(1.0, -0.5, 2.0),
            Vec3::new(-2.0, 1.0, -3.0),
        ] {
            let at = screen.project(point).expect("in front");
            let ray = screen.ray(at).expect("a ray");
            let t = (point - ray.origin).dot(ray.direction);
            assert!(ray.at(t).distance(point) < 1e-4, "{point} missed");
        }
    }

    #[test]
    fn an_orthographic_ray_is_parallel_to_the_view_and_through_the_point() {
        let placement = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(0.4),
            Vec3::new(2.0, 1.0, 50.0),
        );
        let view = View3D::orthographic(placement, 5.0, 4.0 / 3.0, 0.0, 100.0);
        let screen = Screen3D::new(view, Vec2::new(800.0, 600.0)).expect("an area");
        let point = Vec3::new(1.0, 2.0, 30.0);
        let ray = screen
            .ray(screen.project(point).expect("in front"))
            .expect("a ray");
        assert!(ray.direction.distance(view.forward) < 1e-6);
        let t = (point - ray.origin).dot(ray.direction);
        assert!(ray.at(t).distance(point) < 1e-4);
    }

    #[test]
    fn a_point_s_worth_of_metres_projects_to_one_point() {
        for distance in [0.5, 500.0] {
            let screen = looking(Vec3::new(0.0, 0.0, distance), Vec3::ZERO);
            let per_point = screen.metres_per_point(Vec3::ZERO).expect("in front");
            let a = screen.project(Vec3::ZERO).expect("in front");
            let b = screen
                .project(Vec3::new(per_point * 100.0, 0.0, 0.0))
                .expect("in front");
            assert!((a.distance(b) - 100.0).abs() < 0.01, "{distance} m");
        }
        let behind = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        assert_eq!(behind.metres_per_point(Vec3::new(0.0, 0.0, 6.0)), None);
        assert_eq!(behind.project(Vec3::new(0.0, 0.0, 6.0)), None);
    }

    #[test]
    fn a_view_with_no_area_is_refused() {
        let screen = looking(Vec3::Z, Vec3::ZERO);
        assert!(Screen3D::new(screen.view, Vec2::new(0.0, 600.0)).is_none());
        assert!(Screen3D::new(screen.view, Vec2::new(800.0, f32::NAN)).is_none());
    }
}
