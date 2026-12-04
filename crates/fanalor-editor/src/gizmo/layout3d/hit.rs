//! Which handle of a laid-out 3D gizmo a point is over: the projected
//! parts tested in points with the 2D grab margin.

use fanalor_render::glam::Vec2;

use super::super::handle::{CENTRE_HALF, GRAB_MARGIN, RING_RADIUS, TIP_HALF};
use super::super::handle3d::Handle3D;
use super::{Layout3D, VIEW_RING_RADIUS};
use crate::tool::Tool;

impl Layout3D {
    /// The handle under `cursor`, points, if any.
    ///
    /// The order is the 2D one, smallest target first: the centre square
    /// before the planes and arms that start round it, the axis rings
    /// before the view ring, and the free turn last, from whatever inside
    /// the rings is left.
    pub fn handle_at(&self, cursor: Vec2) -> Option<Handle3D> {
        match self.tool {
            Tool::Translate => self.on_arms(cursor, Handle3D::Screen),
            Tool::Scale => self.on_arms(cursor, Handle3D::Uniform),
            Tool::Rotate => self.on_rings(cursor),
        }
    }

    fn on_arms(&self, cursor: Vec2, centre: Handle3D) -> Option<Handle3D> {
        let d = cursor - self.origin;
        if d.x.abs() <= CENTRE_HALF && d.y.abs() <= CENTRE_HALF {
            return Some(centre);
        }
        if let Some(square) = self
            .planes
            .iter()
            .find(|square| square.grabbable && inside(cursor, &square.corners))
        {
            return Some(Handle3D::Plane(square.normal));
        }
        let reach = if self.tool == Tool::Scale {
            GRAB_MARGIN.max(TIP_HALF + 2.0)
        } else {
            GRAB_MARGIN
        };
        self.arms
            .iter()
            .filter(|arm| arm.grabbable)
            .map(|arm| (arm, distance_to_segment(cursor, self.origin, arm.tip)))
            .filter(|(_, distance)| *distance <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(arm, _)| Handle3D::Axis(arm.axis))
    }

    fn on_rings(&self, cursor: Vec2) -> Option<Handle3D> {
        let nearest = self
            .rings
            .iter()
            .filter_map(|ring| {
                ring.points
                    .windows(2)
                    .filter(|pair| pair[0].1 && pair[1].1)
                    .map(|pair| distance_to_segment(cursor, pair[0].0, pair[1].0))
                    .min_by(f32::total_cmp)
                    .map(|distance| (ring.axis, distance))
            })
            .filter(|(_, distance)| *distance <= GRAB_MARGIN)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((axis, _)) = nearest {
            return Some(Handle3D::Ring(axis));
        }
        let from_origin = cursor.distance(self.origin);
        if (from_origin - VIEW_RING_RADIUS).abs() <= GRAB_MARGIN {
            return Some(Handle3D::ViewRing);
        }
        (from_origin < RING_RADIUS).then_some(Handle3D::Trackball)
    }
}

/// Whether `p` is inside the convex polygon `corners`, in either winding.
fn inside(p: Vec2, corners: &[Vec2; 4]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let cross = (b - a).perp_dot(p - a);
        if cross.abs() <= f32::EPSILON {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    sign != 0.0
}

/// Distance from `p` to the segment `a`–`b`.
fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let span = b - a;
    let length_squared = span.length_squared();
    if length_squared <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(span) / length_squared).clamp(0.0, 1.0);
    p.distance(a + span * t)
}
