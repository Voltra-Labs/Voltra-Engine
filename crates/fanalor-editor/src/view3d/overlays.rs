//! What the 3D view draws round a selected camera, light or sound: the
//! camera's frustum, a point light's and a sound's range spheres, a
//! spot's cone, a sun's arrows — world-space lines, as Godot and Unity
//! draw their gizmos for the selection.
//!
//! Pure: [`segments`] is a list of world-space lines for an entity, and
//! [`lines3d`](super::lines3d) projects them over the picture. The 2D
//! view's twin is `view/overlay.rs` and `view/light.rs`.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    hierarchy, AudioSource, Camera3D, DirectionalLight3D, PointLight3D, Projection3D, SpotLight3D,
    Transform3D,
};

/// One line: two world points and a colour, sRGB with alpha.
pub type Segment3D = (Vec3, Vec3, [u8; 4]);

/// A camera's frustum: white, as Godot's.
pub const CAMERA: [u8; 4] = [235, 235, 235, 200];

/// A light's range and cone: a warm yellow.
pub const LIGHT: [u8; 4] = [255, 214, 92, 200];

/// A sound's range: a cool blue.
pub const SOUND: [u8; 4] = [110, 180, 255, 200];

/// How far a frustum is drawn when its camera has no far plane, or one
/// further than this, metres: the shape is what matters, and a far plane
/// a kilometre out would draw lines across the whole view.
pub const FRUSTUM_REACH: f32 = 25.0;

/// A sun's arrows' length, metres.
pub const SUN_ARROW: f32 = 1.5;

/// How many straight pieces stand in for a circle.
const CIRCLE_SEGMENTS: usize = 48;

/// The lines drawn round `entity`, whose frame is `aspect` wide over high
/// (a camera's frustum is its picture's shape): empty for an entity with
/// no `Transform3D`, or none of the components drawn.
pub fn segments(world: &World, entity: Entity, aspect: f32) -> Vec<Segment3D> {
    let mut out = Vec::new();
    if world.get::<Transform3D>(entity).is_none() {
        return out;
    }
    let placed = Transform3D::from_matrix(hierarchy::world_matrix_3d(world, entity));
    let (at, turn) = (placed.translation, placed.rotation.normalize());
    if !at.is_finite() || !turn.is_finite() {
        return out;
    }
    if let Some(camera) = world.get::<Camera3D>(entity) {
        frustum(&mut out, at, turn, &camera.projection, aspect);
    }
    if let Some(light) = world.get::<PointLight3D>(entity) {
        sphere(&mut out, at, light.range, LIGHT);
    }
    if let Some(light) = world.get::<SpotLight3D>(entity) {
        cone(&mut out, at, turn, light.range, light.outer_angle, LIGHT);
        let faint = [LIGHT[0], LIGHT[1], LIGHT[2], LIGHT[3] / 2];
        cone(
            &mut out,
            at,
            turn,
            light.range,
            light.inner_angle.min(light.outer_angle),
            faint,
        );
    }
    if world.get::<DirectionalLight3D>(entity).is_some() {
        sun(&mut out, at, turn);
    }
    if let Some(source) = world.get::<AudioSource>(entity) {
        // Range 0 is not positional: heard everywhere, so no sphere.
        sphere(&mut out, at, source.range, SOUND);
    }
    out
}

