//! The 3D gizmo laid out on screen, and which handle a point is over.
//!
//! The 2D rule carried over (ARCHITECTURE "The gizmo is a persistent
//! tool, and it hit-tests in screen space"): every handle is sized in
//! **points** — [`AXIS_LENGTH`] for an arm, [`RING_RADIUS`] for a ring —
//! turned into metres at the gizmo's depth ([`Screen3D::metres_per_point`])
//! only to be projected back, and the hit test runs on the projected
//! points with the 2D [`GRAB_MARGIN`]. So the gizmo is the same size on
//! screen half a metre away and five hundred, and what is clicked is what
//! is drawn.
//!
//! An arm seen end-on shrinks toward a dot. It fades out from
//! [`FADE_IN`] of its length down to [`FADE_OUT`], and below [`GRAB_FROM`]
//! cannot be grabbed: a drag along a line that points at the eye has no
//! direction on screen to follow (Unity hides such an arm; Blender fades
//! it). A plane square seen edge-on fades the same way, by how squarely it
//! faces the eye.

use fanalor_render::glam::{Vec2, Vec3};

use super::handle::{AXIS_LENGTH, CENTRE_HALF, GRAB_MARGIN, RING_RADIUS, TIP_HALF};
use super::handle3d::{Axis3, GizmoFrame3D, Handle3D};
use super::screen3d::Screen3D;
use crate::tool::Tool;

/// The view ring's radius, points: outside the axis rings, as Unity and
/// Blender put it, so the two never overlap.
pub const VIEW_RING_RADIUS: f32 = RING_RADIUS * 1.25;

/// Where a plane square starts and ends along each of its two arms, as a
/// share of the arm.
pub const PLANE_SPAN: (f32, f32) = (0.25, 0.5);

/// An arm shorter on screen than this share of [`AXIS_LENGTH`] is drawn
/// whole; shorter, it starts to fade.
pub const FADE_IN: f32 = 0.35;

/// An arm this short on screen, as a share of its length, is not drawn.
pub const FADE_OUT: f32 = 0.15;

/// An arm shorter on screen than this share cannot be grabbed: half faded.
pub const GRAB_FROM: f32 = (FADE_IN + FADE_OUT) * 0.5;

/// How squarely a plane square must face the eye — the cosine between its
/// normal and the line to the eye — to be drawn whole, to be grabbed, and
/// to be drawn at all.
pub const PLANE_FACING: (f32, f32, f32) = (0.3, 0.2, 0.1);

/// How many straight pieces stand in for a ring: one every 5.6°, under a
/// point of chord error at [`RING_RADIUS`].
pub const RING_SEGMENTS: usize = 64;

/// One arm on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arm {
    /// Which axis.
    pub axis: Axis3,
    /// Its tip, points.
    pub tip: Vec2,
    /// How visible, 0 to 1.
    pub alpha: f32,
    /// Whether it can be grabbed.
    pub grabbable: bool,
}

/// One plane square on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneSquare {
    /// The axis it is the normal of.
    pub normal: Axis3,
    /// Its four corners, in order round it, points.
    pub corners: [Vec2; 4],
    /// How visible, 0 to 1.
    pub alpha: f32,
    /// Whether it can be grabbed.
    pub grabbable: bool,
}

/// One ring on screen: its points round it, each with whether it is on
/// the half facing the eye. Only that half is grabbed; the far half is
/// drawn faint, as Unity and Blender draw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    /// The axis it turns about.
    pub axis: Axis3,
    /// [`RING_SEGMENTS`] + 1 points, the last the first again.
    pub points: Vec<(Vec2, bool)>,
}

/// A tool's gizmo, laid out on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout3D {
    /// The tool it is the gizmo of.
    pub tool: Tool,
    /// The frame's origin on screen, points.
    pub origin: Vec2,
    /// The arms: move and scale.
    pub arms: Vec<Arm>,
    /// The plane squares: move.
    pub planes: Vec<PlaneSquare>,
    /// The axis rings: rotate.
    pub rings: Vec<Ring>,
}

