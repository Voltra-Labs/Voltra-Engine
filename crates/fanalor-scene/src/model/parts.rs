//! A glTF node's camera and light as the engine's components.

use fanalor_assets::fanalor_gltf::{Camera, Light, LightKind, Projection};
use fanalor_ecs::{Entity, World};

use fanalor_render::render3d::View3D;

use crate::{Camera3D, DirectionalLight3D, PointLight3D, Projection3D, SpotLight3D};

/// The light units' constant: a light's photometric quantity over this is
/// its `energy` (docs/decisions/3d-overview.md, "Light units": K = 1.2 · 2¹⁵, the
/// scene-referred value EV100 15 maps to 1.0). `KHR_lights_punctual`
/// gives lux for a sun and candela for a point or spot.
pub const PHOTOMETRIC_K: f32 = 1.2 * 32768.0;

/// Puts `light` on `entity`, converted: its intensity through
/// [`PHOTOMETRIC_K`], a spot's cone from radians to degrees (the outer at
/// most 90, the inner at most the outer), its range times `scale` (the
/// model's import scale: a range is in metres, not scaled with the node).
///
/// Answers whether the file gave it what the engine needs: `false` for a
/// point or spot with no range, which ends at the default 5 m — the
/// engine's lights end where a glTF light need not, and deriving one from
/// the intensity would hang on the exposure the scene is seen at. Godot
/// gives such a light a fixed range alike; the caller warns once a model.
///
/// Both shine down the node's −Z, so the node's own rotation aims it.
pub fn insert_light(world: &mut World, entity: Entity, light: &Light, scale: f32) -> bool {
    let energy = finite_or(light.intensity, 1.0 * PHOTOMETRIC_K).max(0.0) / PHOTOMETRIC_K;
    let color = light.color.map(|c| finite_or(c, 1.0).max(0.0));
    let ranged = light
        .range
        .map(|r| r * scale)
        .filter(|r| r.is_finite() && *r > 0.0);
    let range = ranged.unwrap_or(PointLight3D::DEFAULT_RANGE);
    match light.kind {
        LightKind::Directional => {
            world.insert(
                entity,
                DirectionalLight3D {
                    color,
                    energy,
                    ..DirectionalLight3D::default()
                },
            );
            return true;
        }
        LightKind::Point => {
            world.insert(
                entity,
                PointLight3D {
                    color,
                    energy,
                    range,
                    ..PointLight3D::default()
                },
            );
        }
        LightKind::Spot {
            inner_cone_angle,
            outer_cone_angle,
        } => {
            let outer = finite_or(outer_cone_angle.to_degrees(), 45.0).clamp(0.0, 90.0);
            let inner = finite_or(inner_cone_angle.to_degrees(), 0.0).clamp(0.0, outer);
            world.insert(
                entity,
                SpotLight3D {
                    color,
                    energy,
                    range,
                    inner_angle: inner,
                    outer_angle: outer,
                    ..SpotLight3D::default()
                },
            );
        }
    }
    ranged.is_some()
}