/// The frustum from the near plane to the far one (or [`FRUSTUM_REACH`]).
fn frustum(out: &mut Vec<Segment3D>, at: Vec3, turn: Quat, projection: &Projection3D, aspect: f32) {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let (near, far, half_height): (f32, f32, Box<dyn Fn(f32) -> f32>) = match *projection {
        Projection3D::Perspective {
            fov_y_degrees,
            near,
            far,
        } => {
            let tan = (fov_y_degrees.clamp(1.0, 179.0).to_radians() * 0.5).tan();
            (
                near,
                far.unwrap_or(f32::INFINITY),
                Box::new(move |d| d * tan),
            )
        }
        Projection3D::Orthographic { size, near, far } => (near, far, Box::new(move |_| size)),
    };
    let near = if near.is_finite() && near > 0.0 {
        near
    } else {
        0.01
    };
    let far = far.min(FRUSTUM_REACH).max(near);
    let face = |d: f32| {
        let h = half_height(d);
        let w = h * aspect;
        [(-w, -h), (w, -h), (w, h), (-w, h)].map(|(x, y)| at + turn * Vec3::new(x, y, -d))
    };
    let (n, f) = (face(near), face(far));
    for i in 0..4 {
        let j = (i + 1) % 4;
        out.push((n[i], n[j], CAMERA));
        out.push((f[i], f[j], CAMERA));
        out.push((n[i], f[i], CAMERA));
    }
    // Which way is up in its picture: a triangle on the far plane's top.
    let top = (f[2] + f[3]) * 0.5;
    let rise = (f[2] - f[1]).length() * 0.15;
    let peak = top + turn * Vec3::Y * rise;
    out.push((f[3].lerp(top, 0.7), peak, CAMERA));
    out.push((peak, f[2].lerp(top, 0.7), CAMERA));
}

/// Three great circles of `radius` round `at`: nothing for a radius that
/// is not a positive number.
fn sphere(out: &mut Vec<Segment3D>, at: Vec3, radius: f32, color: [u8; 4]) {
    if !(radius.is_finite() && radius > 0.0) {
        return;
    }
    for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
        circle(out, at, u * radius, v * radius, color);
    }
}

/// A spot's cone: `range` metres along its −Z, `angle` degrees out — its
/// rim a circle where the slant reaches `range`, so 90° is a disc rather
/// than a cone of infinite radius.
fn cone(out: &mut Vec<Segment3D>, at: Vec3, turn: Quat, range: f32, angle: f32, color: [u8; 4]) {
    if !(range.is_finite() && range > 0.0 && angle.is_finite()) {
        return;
    }
    let angle = angle.clamp(0.0, 90.0).to_radians();
    let centre = at + turn * Vec3::NEG_Z * (range * angle.cos());
    let radius = range * angle.sin();
    let (u, v) = (turn * Vec3::X * radius, turn * Vec3::Y * radius);
    circle(out, centre, u, v, color);
    for rim in [u, v, -u, -v] {
        out.push((at, centre + rim, color));
    }
}

/// A sun's rays: five parallel arrows down its −Z, as Godot draws it.
fn sun(out: &mut Vec<Segment3D>, at: Vec3, turn: Quat) {
    let down = turn * Vec3::NEG_Z;
    let (right, up) = (turn * Vec3::X, turn * Vec3::Y);
    let spread = SUN_ARROW * 0.2;
    for offset in [Vec3::ZERO, right, -right, up, -up] {
        let from = at + offset * spread;
        let to = from + down * SUN_ARROW;
        out.push((from, to, LIGHT));
        let head = SUN_ARROW * 0.15;
        for side in [right, -right] {
            out.push((to, to - down * head + side * head * 0.5, LIGHT));
        }
    }
}

/// The circle `centre + u·cos t + v·sin t`.
fn circle(out: &mut Vec<Segment3D>, centre: Vec3, u: Vec3, v: Vec3, color: [u8; 4]) {
    let point = |step: usize| {
        let t = step as f32 / CIRCLE_SEGMENTS as f32 * std::f32::consts::TAU;
        centre + u * t.cos() + v * t.sin()
    };
    for step in 0..CIRCLE_SEGMENTS {
        out.push((point(step), point(step + 1), color));
    }
}

#[cfg(test)]
mod tests {
    use fanalor_scene::SceneId;

    use super::*;

