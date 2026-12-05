//! A 3D grab in progress, and the change it makes.
//!
//! The 2D drag's rules
//! (docs/decisions/d019-the-gizmo-is-a-persistent-tool-and-it-hit-tests.md),
//! with depth: the grab and the frame are stored in **world** space when
//! the drag begins and every frame is worked out from them, never from
//! the last frame. What a pointer means in a 3D world is a ray, so each
//! handle names a [`Constraint`] — the arm's line, a plane — and the
//! pointer's ray is met with it; the change is the difference between
//! where it meets now and where it met at the grab.
//!
//! The change is a [`Change3D`] about the gizmo's origin rather than a
//! transform, so the whole selection takes the same one: a move moves each
//! by the same amount, a turn swings each round the origin and turns it by
//! the same quaternion, a scale stretches each's distance from the origin
//! along the gizmo's axes and scales it by the same factors — the 2D
//! [`follow`](super::follow) rule, about the pivot or the centre.

use fanalor_render::glam::{Quat, Vec3};

use super::change3d::Change3D;
use super::constraint3d::Constraint;
use super::drag::{ratio, wrap, MIN_OFFSET, MIN_SCALE};
use super::grip3d::{Basis3D, Grip3D};
use super::handle::{AXIS_LENGTH, RING_RADIUS};
use super::handle3d::{GizmoFrame3D, Handle3D, HandleSpace};
use super::screen3d::Ray3D;
use crate::snap::round_to;
use crate::tool::Tool;

/// Below this cosine between a ray and a ring's axis, the ring is seen so
/// nearly edge-on — a line on screen — that the angle round it cannot be
/// read off the pointer. The pointer's travel along the ring's tangent at
/// its near side then turns it instead, by the distance over the radius:
/// the near side follows the pointer (Unity's fallback for such a ring).
const EDGE_ON: f32 = 0.2;

/// A grab in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag3D {
    /// The tool it began with: a key pressed mid-drag arms the next grab.
    pub tool: Tool,
    /// The handle grabbed.
    pub handle: Handle3D,
    /// The gizmo's frame at the grab.
    pub frame: GizmoFrame3D,
    /// Global or local: what a snapped move rounds.
    pub space: HandleSpace,
    /// The primary's own (local) scale at the grab: what a snapped scale
    /// rounds, as the inspector shows it.
    start_scale: Vec3,
    constraint: Constraint,
    basis: Basis3D,
    /// Where the grab met its constraint.
    grab: Vec3,
    /// Where the pointer last met it: held when a frame's ray misses.
    last: Vec3,
    /// The axis a ring turns about, world space.
    axis: Vec3,
    /// The near side's tangent, for a ring grabbed edge-on: see [`EDGE_ON`].
    tangent: Option<Vec3>,
    /// The ring's angle last frame, radians.
    last_angle: f32,
    /// The turn so far, radians: accumulated, so a drag past half a turn
    /// keeps going (the 2D rule).
    turned: f32,
}

impl Drag3D {
    /// A grab of `handle` with the pointer's `ray`; `None` when the ray
    /// meets the handle nowhere (a plane seen edge-on).
    pub fn begin(grip: Grip3D, ray: Ray3D) -> Option<Self> {
        let axis = grip.turn_axis();
        let edge_on =
            matches!(grip.handle, Handle3D::Ring(_)) && ray.direction.dot(axis).abs() < EDGE_ON;
        let constraint = if edge_on {
            Constraint::Plane {
                origin: grip.frame.origin,
                normal: grip.basis.forward,
            }
        } else {
            grip.constraint()
        };
        let grab = constraint.meet(ray)?;
        let mut drag = Self::held(grip, constraint, grab, axis);
        if edge_on {
            drag.tangent = axis.cross(-grip.basis.forward).try_normalize();
        }
        Some(drag)
    }

    /// A grab of `handle` at `point` in the world, brought onto the handle:
    /// the bridge's, which names points rather than a pointer.
    pub fn begin_at(grip: Grip3D, point: Vec3) -> Self {
        let constraint = grip.constraint();
        let axis = grip.turn_axis();
        Self::held(grip, constraint, constraint.lay(point), axis)
    }

    /// `grip` met at `grab` on `constraint`, turning about `axis`.
    pub(super) fn held(grip: Grip3D, constraint: Constraint, grab: Vec3, axis: Vec3) -> Self {
        Self {
            tool: grip.tool,
            handle: grip.handle,
            frame: grip.frame,
            space: grip.space,
            start_scale: grip.start_scale,
            constraint,
            basis: grip.basis,
            grab,
            last: grab,
            axis,
            tangent: None,
            last_angle: 0.0,
            turned: 0.0,
        }
    }

    /// The change with the pointer's ray at `ray`, snapped by `snap` (an
    /// increment from [`Snap::increment`](crate::snap::Snap::increment)).
    /// A ray that meets the handle nowhere holds the last change.
    pub fn change(&mut self, ray: Ray3D, snap: Option<f32>) -> Change3D {
        let point = self.constraint.meet(ray).unwrap_or(self.last);
        self.change_to(point, snap)
    }

    /// The change with the pointer at `point` in the world, brought onto
    /// the handle.
    pub fn change_at(&mut self, point: Vec3, snap: Option<f32>) -> Change3D {
        let point = self.constraint.lay(point);
        self.change_to(point, snap)
    }

