//! `ViewportCamera3D`: where the 3D view looks from, and what each
//! navigation gesture does to it, as numbers.
//!
//! The camera is a **pivot, a turn and a distance** — Godot's
//! `Node3DEditorViewport` cursor, Blender's view, Unity's `SceneView`
//! pivot — and the eye is derived: `pivot − forward · distance`. Every
//! gesture is then one line on that state: orbit turns about the pivot (the
//! distance cannot drift, because it is not stored twice), pan moves the
//! pivot and the eye with it, dolly scales the distance, fly moves the
//! pivot along the view and turns about the eye. Storing the eye and a
//! look-at target instead would make orbit a rotation of a vector that
//! accumulates error each frame, and a look-at goes singular straight up
//! — the top view numpad 7 asks for.
//!
//! Everything is clamped where it is set ([`MIN_DISTANCE`]..[`MAX_DISTANCE`],
//! [`MIN_FLY_SPEED`]..[`MAX_FLY_SPEED`], the pitch within ±90°, the pivot
//! within [`MAX_COORDINATE`]), and a non-finite input changes nothing: a
//! stalled frame or a NaN from a degenerate selection cannot leave the
//! view unusable.

use std::f32::consts::{FRAC_PI_2, PI};

use fanalor_render::glam::{Affine3A, EulerRot, Quat, Vec2, Vec3};
use fanalor_scene::Projection3D;

/// The nearest the eye comes to the pivot, metres.
pub const MIN_DISTANCE: f32 = 0.05;
/// The furthest the eye goes from the pivot, metres.
pub const MAX_DISTANCE: f32 = 50_000.0;
/// The slowest the view flies, metres a second.
pub const MIN_FLY_SPEED: f32 = 0.1;
/// The fastest the view flies, metres a second, before Shift.
pub const MAX_FLY_SPEED: f32 = 1_000.0;
/// How far from the origin the pivot may go, on any axis, metres: past
/// it an `f32` keeps less than a millimetre.
pub const MAX_COORDINATE: f32 = 1.0e7;
/// The smallest sphere F frames, metres: a lone empty is a point.
pub const MIN_FRAME_RADIUS: f32 = 0.25;
/// What Shift multiplies the fly speed by (Unity's and Unreal's boost).
pub const FAST: f32 = 4.0;
/// Radians the view turns per point the pointer moves, orbiting or
/// looking: a full turn over some 1 300 points, a wide viewport's width.
pub const TURN_PER_POINT: f32 = 0.005;
/// What one wheel notch toward the scene multiplies the distance by.
pub const DOLLY_PER_NOTCH: f32 = 0.85;
/// What one wheel notch while flying multiplies the speed by.
pub const SPEED_PER_NOTCH: f32 = 1.25;
/// The near plane of the perspective view, metres: under reversed Z with
/// no far plane, a near this close costs nothing far away.
pub const NEAR: f32 = 0.05;
/// How far behind the pivot an orthographic view's eye stands, metres,
/// and the depth it sees: an orthographic view has no distance of its
/// own, and a level kilometres long fits in front of it.
pub const ORTHOGRAPHIC_DEPTH: f32 = 10_000.0;

/// A view along an axis: numpad 1, 3 and 7 and the axis widget, Ctrl for
/// the opposite one (Blender's keys; Godot's too).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisView {
    /// From +Z, looking down −Z: the side a glTF model faces.
    Front,
    /// From −Z.
    Back,
    /// From +X, looking down −X.
    Right,
    /// From −X.
    Left,
    /// From +Y, looking straight down.
    Top,
    /// From −Y, looking straight up.
    Bottom,
}

impl AxisView {
    /// Every view, in the order a menu lists them.
    pub const ALL: [Self; 6] = [
        Self::Front,
        Self::Back,
        Self::Right,
        Self::Left,
        Self::Top,
        Self::Bottom,
    ];

    /// The yaw and pitch it looks along, radians.
    pub fn angles(self) -> (f32, f32) {
        match self {
            Self::Front => (0.0, 0.0),
            Self::Back => (PI, 0.0),
            Self::Right => (FRAC_PI_2, 0.0),
            Self::Left => (-FRAC_PI_2, 0.0),
            Self::Top => (0.0, -FRAC_PI_2),
            Self::Bottom => (0.0, FRAC_PI_2),
        }
    }

    /// The view from the other side.
    pub fn opposite(self) -> Self {
        match self {
            Self::Front => Self::Back,
            Self::Back => Self::Front,
            Self::Right => Self::Left,
            Self::Left => Self::Right,
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }

    /// Its name, for a menu and a tooltip.
    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Back => "Back",
            Self::Right => "Right",
            Self::Left => "Left",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
        }
    }
}

