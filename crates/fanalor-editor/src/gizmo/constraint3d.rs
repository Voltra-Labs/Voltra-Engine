//! What a 3D handle lets a grab go along — a line, a plane — and where
//! the pointer's ray meets it.

use fanalor_render::glam::Vec3;

use super::screen3d::Ray3D;

/// Below this cosine between a ray and a line or plane, the two are taken
/// as parallel and the pointer as meeting neither.
const PARALLEL: f32 = 1.0e-4;

/// What the pointer's ray is met with: where a handle lets the grab go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Constraint {
    /// Along a line: an arm.
    Line {
        /// A point on it.
        origin: Vec3,
        /// Its direction, unit length.
        direction: Vec3,
    },
    /// On a plane: a plane square, a ring, the view plane.
    Plane {
        /// A point on it.
        origin: Vec3,
        /// Its normal, unit length.
        normal: Vec3,
    },
    /// Anywhere: a point given rather than a ray (the bridge's free move).
    Space,
}

impl Constraint {
    /// Where `ray` meets it; `None` when they are parallel, or the plane is
    /// behind the ray.
    pub fn meet(&self, ray: Ray3D) -> Option<Vec3> {
        match *self {
            Self::Line { origin, direction } => {
                // The point on the line nearest the ray.
                let b = direction.dot(ray.direction);
                let denominator = 1.0 - b * b;
                if denominator <= PARALLEL {
                    return None;
                }
                let w = origin - ray.origin;
                let (d, e) = (direction.dot(w), ray.direction.dot(w));
                let s = (b * e - d) / denominator;
                let point = origin + direction * s;
                point.is_finite().then_some(point)
            }
            Self::Plane { origin, normal } => plane_hit(ray, origin, normal),
            Self::Space => None,
        }
    }

    /// The point of it nearest `point`: a point given in the world (the
    /// bridge's) brought onto the handle.
    pub fn lay(&self, point: Vec3) -> Vec3 {
        match *self {
            Self::Line { origin, direction } => {
                origin + direction * (point - origin).dot(direction)
            }
            Self::Plane { origin, normal } => lay_on_plane(point, origin, normal),
            Self::Space => point,
        }
    }
}

fn plane_hit(ray: Ray3D, origin: Vec3, normal: Vec3) -> Option<Vec3> {
    let facing = ray.direction.dot(normal);
    if facing.abs() <= PARALLEL {
        return None;
    }
    let t = (origin - ray.origin).dot(normal) / facing;
    (t >= 0.0 && t.is_finite()).then(|| ray.at(t))
}

fn lay_on_plane(point: Vec3, origin: Vec3, normal: Vec3) -> Vec3 {
    point - normal * (point - origin).dot(normal)
}