    fn change_to(&mut self, point: Vec3, snap: Option<f32>) -> Change3D {
        self.last = point;
        match self.tool {
            Tool::Translate => Change3D::Move(self.moved(point - self.grab, snap)),
            Tool::Rotate => Change3D::Turn(self.turn(point, snap)),
            Tool::Scale => Change3D::Stretch(self.stretch(point, snap)),
        }
    }

    /// `delta` snapped: in global space the origin lands on the grid on
    /// the axes moved (absolute, the 2D rule, so things line up); in local
    /// space, where no grid runs along the axes, the distance along each
    /// is whole steps.
    fn moved(&self, delta: Vec3, snap: Option<f32>) -> Vec3 {
        let Some(step) = snap else {
            return delta;
        };
        let moved = self.handle.moved_axes();
        match self.space {
            HandleSpace::Global => {
                let mut target = self.frame.origin + delta;
                for (k, moved) in moved.into_iter().enumerate() {
                    if moved {
                        target[k] = round_to(target[k], step);
                    }
                }
                let snapped = target - self.frame.origin;
                if self.handle == Handle3D::Screen && self.constraint != Constraint::Space {
                    // The centre moves on the view plane (the bridge's free
                    // move, met in space, moves anywhere): what the grid
                    // put in or out of the screen comes off again, so the
                    // entity stays at the depth it was grabbed at (on the
                    // grid exactly on the axes across a view along one).
                    let forward = self.basis.forward;
                    snapped - forward * snapped.dot(forward)
                } else {
                    snapped
                }
            }
            HandleSpace::Local => {
                let mut local = self.frame.rotation.inverse() * delta;
                for (k, moved) in moved.into_iter().enumerate() {
                    if moved {
                        local[k] = round_to(local[k], step);
                    }
                }
                self.frame.rotation * local
            }
        }
    }

    fn turn(&mut self, point: Vec3, snap: Option<f32>) -> Quat {
        let snapped = |angle: f32| snap.map_or(angle, |step| round_to(angle, step));
        if self.handle == Handle3D::Trackball {
            // Free: about the line across the view square to the drag, by
            // the distance dragged over the ring's radius (a trackball).
            let delta = point - self.grab;
            let Some(axis) = delta.cross(self.basis.forward).try_normalize() else {
                return Quat::IDENTITY;
            };
            let angle = delta.length() / (RING_RADIUS * self.basis.per_point);
            return Quat::from_axis_angle(axis, snapped(angle));
        }
        if let Some(tangent) = self.tangent {
            let along = (point - self.grab).dot(tangent);
            let angle = along / (RING_RADIUS * self.basis.per_point);
            let angle = if angle.is_finite() { angle } else { 0.0 };
            return Quat::from_axis_angle(self.axis, snapped(angle));
        }
        if let Some(now) = self.angle(point) {
            self.turned += wrap(now - self.last_angle);
            self.last_angle = now;
        }
        Quat::from_axis_angle(self.axis, snapped(self.turned))
    }

    /// The angle of `point` round the turn axis from the grab, radians;
    /// `None` on the axis, where there is no angle.
    fn angle(&self, point: Vec3) -> Option<f32> {
        let flat = |v: Vec3| v - self.axis * v.dot(self.axis);
        let from = flat(self.grab - self.frame.origin).try_normalize()?;
        let now = flat(point - self.frame.origin);
        if now.length() <= MIN_OFFSET {
            return None;
        }
        let across = self.axis.cross(from);
        Some(now.dot(across).atan2(now.dot(from)))
    }

    fn stretch(&self, point: Vec3, snap: Option<f32>) -> Vec3 {
        let origin = self.frame.origin;
        let mut factors = match self.handle {
            Handle3D::Axis(axis) => {
                let along = self.frame.axis(axis);
                let mut factors = Vec3::ONE;
                factors[axis.index()] =
                    ratio((point - origin).dot(along), (self.grab - origin).dot(along));
                factors
            }
            // Free (the bridge's points): twice as far from the origin is
            // twice the size.
            _ if self.constraint == Constraint::Space => {
                Vec3::splat(ratio(point.distance(origin), self.grab.distance(origin)))
            }
            // Uniform: right or up grows, left or down shrinks — an arm's
            // length dragged doubles it, as dragging an arm's tip out to
            // twice its distance does.
            _ => {
                let delta = point - self.grab;
                let grown = (delta.dot(self.basis.right) + delta.dot(self.basis.up))
                    / (AXIS_LENGTH * self.basis.per_point);
                // Never through zero to a mirror image: the centre only
                // shrinks toward nothing.
                Vec3::splat(if grown.is_finite() {
                    (1.0 + grown).max(MIN_SCALE)
                } else {
                    1.0
                })
            }
        };
        let Some(step) = snap else {
            return factors;
        };
        let start = self.start_scale;
        let snapped = |k: usize, factor: f32| {
            if start[k].abs() <= MIN_OFFSET {
                return factor;
            }
            let landed = round_to(start[k] * factor, step);
            // Never to nothing, the 2D rule.
            let landed = if landed == 0.0 {
                step.copysign(start[k] * factor)
            } else {
                landed
            };
            landed / start[k]
        };
        if matches!(self.handle, Handle3D::Axis(_)) {
            for (k, moved) in self.handle.moved_axes().into_iter().enumerate() {
                if moved {
                    factors[k] = snapped(k, factors[k]);
                }
            }
        } else {
            factors = Vec3::splat(snapped(0, factors.x));
        }
        factors
    }
}

#[cfg(test)]
mod tests;