/// Puts `camera` on `entity`: its projection converted (a perspective's
/// vertical field of view from radians to degrees; an orthographic's half
/// height as its size; planes and size, in metres, times `scale`, the
/// model's import scale), **inactive** — a model's camera must not take
/// the scene's view by being placed; a game turns it on. A file's fixed
/// aspect ratio is not kept: the view's own is used.
///
/// A value the view cannot draw ([`Projection3D::problem`]: a field of
/// view outside 0°–180°, a near plane not past 0, a far plane not past
/// the near one, anything not finite) is replaced by its default — a
/// perspective's far plane by none. Answers whether every value was kept.
pub fn insert_camera(world: &mut World, entity: Entity, camera: &Camera, scale: f32) -> bool {
    let mut kept = true;
    let mut check = |value: f32, valid: bool, fallback: f32| {
        if valid {
            value
        } else {
            kept = false;
            fallback
        }
    };
    let projection = match camera.projection {
        Projection::Perspective {
            yfov, znear, zfar, ..
        } => {
            let fov = yfov.to_degrees();
            let fov = check(
                fov,
                fov > 0.0 && fov < 180.0,
                Projection3D::DEFAULT_FOV_Y_DEGREES,
            );
            let near = znear * scale;
            let near = check(near, near.is_finite() && near > 0.0, View3D::DEFAULT_NEAR);
            let far = zfar.map(|f| f * scale);
            let far = match far {
                Some(far) if !(far.is_finite() && far > near) => {
                    kept = false;
                    None
                }
                far => far,
            };
            Projection3D::Perspective {
                fov_y_degrees: fov,
                near,
                far,
            }
        }
        Projection::Orthographic {
            ymag, znear, zfar, ..
        } => {
            let size = ymag * scale;
            let size = check(
                size,
                size.is_finite() && size > 0.0,
                Projection3D::DEFAULT_ORTHOGRAPHIC_SIZE,
            );
            let near = znear * scale;
            let near = check(near, near.is_finite() && near >= 0.0, View3D::DEFAULT_NEAR);
            let far = zfar * scale;
            let far = check(
                far,
                far.is_finite() && far > near,
                near + Projection3D::DEFAULT_ORTHOGRAPHIC_FAR,
            );
            Projection3D::Orthographic { size, near, far }
        }
    };
    world.insert(
        entity,
        Camera3D {
            projection,
            active: false,
            ..Camera3D::default()
        },
    );
    kept
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(kind: LightKind, intensity: f32, range: Option<f32>) -> Light {
        Light {
            name: None,
            kind,
            color: [1.0, 0.5, 0.25],
            intensity,
            range,
        }
    }

    #[test]
    fn candela_and_lux_become_energy_through_k() {
        let mut world = World::new();
        let lamp = world.spawn();
        assert!(insert_light(
            &mut world,
            lamp,
            &light(LightKind::Point, 2.0 * PHOTOMETRIC_K, Some(8.0)),
            1.0,
        ));
        let point = world.get::<PointLight3D>(lamp).expect("a point light");
        assert!((point.energy - 2.0).abs() < 1e-6);
        assert_eq!(point.range, 8.0);
        assert_eq!(point.color, [1.0, 0.5, 0.25]);

        let sun = world.spawn();
        assert!(insert_light(
            &mut world,
            sun,
            &light(LightKind::Directional, 100_000.0, None),
            1.0,
        ));
        let directional = world.get::<DirectionalLight3D>(sun).expect("a sun");
        assert!((directional.energy - 100_000.0 / 39_321.6).abs() < 1e-4);
    }

    #[test]
    fn a_spot_cone_is_in_degrees_and_no_range_is_five_metres() {
        let mut world = World::new();
        let spot = world.spawn();
        let kind = LightKind::Spot {
            inner_cone_angle: 0.25,
            outer_cone_angle: std::f32::consts::FRAC_PI_4,
        };
        assert!(!insert_light(
            &mut world,
            spot,
            &light(kind, PHOTOMETRIC_K, None),
            0.5
        ));
        let cone = world.get::<SpotLight3D>(spot).expect("a spot");
        assert!((cone.outer_angle - 45.0).abs() < 1e-4);
        assert!((cone.inner_angle - 0.25f32.to_degrees()).abs() < 1e-4);
        assert_eq!(
            cone.range, 5.0,
            "the engine's default, in metres: not scaled"
        );

        let scaled = world.spawn();
        let kind = LightKind::Point;
        insert_light(
            &mut world,
            scaled,
            &light(kind, PHOTOMETRIC_K, Some(8.0)),
            0.5,
        );
        assert_eq!(
            world.get::<PointLight3D>(scaled).map(|l| l.range),
            Some(4.0)
        );
    }

    #[test]
    fn a_models_camera_is_inactive_and_in_degrees() {
        let mut world = World::new();
        let eye = world.spawn();
        let camera = Camera {
            name: None,
            projection: Projection::Perspective {
                yfov: 0.8,
                znear: 0.1,
                zfar: None,
                aspect_ratio: Some(1.5),
            },
        };
        assert!(insert_camera(&mut world, eye, &camera, 1.0));
        let made = world.get::<Camera3D>(eye).expect("a camera");
        assert!(!made.active);
        match made.projection {
            Projection3D::Perspective {
                fov_y_degrees,
                near,
                far,
            } => {
                assert!((fov_y_degrees - 0.8f32.to_degrees()).abs() < 1e-4);
                assert_eq!((near, far), (0.1, None));
            }
            other => panic!("expected a perspective, got {other:?}"),
        }
    }

    #[test]
    fn a_camera_is_scaled_and_what_cannot_be_drawn_is_the_default() {
        let mut world = World::new();
        let scaled = world.spawn();
        let camera = |projection| Camera {
            name: None,
            projection,
        };
        let good = camera(Projection::Perspective {
            yfov: 0.8,
            znear: 0.1,
            zfar: Some(100.0),
            aspect_ratio: None,
        });
        assert!(insert_camera(&mut world, scaled, &good, 0.01));
        assert_eq!(
            world.get::<Camera3D>(scaled).map(|c| c.projection),
            Some(Projection3D::Perspective {
                fov_y_degrees: 0.8f32.to_degrees(),
                near: 0.001,
                far: Some(1.0),
            })
        );

        let broken = world.spawn();
        let bad = camera(Projection::Perspective {
            yfov: 4.0,
            znear: -1.0,
            zfar: Some(f32::NAN),
            aspect_ratio: None,
        });
        assert!(!insert_camera(&mut world, broken, &bad, 1.0));
        let made = world.get::<Camera3D>(broken).expect("a camera").projection;
        assert_eq!(made.problem(), None, "{made:?}");
        assert_eq!(
            made,
            Projection3D::Perspective {
                fov_y_degrees: Projection3D::DEFAULT_FOV_Y_DEGREES,
                near: View3D::DEFAULT_NEAR,
                far: None,
            }
        );

        let flat = world.spawn();
        let bad = camera(Projection::Orthographic {
            xmag: 1.0,
            ymag: 0.0,
            znear: 5.0,
            zfar: 1.0,
        });
        assert!(!insert_camera(&mut world, flat, &bad, 1.0));
        let made = world.get::<Camera3D>(flat).expect("a camera").projection;
        assert_eq!(made.problem(), None, "{made:?}");
    }
}
