//! A directional light's cascades for one view: the view cut into slices
//! by depth, each covered by a [`Cascade3D`].

use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec3, Vec4};

use super::cascade::Cascade3D;
use super::settings::ShadowSettings3D;
use super::split::cascade_splits;
use crate::render3d::view::View3D;

/// The smallest shadow map side fitted for: below it a cascade is a few
/// texels.
pub const MIN_SHADOW_RESOLUTION: u32 = 16;

/// The shadow of one directional light over one view: its cascades,
/// nearest first, and what a receiver reads them with.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowCascades3D {
    /// Which of the frame's directional lights
    /// ([`Lighting3D::directional`](crate::render3d::Lighting3D::directional))
    /// casts it.
    pub light: usize,
    /// The way the light travels, unit length.
    pub direction: Vec3,
    /// The shadow map's side, in texels: each cascade is one layer of it.
    pub resolution: u32,
    /// The cascades, nearest first: 1 to [`MAX_CASCADES`](super::MAX_CASCADES).
    pub cascades: Vec<Cascade3D>,
    /// Where shadows end, in view depth: they fade out over its last
    /// tenth.
    pub end: f32,
    /// [`ShadowSettings3D::bias`], drawn with.
    pub bias: f32,
    /// [`ShadowSettings3D::normal_bias`], drawn with.
    pub normal_bias: f32,
}

impl ShadowCascades3D {
    /// The cascades of `settings` for the directional light at index
    /// `light`, travelling along `direction`, over `view`, in a map of
    /// `resolution`² texels a layer (at least [`MIN_SHADOW_RESOLUTION`]).
    ///
    /// The view from its near plane to `max_distance` — or its far plane,
    /// if nearer — is cut by [`cascade_splits`]; each slice is covered by
    /// its bounding sphere ([`Cascade3D::around`]). `None` when nothing
    /// can be fitted: no direction, a distance that is not a positive
    /// number, a projection that does not invert, or a view that ends
    /// before its near plane.
    pub fn fit(
        view: &View3D,
        light: usize,
        direction: Vec3,
        settings: &ShadowSettings3D,
        resolution: u32,
    ) -> Option<Self> {
        let settings = settings.sanitized()?;
        let direction = direction.normalize_or_zero();
        if direction == Vec3::ZERO || !direction.is_finite() {
            return None;
        }
        let resolution = resolution.max(MIN_SHADOW_RESOLUTION);
        let unproject = view.projection.inverse();
        let to_world = view.view.inverse();
        if !unproject.is_finite() || !to_world.is_finite() {
            return None;
        }
        let (near, far) = depth_range(&unproject);
        // An orthographic view may start at 0: the logarithmic split needs
        // a positive start.
        let start = near.max(settings.max_distance * 1.0e-4);
        let end = settings.max_distance.min(far);
        // Not past the start — or not a number.
        if end.partial_cmp(&start) != Some(std::cmp::Ordering::Greater) {
            return None;
        }
        let count = settings.cascades as usize;
        let splits = cascade_splits(start, end, count, settings.split_blend);
        // Up along world Y unless the light is nearly vertical: fixed for a
        // light, so the texel grid does not turn as the camera does.
        let up = if direction.y.abs() > 0.99 {
            Vec3::NEG_Z
        } else {
            Vec3::Y
        };
        let light_view = look_to_mat4(Vec3::ZERO, direction, up);
        let cascades = (0..count)
            .map(|i| {
                let from = if i == 0 { start } else { splits[i - 1] };
                let (center, radius) = slice_sphere(&unproject, from, splits[i]);
                let center = to_world.transform_point3(center);
                Cascade3D::around(light_view, center, radius, resolution, splits[i])
            })
            .collect();
        Some(Self {
            light,
            direction,
            resolution,
            cascades,
            end,
            bias: settings.bias,
            normal_bias: settings.normal_bias,
        })
    }
}

/// The near and far view depths of the projection `unproject` inverts —
/// reversed Z, so the near plane is NDC depth 1 and the far one 0 —
/// infinity for an infinite perspective.
fn depth_range(unproject: &Mat4) -> (f32, f32) {
    let depth = |z: f32| {
        let p = *unproject * Vec4::new(0.0, 0.0, z, 1.0);
        if p.w.abs() < 1.0e-12 {
            f32::INFINITY
        } else {
            -p.z / p.w
        }
    };
    let (near, far) = (depth(1.0), depth(0.0));
    (near, if far.is_finite() { far } else { f32::INFINITY })
}

/// A sphere around the part of the view between depths `from` and `to`,
/// in view space: its centre on the line through the two faces' centres,
/// where the farthest corner of each face is as far (else at the far
/// face), and the radius reaching every corner. It depends on the
/// projection alone, never on where the camera is or how it turns.
fn slice_sphere(unproject: &Mat4, from: f32, to: f32) -> (Vec3, f32) {
    let at = |x: f32, y: f32, z: f32| unproject.project_point3(Vec3::new(x, y, z));
    let mut corners = [Vec3::ZERO; 8];
    for (i, (x, y)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        // Along the corner's ray: from the near plane (reversed Z: 1) to a
        // point further out — parallel rays in an orthographic view.
        let a = at(x, y, 1.0);
        let b = at(x, y, 0.5);
        let along = |depth: f32| a + (b - a) * ((depth + a.z) / (a.z - b.z));
        corners[i] = along(from);
        corners[i + 4] = along(to);
    }
    let near_center = corners[..4].iter().copied().sum::<Vec3>() / 4.0;
    let far_center = corners[4..].iter().copied().sum::<Vec3>() / 4.0;
    let reach = |center: Vec3, face: &[Vec3]| {
        face.iter()
            .map(|c| c.distance_squared(center))
            .fold(0.0, f32::max)
    };
    let (a2, b2) = (
        reach(near_center, &corners[..4]),
        reach(far_center, &corners[4..]),
    );
    let axis = far_center - near_center;
    let length = axis.length();
    let center = if length > 0.0 {
        let t = ((length * length + b2 - a2) / (2.0 * length)).clamp(0.0, length);
        near_center + axis / length * t
    } else {
        near_center
    };
    let radius = corners
        .iter()
        .map(|c| c.distance(center))
        .fold(0.0, f32::max);
    (center, radius)
}

#[cfg(test)]
mod tests;