impl Layout3D {
    /// `tool`'s gizmo over `frame` through `screen`; `None` when the origin
    /// is behind the eye, where there is nothing to draw it at. An arm, a
    /// square or a ring reaching behind the eye is left out on its own.
    pub fn new(tool: Tool, screen: &Screen3D, frame: &GizmoFrame3D) -> Option<Self> {
        let origin = screen.project(frame.origin)?;
        let per_point = screen.metres_per_point(frame.origin)?;
        let toward_eye = screen.toward_eye(frame.origin);
        let mut layout = Self {
            tool,
            origin,
            arms: Vec::new(),
            planes: Vec::new(),
            rings: Vec::new(),
        };
        match tool {
            Tool::Translate | Tool::Scale => {
                let length = AXIS_LENGTH * per_point;
                for axis in Axis3::ALL {
                    // A part behind the eye — only under a very wide view —
                    // is left out; the rest of the gizmo is still there.
                    let Some(tip) = screen.project(frame.origin + frame.axis(axis) * length) else {
                        continue;
                    };
                    let share = tip.distance(origin) / AXIS_LENGTH;
                    layout.arms.push(Arm {
                        axis,
                        tip,
                        alpha: fade(share, FADE_OUT, FADE_IN),
                        grabbable: share >= GRAB_FROM,
                    });
                }
                if tool == Tool::Translate {
                    layout.planes.extend(
                        Axis3::ALL
                            .into_iter()
                            .filter_map(|normal| plane(screen, frame, normal, length, toward_eye)),
                    );
                }
            }
            Tool::Rotate => {
                let radius = RING_RADIUS * per_point;
                layout.rings.extend(
                    Axis3::ALL
                        .into_iter()
                        .filter_map(|axis| ring(screen, frame, axis, radius, toward_eye)),
                );
            }
        }
        Some(layout)
    }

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

/// The square between the two arms other than `normal`, on the side of
/// each arm facing the eye (Unity's), so it is never hidden behind the
/// origin.
fn plane(
    screen: &Screen3D,
    frame: &GizmoFrame3D,
    normal: Axis3,
    length: f32,
    toward_eye: Vec3,
) -> Option<PlaneSquare> {
    let (a, b) = normal.others();
    let side = |axis: Axis3| {
        let direction = frame.axis(axis);
        if direction.dot(toward_eye) < 0.0 {
            -direction
        } else {
            direction
        }
    };
    let (a, b) = (side(a) * length, side(b) * length);
    let (near, far) = PLANE_SPAN;
    let corner = |s: f32, t: f32| screen.project(frame.origin + a * s + b * t);
    let corners = [
        corner(near, near)?,
        corner(far, near)?,
        corner(far, far)?,
        corner(near, far)?,
    ];
    let facing = frame.axis(normal).dot(toward_eye).abs();
    let (whole, grab, gone) = PLANE_FACING;
    Some(PlaneSquare {
        normal,
        corners,
        alpha: fade(facing, gone, whole),
        grabbable: facing >= grab,
    })
}

/// The ring about `axis`, `radius` metres round the origin.
fn ring(
    screen: &Screen3D,
    frame: &GizmoFrame3D,
    axis: Axis3,
    radius: f32,
    toward_eye: Vec3,
) -> Option<Ring> {
    let (u, v) = axis.others();
    let (u, v) = (frame.axis(u), frame.axis(v));
    let mut points = Vec::with_capacity(RING_SEGMENTS + 1);
    for step in 0..=RING_SEGMENTS {
        let angle = step as f32 / RING_SEGMENTS as f32 * std::f32::consts::TAU;
        let offset = (u * angle.cos() + v * angle.sin()) * radius;
        let at = screen.project(frame.origin + offset)?;
        // A small allowance, so the two points exactly on the silhouette of
        // a ring seen edge-on count as the front.
        points.push((at, offset.dot(toward_eye) >= -1.0e-3 * radius));
    }
    Some(Ring { axis, points })
}

/// 0 at or below `out`, 1 at or above `whole`, straight between.
pub fn fade(value: f32, out: f32, whole: f32) -> f32 {
    ((value - out) / (whole - out)).clamp(0.0, 1.0)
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

#[cfg(test)]
mod tests;
