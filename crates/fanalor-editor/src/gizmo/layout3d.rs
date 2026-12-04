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
    /// is behind the eye, where there is nothing to draw it at.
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
                    let tip = screen.project(frame.origin + frame.axis(axis) * length)?;
                    let share = tip.distance(origin) / AXIS_LENGTH;
                    layout.arms.push(Arm {
                        axis,
                        tip,
                        alpha: fade(share, FADE_OUT, FADE_IN),
                        grabbable: share >= GRAB_FROM,
                    });
                }
                if tool == Tool::Translate {
                    for normal in Axis3::ALL {
                        layout
                            .planes
                            .push(plane(screen, frame, normal, length, toward_eye)?);
                    }
                }
            }
            Tool::Rotate => {
                let radius = RING_RADIUS * per_point;
                for axis in Axis3::ALL {
                    layout
                        .rings
                        .push(ring(screen, frame, axis, radius, toward_eye)?);
                }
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
mod tests {
    use fanalor_render::glam::Quat;

    use super::super::screen3d::tests::looking;
    use super::*;

    fn frame_at(origin: Vec3) -> GizmoFrame3D {
        GizmoFrame3D {
            origin,
            rotation: Quat::IDENTITY,
        }
    }

    /// The view from a little above and to the side, `distance` away, so
    /// no axis is end-on.
    fn oblique(distance: f32) -> Screen3D {
        looking(Vec3::new(0.6, 0.5, 0.62).normalize() * distance, Vec3::ZERO)
    }

    #[test]
    fn the_arms_are_the_same_size_on_screen_near_and_far() {
        // Looking straight down −Z, X and Y lie across the view: each arm
        // is 60 points whatever the distance, to a point.
        for distance in [0.5, 500.0] {
            let screen = looking(Vec3::new(0.0, 0.0, distance), Vec3::ZERO);
            let layout =
                Layout3D::new(Tool::Translate, &screen, &frame_at(Vec3::ZERO)).expect("in front");
            for axis in [Axis3::X, Axis3::Y] {
                let arm = layout.arms[axis.index()];
                let length = arm.tip.distance(layout.origin);
                assert!(
                    (length - AXIS_LENGTH).abs() <= 1.0,
                    "{distance} m: {length}"
                );
            }
        }
    }

    #[test]
    fn the_layout_is_the_same_in_points_at_half_a_metre_and_five_hundred() {
        for tool in Tool::ALL {
            let near = Layout3D::new(tool, &oblique(0.5), &frame_at(Vec3::ZERO)).expect("near");
            let far = Layout3D::new(tool, &oblique(500.0), &frame_at(Vec3::ZERO)).expect("far");
            for (a, b) in near.arms.iter().zip(&far.arms) {
                assert!(a.tip.distance(b.tip) <= 1.0, "{tool:?} arm {:?}", a.axis);
            }
            for (a, b) in near.rings.iter().zip(&far.rings) {
                for (p, q) in a.points.iter().zip(&b.points) {
                    assert!(p.0.distance(q.0) <= 1.0, "{tool:?} ring {:?}", a.axis);
                }
            }
            for (a, b) in near.planes.iter().zip(&far.planes) {
                for (p, q) in a.corners.iter().zip(&b.corners) {
                    assert!(p.distance(*q) <= 1.0, "{tool:?} plane {:?}", a.normal);
                }
            }
        }
    }

    #[test]
    fn a_ring_seen_face_on_is_its_radius_round() {
        for distance in [0.5, 500.0] {
            let screen = looking(Vec3::new(0.0, 0.0, distance), Vec3::ZERO);
            let layout =
                Layout3D::new(Tool::Rotate, &screen, &frame_at(Vec3::ZERO)).expect("in front");
            let z = &layout.rings[Axis3::Z.index()];
            for (point, front) in &z.points {
                assert!((point.distance(layout.origin) - RING_RADIUS).abs() <= 1.0);
                assert!(front, "a ring facing the eye is all front");
            }
        }
    }

    #[test]
    fn an_axis_seen_end_on_fades_and_cannot_be_grabbed() {
        let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        let layout =
            Layout3D::new(Tool::Translate, &screen, &frame_at(Vec3::ZERO)).expect("in front");
        let z = layout.arms[Axis3::Z.index()];
        assert!(z.tip.distance(layout.origin) < 1.0, "Z points at the eye");
        assert_eq!(z.alpha, 0.0);
        assert!(!z.grabbable);
        assert_eq!(layout.arms[Axis3::X.index()].alpha, 1.0);
        // The planes holding Z are seen edge-on; the XY one faces the eye.
        assert!(!layout.planes[Axis3::X.index()].grabbable);
        assert!(!layout.planes[Axis3::Y.index()].grabbable);
        assert!(layout.planes[Axis3::Z.index()].grabbable);
        // Half-way along the end-on arm is the centre square; just past it,
        // nothing — not Z.
        let past = layout.origin + Vec2::new(CENTRE_HALF + 1.0, CENTRE_HALF + 1.0);
        assert_ne!(layout.handle_at(past), Some(Handle3D::Axis(Axis3::Z)));
    }

    #[test]
    fn an_arm_fades_between_its_two_lengths() {
        assert_eq!(fade(FADE_OUT, FADE_OUT, FADE_IN), 0.0);
        assert_eq!(fade(FADE_IN, FADE_OUT, FADE_IN), 1.0);
        assert!((fade(GRAB_FROM, FADE_OUT, FADE_IN) - 0.5).abs() < 1e-6);
        // Turned 80° toward the eye, an arm is cos 80° ≈ 0.17 long: faded,
        // not grabbable; turned 60°, half long and whole.
        let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        for (degrees, grabbable) in [(80.0f32, false), (60.0, true)] {
            let frame = GizmoFrame3D {
                origin: Vec3::ZERO,
                rotation: Quat::from_rotation_y(degrees.to_radians()),
            };
            let layout = Layout3D::new(Tool::Scale, &screen, &frame).expect("in front");
            let x = layout.arms[Axis3::X.index()];
            assert_eq!(x.grabbable, grabbable, "{degrees}°");
            assert!(x.alpha < 1.0 || grabbable);
        }
    }

    #[test]
    fn each_part_grabs_where_it_is_drawn() {
        let screen = oblique(5.0);
        let frame = frame_at(Vec3::ZERO);
        let moving = Layout3D::new(Tool::Translate, &screen, &frame).expect("in front");
        assert_eq!(moving.handle_at(moving.origin), Some(Handle3D::Screen));
        for arm in &moving.arms {
            let on = moving.origin.lerp(arm.tip, 0.9);
            assert_eq!(moving.handle_at(on), Some(Handle3D::Axis(arm.axis)));
        }
        for square in &moving.planes {
            let middle = square.corners.iter().copied().sum::<Vec2>() / 4.0;
            assert_eq!(
                moving.handle_at(middle),
                Some(Handle3D::Plane(square.normal))
            );
        }
        let scaling = Layout3D::new(Tool::Scale, &screen, &frame).expect("in front");
        assert_eq!(scaling.handle_at(scaling.origin), Some(Handle3D::Uniform));
        let turning = Layout3D::new(Tool::Rotate, &screen, &frame).expect("in front");
        for ring in &turning.rings {
            // Where two rings cross either could be meant: test the front
            // point furthest from every other ring.
            let others: Vec<Vec2> = turning
                .rings
                .iter()
                .filter(|other| other.axis != ring.axis)
                .flat_map(|other| other.points.iter().map(|p| p.0))
                .collect();
            let clear = |p: Vec2| {
                others
                    .iter()
                    .map(|q| q.distance(p))
                    .fold(f32::INFINITY, f32::min)
            };
            let on = ring
                .points
                .windows(2)
                .filter(|pair| pair[0].1 && pair[1].1)
                .map(|pair| pair[0].0.lerp(pair[1].0, 0.5))
                .max_by(|a, b| clear(*a).total_cmp(&clear(*b)))
                .expect("a front half");
            assert_eq!(turning.handle_at(on), Some(Handle3D::Ring(ring.axis)));
        }
        let outer = turning.origin + Vec2::new(0.0, -VIEW_RING_RADIUS);
        assert_eq!(turning.handle_at(outer), Some(Handle3D::ViewRing));
        let far_out = turning.origin + Vec2::new(0.0, -VIEW_RING_RADIUS * 2.0);
        assert_eq!(turning.handle_at(far_out), None);
    }

    #[test]
    fn the_far_half_of_a_ring_is_not_grabbed() {
        // From above at 45°, the Y ring is an ellipse whose half toward the
        // eye (+Z) is the lower one on screen; its far half is drawn but not
        // grabbed.
        let screen = looking(Vec3::new(0.0, 3.0, 3.0), Vec3::ZERO);
        let layout = Layout3D::new(Tool::Rotate, &screen, &frame_at(Vec3::ZERO)).expect("front");
        let y = &layout.rings[Axis3::Y.index()];
        let front = y.points.iter().filter(|(_, front)| *front).count();
        assert!(
            (RING_SEGMENTS / 2..=RING_SEGMENTS / 2 + 3).contains(&front),
            "{front} of {} in front",
            y.points.len()
        );
        let furthest_back = y.points[RING_SEGMENTS / 2];
        assert!(!furthest_back.1, "−Z is the far side");
        assert!(
            furthest_back.0.y < layout.origin.y,
            "drawn above the centre"
        );
        assert_ne!(
            layout.handle_at(furthest_back.0),
            Some(Handle3D::Ring(Axis3::Y))
        );
        // Off the X ring, which crosses the Y ring at +Z.
        let nearest_front = y.points[RING_SEGMENTS / 8];
        assert!(nearest_front.1 && nearest_front.0.y > layout.origin.y);
        assert_eq!(
            layout.handle_at(nearest_front.0),
            Some(Handle3D::Ring(Axis3::Y))
        );
    }

    #[test]
    fn nothing_is_laid_out_behind_the_eye() {
        let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        assert!(
            Layout3D::new(Tool::Rotate, &screen, &frame_at(Vec3::new(0.0, 0.0, 9.0))).is_none()
        );
    }
}