/// The 3D view's camera: a pivot, a turn and a distance, and how it
/// projects. Editor-only: never in the world, never saved with a scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportCamera3D {
    pivot: Vec3,
    /// Turn about world +Y, radians, in `(−π, π]`; 0 looks down −Z.
    yaw: f32,
    /// Turn above the horizon, radians, within ±π/2; negative looks down.
    pitch: f32,
    distance: f32,
    fly_speed: f32,
    /// Whether it projects orthographically (numpad 5).
    pub orthographic: bool,
    /// The view's height as an angle, degrees. An orthographic view shows
    /// what a perspective one shows at the pivot, so the switch keeps the
    /// framing.
    pub fov_y_degrees: f32,
}

impl Default for ViewportCamera3D {
    /// Ten metres from the origin, up and to the right of the front,
    /// looking down at it by 30° — what Godot and Unity open a new scene
    /// with, near enough.
    fn default() -> Self {
        Self {
            pivot: Vec3::ZERO,
            yaw: 45f32.to_radians(),
            pitch: -30f32.to_radians(),
            distance: 10.0,
            fly_speed: 5.0,
            orthographic: false,
            fov_y_degrees: Projection3D::DEFAULT_FOV_Y_DEGREES,
        }
    }
}

impl ViewportCamera3D {
    /// What the view orbits about and frames.
    pub fn pivot(&self) -> Vec3 {
        self.pivot
    }

    /// From the eye to the pivot, metres.
    pub fn distance(&self) -> f32 {
        self.distance
    }

    /// How fast it flies, metres a second, before Shift.
    pub fn fly_speed(&self) -> f32 {
        self.fly_speed
    }

    /// Its turn: yaw about +Y, then pitch about the turned X.
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    /// The way it looks, unit length.
    pub fn forward(&self) -> Vec3 {
        self.rotation() * Vec3::NEG_Z
    }

    /// Its right, unit length, always level.
    pub fn right(&self) -> Vec3 {
        self.rotation() * Vec3::X
    }

    /// Its up, unit length.
    pub fn up(&self) -> Vec3 {
        self.rotation() * Vec3::Y
    }

    /// Where the eye is: the distance back from the pivot along the view.
    pub fn eye(&self) -> Vec3 {
        self.pivot - self.forward() * self.distance
    }

    /// Half the height the view shows at the pivot, metres.
    pub fn half_height_at_pivot(&self) -> f32 {
        self.distance * (self.fov_y_degrees.to_radians() * 0.5).tan()
    }

    /// Where it is drawn from: the eye, turned — or, orthographic, half
    /// [`ORTHOGRAPHIC_DEPTH`] further back, so what stands between the eye
    /// and the pivot is not clipped.
    pub fn placement(&self) -> Affine3A {
        let back = if self.orthographic {
            ORTHOGRAPHIC_DEPTH * 0.5
        } else {
            0.0
        };
        let eye = self.eye() - self.forward() * back;
        Affine3A::from_rotation_translation(self.rotation(), eye)
    }

    /// How it projects, in a camera's units.
    pub fn projection(&self) -> Projection3D {
        if self.orthographic {
            Projection3D::Orthographic {
                size: self.half_height_at_pivot(),
                near: 0.0,
                far: ORTHOGRAPHIC_DEPTH + self.distance,
            }
        } else {
            Projection3D::Perspective {
                fov_y_degrees: self.fov_y_degrees,
                near: NEAR,
                far: None,
            }
        }
    }

    /// Turns about the pivot by a pointer move of `delta` points (middle
    /// mouse; Alt + left): right turns the view left round the scene, as a
    /// turntable does, and down tips it to look from higher.
    pub fn orbit(&mut self, delta: Vec2) {
        if !delta.is_finite() {
            return;
        }
        self.turn(delta);
    }

    /// Turns about the eye by a pointer move of `delta` points (right
    /// mouse held): the pivot swings round with the view, the eye stays.
    pub fn look(&mut self, delta: Vec2) {
        if !delta.is_finite() {
            return;
        }
        let eye = self.eye();
        self.turn(delta);
        self.pivot = eye + self.forward() * self.distance;
        self.clamp();
    }

