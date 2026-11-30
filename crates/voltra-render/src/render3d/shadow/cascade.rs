//! One cascade: a box in the light's space around a bounding sphere of a
//! slice of the view, snapped to its texels.

use glam::camera::rh::proj::directx;
use glam::{Affine3A, Mat4, Vec3};

use crate::render3d::bounds::Aabb3;

/// One layer of a directional shadow: an orthographic box looking down
/// the light, around the bounding sphere of a slice of the view.
///
/// **Stable**: the sphere's radius depends only on the view's projection
/// and the slice, not on where the camera is or how it is turned, so the
/// box never changes size; and its centre is snapped to whole texels in
/// the light's space (depth too), so as the camera moves the box steps a
/// texel at a time and every texel keeps covering the same piece of the
/// world — the shadow's edges do not shimmer. Standard depth: 0 at the
/// box's face toward the light, 1 at the far face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cascade3D {
    /// The world to the light's space: a turn only, the same for every
    /// cascade of a light.
    pub light_view: Mat4,
    /// The world to the cascade's clip space: what its layer is drawn and
    /// read through.
    pub view_proj: Mat4,
    /// The box in the light's space: `min.z` its far face, `max.z` its
    /// near face, toward the light (the light looks down −Z).
    pub min: Vec3,
    /// See `min`.
    pub max: Vec3,
    /// The view depth, in metres, where the cascade ends and the next
    /// begins.
    pub split: f32,
    /// One texel's width in the world, in metres.
    pub texel: f32,
}

impl Cascade3D {
    /// The cascade of `resolution`² texels around the sphere at `center`
    /// (in the world) of `radius`, looked at through `light_view`, ending
    /// at view depth `split`.
    ///
    /// The box is half a side of `radius` plus a texel — room for the
    /// centre's snap, which moves it by less than one — and its near face
    /// is pulled toward the light by another radius, so casters crossing it
    /// are rarely flattened ("pancaked", in the vertex stage).
    pub fn around(
        light_view: Mat4,
        center: Vec3,
        radius: f32,
        resolution: u32,
        split: f32,
    ) -> Self {
        let resolution = resolution.max(4) as f32;
        // half = radius + texel, texel = 2·half / resolution.
        let half = radius * resolution / (resolution - 2.0);
        let texel = 2.0 * half / resolution;
        let snap = |v: f32| (v / texel).floor() * texel;
        let at = light_view.transform_point3(center);
        let at = Vec3::new(snap(at.x), snap(at.y), snap(at.z));
        let min = Vec3::new(at.x - half, at.y - half, at.z - half);
        let max = Vec3::new(at.x + half, at.y + half, at.z + 2.0 * half);
        // The light looks down −Z: near and far are distances along it.
        let projection = directx::orthographic(min.x, max.x, min.y, max.y, -max.z, -min.z);
        Self {
            light_view,
            view_proj: projection * light_view,
            min,
            max,
            split,
            texel,
        }
    }

    /// Whether something within `world` (a box in the world) may cast a
    /// shadow into the cascade: it overlaps the box across the light, and
    /// is not wholly past its far face. Anything toward the light from the
    /// box may — however far — and is flattened onto its near face.
    pub fn may_shadow(&self, world: &Aabb3) -> bool {
        let turn = Affine3A::from_mat4(self.light_view);
        let light = world.transformed(&turn);
        light.max.x >= self.min.x
            && light.min.x <= self.max.x
            && light.max.y >= self.min.y
            && light.min.y <= self.max.y
            && light.max.z >= self.min.z
    }

    /// Where `world` lands in the cascade's map: `x`, `y` its texture
    /// coordinate (0 to 1, `y` down) and `z` its depth.
    pub fn map_coordinate(&self, world: Vec3) -> Vec3 {
        let clip = self.view_proj.project_point3(world);
        Vec3::new(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5, clip.z)
    }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::view::look_to_mat4;

    use super::*;

    fn down() -> Mat4 {
        look_to_mat4(Vec3::ZERO, Vec3::NEG_Y, Vec3::NEG_Z)
    }

    #[test]
    fn the_sphere_is_inside_and_its_centre_steps_in_whole_texels() {
        let cascade = Cascade3D::around(down(), Vec3::new(3.3, 0.0, -2.2), 5.0, 1024, 10.0);
        // The sphere's extremes land inside the map, its centre mid-depth
        // or nearer the far face.
        for offset in [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Z,
            Vec3::NEG_Z,
            Vec3::Y,
            Vec3::NEG_Y,
        ] {
            let at = cascade.map_coordinate(Vec3::new(3.3, 0.0, -2.2) + offset * 5.0);
            assert!(
                at.cmpge(Vec3::ZERO).all() && at.cmple(Vec3::ONE).all(),
                "{at}"
            );
        }
        assert!((cascade.texel - 10.0 / 1022.0).abs() < 1e-6);
        // Its corner sits on the texel grid.
        let grid = |v: f32| (v / cascade.texel).round() * cascade.texel;
        assert!((cascade.min.x - grid(cascade.min.x)).abs() < 1e-4);
        // A quarter texel's move is the same box or a whole texel over.
        let moved = Cascade3D::around(
            down(),
            Vec3::new(3.3 + cascade.texel * 0.25, 0.0, -2.2),
            5.0,
            1024,
            10.0,
        );
        let steps = (moved.min - cascade.min) / cascade.texel;
        assert!(steps.x == 0.0 || (steps.x - 1.0).abs() < 1e-3, "{steps}");
    }

    #[test]
    fn casters_toward_the_light_shadow_and_those_past_or_aside_do_not() {
        let cascade = Cascade3D::around(down(), Vec3::ZERO, 5.0, 512, 10.0);
        let cube = |at: Vec3| Aabb3::new(at - Vec3::splat(0.5), at + Vec3::splat(0.5));
        assert!(cascade.may_shadow(&cube(Vec3::ZERO)), "inside");
        assert!(
            cascade.may_shadow(&cube(Vec3::new(0.0, 500.0, 0.0))),
            "far up toward the light"
        );
        assert!(
            !cascade.may_shadow(&cube(Vec3::new(0.0, -50.0, 0.0))),
            "below, past the far face"
        );
        assert!(
            !cascade.may_shadow(&cube(Vec3::new(20.0, 0.0, 0.0))),
            "aside"
        );
        assert!(
            !cascade.may_shadow(&cube(Vec3::new(0.0, 3.0, -20.0))),
            "aside"
        );
    }
}
