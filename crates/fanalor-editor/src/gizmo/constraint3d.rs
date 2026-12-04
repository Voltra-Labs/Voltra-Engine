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
        /// The way the view looks, unit length: what picks the plane the
        /// pointer is met on.
        facing: Vec3,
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
    /// behind the ray — for a line, a line seen end-on, or a ray past its
    /// vanishing point.
    pub fn meet(&self, ray: Ray3D) -> Option<Vec3> {
        match *self {
            Self::Line {
                origin,
                direction,
                facing,
            } => {
                // Met on the plane holding the line that most faces the
                // view, then brought onto the line (Godot's and Unity's):
                // a ray past the line's vanishing point meets that plane
                // behind the eye, which is no point — the last one holds —
                // where the nearest point of two lines would leap to the
                // far side of the camera.
                let normal = (facing - direction * facing.dot(direction)).try_normalize()?;
                let hit = plane_hit(ray, origin, normal)?;
                let point = origin + direction * (hit - origin).dot(direction);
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
            Self::Line {
                origin, direction, ..
            } => origin + direction * (point - origin).dot(direction),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The Z arm at the origin, seen from (0, 1, 5) looking at it.
    fn arm() -> (Constraint, Vec3) {
        let eye = Vec3::new(0.0, 1.0, 5.0);
        let line = Constraint::Line {
            origin: Vec3::ZERO,
            direction: Vec3::Z,
            facing: (Vec3::ZERO - eye).normalize(),
        };
        (line, eye)
    }

    #[test]
    fn a_ray_below_the_vanishing_point_meets_the_arm_where_it_crosses() {
        let (line, eye) = arm();
        let ray = Ray3D {
            origin: eye,
            direction: Vec3::new(0.0, -0.1, -1.0).normalize(),
        };
        let point = line.meet(ray).expect("in front");
        // Down a metre over ten: the ground at z = −5.
        assert!(point.distance(Vec3::new(0.0, 0.0, -5.0)) < 1e-4, "{point}");
    }

    #[test]
    fn a_ray_past_the_vanishing_point_meets_nothing() {
        // Above the horizon the arm runs to: the nearest point of the two
        // lines is behind the camera (z ≈ +42 for this ray), which would
        // throw the entity there.
        let (line, eye) = arm();
        let ray = Ray3D {
            origin: eye,
            direction: Vec3::new(0.0, 0.02, -1.0).normalize(),
        };
        assert_eq!(line.meet(ray), None);
    }

    #[test]
    fn an_arm_seen_end_on_meets_nothing() {
        let line = Constraint::Line {
            origin: Vec3::ZERO,
            direction: Vec3::Z,
            facing: Vec3::NEG_Z,
        };
        let ray = Ray3D {
            origin: Vec3::new(0.1, 0.0, 5.0),
            direction: Vec3::NEG_Z,
        };
        assert_eq!(line.meet(ray), None);
    }
}