    fn turn(&mut self, delta: Vec2) {
        self.yaw = wrap_angle(self.yaw - delta.x * TURN_PER_POINT);
        self.pitch = (self.pitch - delta.y * TURN_PER_POINT).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    /// Slides the pivot, and the eye with it, by a pointer move of `delta`
    /// points over a viewport `height` points high (Shift + middle): the
    /// point under the pointer at the pivot's depth stays under it.
    pub fn pan(&mut self, delta: Vec2, height: f32) {
        if !(delta.is_finite() && height.is_finite() && height > 0.0) {
            return;
        }
        let per_point = 2.0 * self.half_height_at_pivot() / height;
        self.pivot += (self.up() * delta.y - self.right() * delta.x) * per_point;
        self.clamp();
    }

    /// Moves the eye toward the pivot by `notches` of the wheel (negative
    /// away), the distance scaled by [`DOLLY_PER_NOTCH`] each.
    pub fn dolly(&mut self, notches: f32) {
        if !notches.is_finite() {
            return;
        }
        // Many notches out overflow to infinity: that is the far clamp,
        // not the fallback for a broken number.
        self.distance = (self.distance * DOLLY_PER_NOTCH.powf(notches)).min(MAX_DISTANCE);
        self.clamp();
    }

    /// Flies `dt` seconds along `axes` — x right, y up, z forward, each
    /// −1..1 (WASD, Q and E) — at the fly speed, [`FAST`] times it when
    /// `fast`. The pivot travels with the eye.
    pub fn fly(&mut self, axes: Vec3, dt: f32, fast: bool) {
        if !(axes.is_finite() && dt.is_finite() && dt > 0.0) || axes == Vec3::ZERO {
            return;
        }
        let local = Vec3::new(axes.x, axes.y, -axes.z).normalize();
        let speed = self.fly_speed * if fast { FAST } else { 1.0 };
        self.pivot += self.rotation() * local * speed * dt;
        self.clamp();
    }

    /// Scales the fly speed by `notches` of the wheel (while flying).
    pub fn change_fly_speed(&mut self, notches: f32) {
        if !notches.is_finite() {
            return;
        }
        self.fly_speed = (self.fly_speed * SPEED_PER_NOTCH.powf(notches)).min(MAX_FLY_SPEED);
        self.clamp();
    }

    /// Frames a sphere at `center`, `radius` metres round (at least
    /// [`MIN_FRAME_RADIUS`]), keeping the turn: the pivot at its centre,
    /// the eye back far enough that the whole sphere is in view at
    /// `aspect`, touching the nearer pair of edges. `false`, changing
    /// nothing, when either is not a number.
    pub fn frame(&mut self, center: Vec3, radius: f32, aspect: f32) -> bool {
        if !(center.is_finite() && radius.is_finite()) {
            return false;
        }
        let radius = radius.max(MIN_FRAME_RADIUS);
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        let tan_half_y = (self.fov_y_degrees.to_radians() * 0.5).tan();
        // The narrower of the two half angles is the one the sphere must
        // fit inside.
        let tan_half = tan_half_y * aspect.min(1.0);
        self.distance = if self.orthographic {
            radius / tan_half
        } else {
            radius / tan_half.atan().sin()
        };
        self.pivot = center;
        self.clamp();
        true
    }

    /// Looks along `view`, keeping the pivot and the distance.
    pub fn set_axis_view(&mut self, view: AxisView) {
        (self.yaw, self.pitch) = view.angles();
    }

    /// Stands the eye at `position` looking at `target`: the pivot there,
    /// the distance between them. With the two the same — or the distance
    /// past the clamps — the turn is kept and the distance clamped.
    /// `false`, changing nothing, when either is not a number.
    pub fn look_at(&mut self, position: Vec3, target: Vec3) -> bool {
        if !(position.is_finite() && target.is_finite()) {
            return false;
        }
        let to = target - position;
        let distance = to.length();
        if distance > 1.0e-6 {
            let direction = to / distance;
            self.pitch = direction.y.clamp(-1.0, 1.0).asin();
            // A view straight up or down keeps its yaw: there is none to read.
            if direction.x.abs() > 1.0e-6 || direction.z.abs() > 1.0e-6 {
                self.yaw = wrap_angle((-direction.x).atan2(-direction.z));
            }
        }
        self.pivot = target;
        self.distance = distance;
        self.clamp();
        true
    }

    /// Puts every number back inside its range.
    fn clamp(&mut self) {
        let finite_or = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
        self.distance = finite_or(self.distance, 10.0).clamp(MIN_DISTANCE, MAX_DISTANCE);
        self.fly_speed = finite_or(self.fly_speed, 5.0).clamp(MIN_FLY_SPEED, MAX_FLY_SPEED);
        self.pitch = finite_or(self.pitch, 0.0).clamp(-FRAC_PI_2, FRAC_PI_2);
        self.yaw = wrap_angle(finite_or(self.yaw, 0.0));
        let pivot = if self.pivot.is_finite() {
            self.pivot
        } else {
            Vec3::ZERO
        };
        self.pivot = pivot.clamp(Vec3::splat(-MAX_COORDINATE), Vec3::splat(MAX_COORDINATE));
    }
}

/// `angle` brought into `(−π, π]`.
fn wrap_angle(angle: f32) -> f32 {
    let wrapped = (angle + PI).rem_euclid(2.0 * PI) - PI;
    if wrapped <= -PI {
        wrapped + 2.0 * PI
    } else {
        wrapped
    }
}

#[cfg(test)]
mod tests;