    fn spawn(world: &mut World, transform: Transform3D) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, transform);
        e
    }

    fn reach(segments: &[Segment3D], from: Vec3) -> f32 {
        segments
            .iter()
            .flat_map(|(a, b, _)| [a.distance(from), b.distance(from)])
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_point_light_and_a_sound_draw_their_range() {
        let mut world = World::new();
        let at = Vec3::new(1.0, 2.0, 3.0);
        let lamp = spawn(&mut world, Transform3D::from_translation(at));
        world.insert(
            lamp,
            PointLight3D {
                range: 4.0,
                ..PointLight3D::default()
            },
        );
        let lines = segments(&world, lamp, 1.0);
        assert_eq!(lines.len(), 3 * CIRCLE_SEGMENTS);
        for (a, b, color) in &lines {
            assert!((a.distance(at) - 4.0).abs() < 1e-4 && (b.distance(at) - 4.0).abs() < 1e-4);
            assert_eq!(*color, LIGHT);
        }
        let speaker = spawn(&mut world, Transform3D::from_translation(at));
        world.insert(
            speaker,
            AudioSource {
                range: 0.0,
                ..AudioSource::default()
            },
        );
        assert!(segments(&world, speaker, 1.0).is_empty(), "not positional");
        world.insert(
            speaker,
            AudioSource {
                range: 9.0,
                ..AudioSource::default()
            },
        );
        assert!((reach(&segments(&world, speaker, 1.0), at) - 9.0).abs() < 1e-3);
    }

    #[test]
    fn a_spot_s_cone_reaches_its_range_down_its_minus_z() {
        let mut world = World::new();
        let spot = spawn(
            &mut world,
            Transform3D::default()
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        );
        world.insert(
            spot,
            SpotLight3D {
                range: 5.0,
                outer_angle: 30.0,
                inner_angle: 20.0,
                ..SpotLight3D::default()
            },
        );
        let lines = segments(&world, spot, 1.0);
        assert!(
            (reach(&lines, Vec3::ZERO) - 5.0).abs() < 1e-3,
            "slant = range"
        );
        // Turned to face down: the outer rim is 5·sin 30° out, the inner
        // one, narrower, reaches lower, 5·cos 20° below.
        let lowest = lines
            .iter()
            .flat_map(|(a, b, _)| [a.y, b.y])
            .fold(0.0, f32::min);
        assert!(
            (lowest + 5.0 * 20f32.to_radians().cos()).abs() < 1e-3,
            "{lowest}"
        );
        let widest = lines
            .iter()
            .flat_map(|(a, b, _)| [a.x.abs(), b.x.abs()])
            .fold(0.0, f32::max);
        assert!((widest - 2.5).abs() < 1e-3, "{widest}");
    }

    #[test]
    fn a_camera_s_frustum_has_its_picture_s_shape_and_a_reach() {
        let mut world = World::new();
        let camera = spawn(&mut world, Transform3D::default());
        world.insert(
            camera,
            Camera3D {
                projection: Projection3D::Perspective {
                    fov_y_degrees: 90.0,
                    near: 0.5,
                    far: None,
                },
                ..Camera3D::default()
            },
        );
        let lines = segments(&world, camera, 2.0);
        assert_eq!(lines.len(), 12 + 2);
        // 90° high: at the reach the far face is ±25 high and ±50 wide.
        for corner in [(-50.0, -25.0), (50.0, -25.0), (50.0, 25.0), (-50.0, 25.0)] {
            let corner = Vec3::new(corner.0, corner.1, -FRUSTUM_REACH);
            assert!(
                lines
                    .iter()
                    .any(|(a, b, _)| a.distance(corner) < 1e-3 || b.distance(corner) < 1e-3),
                "a corner at {corner}"
            );
        }
        let nearest = lines
            .iter()
            .flat_map(|(a, b, _)| [a.z, b.z])
            .fold(f32::MIN, f32::max);
        assert!(
            (nearest + 0.5).abs() < 1e-5,
            "from the near plane: {nearest}"
        );
    }

    #[test]
    fn a_sun_points_its_arrows_down_its_minus_z_and_nothing_else_draws() {
        let mut world = World::new();
        let sun = spawn(&mut world, Transform3D::default());
        world.insert(sun, DirectionalLight3D::default());
        let lines = segments(&world, sun, 1.0);
        assert_eq!(lines.len(), 15);
        assert!(lines.iter().all(|(a, b, _)| a.z <= 1e-6 && b.z <= 1e-6));
        let plain = spawn(&mut world, Transform3D::default());
        assert!(segments(&world, plain, 1.0).is_empty());
        let flat = world.spawn();
        world.insert(flat, PointLight3D::default());
        assert!(segments(&world, flat, 1.0).is_empty(), "no Transform3D");
    }
}
