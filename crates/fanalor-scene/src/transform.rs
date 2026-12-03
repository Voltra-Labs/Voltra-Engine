//! Where a thing is, how big it is, and which way it faces.

use fanalor_render::glam::{Affine2, Mat3, Vec2, Vec3};

/// The 0.4 name, where 0.4 had it; see [`crate::renamed`].
#[allow(deprecated)]
pub use crate::renamed::Transform;

/// A 2D position, rotation and scale.
///
/// `Mat3` rather than `Mat4`: a 2D affine transform needs nine floats, not
/// sixteen, and the camera promotes it on the way to the shader.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Transform2D {
    /// Where the entity is, in world units.
    pub translation: Vec2,
    /// Counter-clockwise, in radians.
    pub rotation: f32,
    /// Per axis; `1` leaves the size.
    pub scale: Vec2,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            translation: Vec2::ZERO,
            rotation: 0.0,
            // Not `Vec2::ZERO`: a default-constructed entity should be
            // visible, not collapsed to a point.
            scale: Vec2::ONE,
        }
    }
}

impl Transform2D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Transform2D";

    /// A transform at `translation`, unrotated and unscaled.
    pub fn from_translation(translation: Vec2) -> Self {
        Self {
            translation,
            ..Default::default()
        }
    }

    /// Sets the scale.
    pub fn with_scale(mut self, scale: Vec2) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the rotation, in radians counter-clockwise.
    pub fn with_rotation(mut self, radians: f32) -> Self {
        self.rotation = radians;
        self
    }

    /// Local space to world space.
    ///
    /// Scale, then rotate, then translate. Any other order makes an object's
    /// position depend on its size or facing.
    pub fn matrix(&self) -> Mat3 {
        if self.rotation == 0.0 {
            // An unturned transform — most sprites, every tile layer — needs
            // no sine or cosine, which are most of composing one: sin ±0 is
            // ±0 and cos 0 is 1, so this is `from_scale_angle_translation`'s
            // matrix to the bit, without the call.
            let (sin, cos) = (self.rotation, 1.0);
            return Mat3::from_cols(
                Vec3::new(cos * self.scale.x, sin * self.scale.x, 0.0),
                Vec3::new(-sin * self.scale.y, cos * self.scale.y, 0.0),
                Vec3::new(self.translation.x, self.translation.y, 1.0),
            );
        }
        Mat3::from_scale_angle_translation(self.scale, self.rotation, self.translation)
    }

    /// The transform an affine `matrix` describes.
    ///
    /// The inverse of [`matrix`](Self::matrix) for anything this type can
    /// produce, and the way a world-space answer — a gizmo drag, a parent's
    /// frame — comes back to the three fields an entity actually stores.
    ///
    /// **Lossy for a matrix this type could not have produced.** Scale, angle
    /// and translation cannot express shear, and a chain of parents can: a
    /// rotated child under a non-uniformly scaled parent shears, and the shear
    /// is dropped here rather than represented. Unity has the same hole and
    /// calls it skew. It only bites when a *parented* entity is manipulated in
    /// world space, which is why the editor writes local values wherever it
    /// can and comes through here only for a drag.
    pub fn from_matrix(matrix: Mat3) -> Self {
        let (scale, rotation, translation) =
            Affine2::from_mat3(matrix).to_scale_angle_translation();
        Self {
            translation,
            rotation,
            scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn apply(transform: &Transform2D, point: Vec2) -> Vec2 {
        transform.matrix().transform_point2(point)
    }

    #[test]
    fn an_unturned_matrix_is_the_general_one_to_the_bit() {
        for rotation in [0.0, -0.0] {
            let transform = Transform2D {
                translation: Vec2::new(3.5, -2.0),
                rotation,
                scale: Vec2::new(-2.0, 0.25),
            };
            let general = Mat3::from_scale_angle_translation(
                transform.scale,
                transform.rotation,
                transform.translation,
            );
            let bits = |m: Mat3| m.to_cols_array().map(f32::to_bits);
            assert_eq!(
                bits(transform.matrix()),
                bits(general),
                "rotation {rotation}"
            );
        }
    }

    #[test]
    fn default_transform_leaves_a_point_alone() {
        let point = Vec2::new(3.0, -4.0);
        assert!((apply(&Transform2D::default(), point) - point).length() < 1e-6);
    }

    #[test]
    fn translation_moves_the_point() {
        let t = Transform2D::from_translation(Vec2::new(2.0, 1.0));
        assert!((apply(&t, Vec2::ZERO) - Vec2::new(2.0, 1.0)).length() < 1e-6);
    }

    #[test]
    fn scale_multiplies_around_the_origin() {
        let t = Transform2D::default().with_scale(Vec2::new(2.0, 3.0));
        assert!((apply(&t, Vec2::new(1.0, 1.0)) - Vec2::new(2.0, 3.0)).length() < 1e-6);
    }

    #[test]
    fn rotation_is_counter_clockwise_in_radians() {
        let t = Transform2D::default().with_rotation(FRAC_PI_2);
        // +X rotated a quarter turn counter-clockwise lands on +Y.
        assert!((apply(&t, Vec2::X) - Vec2::Y).length() < 1e-6);
    }

    #[test]
    fn scale_is_applied_before_translation() {
        let t = Transform2D::from_translation(Vec2::new(10.0, 0.0)).with_scale(Vec2::splat(2.0));

        // Scale-then-translate puts this at 10 + 2; the other order would put
        // it at (1 + 10) * 2 = 22. Getting this backwards makes objects drift
        // further from the origin the bigger they are.
        assert!((apply(&t, Vec2::new(1.0, 0.0)) - Vec2::new(12.0, 0.0)).length() < 1e-6);
    }

    #[test]
    fn a_transform_survives_a_trip_through_its_matrix() {
        let t = Transform2D::from_translation(Vec2::new(-3.0, 7.0))
            .with_rotation(FRAC_PI_2 * 0.5)
            .with_scale(Vec2::new(2.0, 5.0));

        let back = Transform2D::from_matrix(t.matrix());

        assert!((back.translation - t.translation).length() < 1e-5);
        assert!((back.rotation - t.rotation).abs() < 1e-5);
        assert!((back.scale - t.scale).length() < 1e-5);
    }

    #[test]
    fn from_matrix_reads_a_composed_chain_as_one_transform() {
        // What a parented entity's world transform is: the parent's matrix
        // times the child's. With the parent scaled uniformly there is no
        // shear, so the answer is exact and the child ends up at the parent's
        // scale times its own.
        let parent =
            Transform2D::from_translation(Vec2::new(10.0, 0.0)).with_scale(Vec2::splat(2.0));
        let child = Transform2D::from_translation(Vec2::new(1.0, 0.0));

        let world = Transform2D::from_matrix(parent.matrix() * child.matrix());

        assert!((world.translation - Vec2::new(12.0, 0.0)).length() < 1e-5);
        assert!((world.scale - Vec2::splat(2.0)).length() < 1e-5);
    }

    #[test]
    fn with_scale_builds_a_uniform_square() {
        let t = Transform2D::from_translation(Vec2::ZERO).with_scale(Vec2::splat(4.0));
        assert_eq!(t.scale, Vec2::splat(4.0));
    }
}
