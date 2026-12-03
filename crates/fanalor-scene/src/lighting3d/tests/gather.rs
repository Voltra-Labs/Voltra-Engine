//! Which lights a view gathers: placed, culled by reach, kept within
//! the caps.

use super::*;

#[test]
fn every_directional_light_shines_down_its_entity_minus_z() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    world.insert(camera, Camera3D::default());
    let none = gather(&world, camera, &view());
    assert!(none.lighting.directional.is_empty());
    assert_eq!(
        none.lighting.ambient,
        [Environment3D::DEFAULT_AMBIENT; 3],
        "no environment: the default's"
    );
    let sun = spawn(&mut world);
    world.insert(
        sun,
        Transform3D::default().with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    );
    world.insert(
        sun,
        DirectionalLight3D {
            color: [1.0, 0.5, 0.25],
            energy: 3.0,
            ..DirectionalLight3D::default()
        },
    );
    let second = spawn(&mut world);
    world.insert(second, DirectionalLight3D::default());
    let lit = gather(&world, camera, &view());
    assert_eq!(lit.directional, [sun, second], "both, in entity order");
    let light = lit.lighting.directional[0];
    // Turned −90° about X, −Z points down.
    assert!(
        light.direction.abs_diff_eq(Vec3::NEG_Y, 1e-6),
        "{}",
        light.direction
    );
    assert_eq!((light.color, light.energy), ([1.0, 0.5, 0.25], 3.0));
    // A broken one is left out and named.
    world.insert(
        sun,
        DirectionalLight3D {
            energy: f32::NAN,
            ..DirectionalLight3D::default()
        },
    );
    let skipped = gather(&world, camera, &view());
    assert_eq!(skipped.directional, [second]);
    assert_eq!(skipped.broken.len(), 1);
    assert_eq!(skipped.broken[0].0, sun);
    // Despawned: none left over.
    world.despawn(second);
    world.despawn(sun);
    assert!(gather(&world, camera, &view())
        .lighting
        .directional
        .is_empty());
}

#[test]
fn past_four_suns_the_dimmest_are_dropped_and_counted() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    let energies = [1.0, 5.0, 0.5, 3.0, 4.0, 2.0];
    let suns: Vec<Entity> = energies
        .iter()
        .map(|&energy| {
            let e = spawn(&mut world);
            world.insert(
                e,
                DirectionalLight3D {
                    energy,
                    ..DirectionalLight3D::default()
                },
            );
            e
        })
        .collect();
    let lit = gather(&world, camera, &view());
    assert_eq!(lit.lighting.directional.len(), MAX_DIRECTIONAL);
    assert_eq!(lit.dropped_directional, 2);
    // 5, 3, 4, 2 kept — in entity order; 1 and 0.5 dropped.
    assert_eq!(lit.directional, [suns[1], suns[3], suns[4], suns[5]]);
}

#[test]
fn point_and_spot_lights_are_placed_and_culled_by_their_reach() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    let near = lamp(
        &mut world,
        Vec3::new(1.0, 2.0, 0.0),
        PointLight3D::default(),
    );
    // Far behind the camera, its reach not touching the view.
    lamp(
        &mut world,
        Vec3::new(0.0, 0.0, 40.0),
        PointLight3D::default(),
    );
    // Behind, but reaching into the view.
    let reaching = lamp(
        &mut world,
        Vec3::new(0.0, 0.0, 12.0),
        PointLight3D {
            range: 5.0,
            ..PointLight3D::default()
        },
    );
    // Lights nothing: quietly out.
    lamp(
        &mut world,
        Vec3::ZERO,
        PointLight3D {
            energy: 0.0,
            ..PointLight3D::default()
        },
    );
    let spot = spawn(&mut world);
    world.insert(
        spot,
        Transform3D::from_translation(Vec3::new(0.0, 3.0, 0.0))
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    );
    world.insert(spot, SpotLight3D::default());
    let lit = gather(&world, camera, &view());
    let entities: Vec<u32> = lit.punctual.iter().map(|r| r.entity).collect();
    assert_eq!(entities, [near.index(), reaching.index(), spot.index()]);
    assert_eq!(lit.lighting.punctual[0].position, Vec3::new(1.0, 2.0, 0.0));
    let cone = lit.lighting.punctual[2].spot.expect("a spot");
    assert!(cone.direction.abs_diff_eq(Vec3::NEG_Y, 1e-6));
    assert!((cone.outer - 45f32.to_radians()).abs() < 1e-6);
    assert!(lit.broken.is_empty());
    world.insert(
        near,
        PointLight3D {
            range: f32::NAN,
            ..PointLight3D::default()
        },
    );
    let broken = gather(&world, camera, &view());
    assert_eq!(broken.lighting.punctual.len(), 2);
    assert_eq!(broken.broken[0].0, near);
    world.despawn(spot);
    world.despawn(reaching);
    assert_eq!(gather(&world, camera, &view()).lighting.punctual.len(), 0);
}

#[test]
fn past_128_lights_in_view_those_furthest_from_the_eye_are_dropped() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    // 130 in a line from the eye: the two furthest go.
    let all: Vec<Entity> = (0..130)
        .map(|i| {
            lamp(
                &mut world,
                Vec3::new(0.0, 0.0, 5.0 - i as f32),
                PointLight3D {
                    range: 1.0,
                    ..PointLight3D::default()
                },
            )
        })
        .collect();
    let lit = gather(&world, camera, &view());
    assert_eq!(lit.lighting.punctual.len(), MAX_PUNCTUAL);
    assert_eq!(lit.dropped_punctual, 2);
    let kept: Vec<u32> = lit.punctual.iter().map(|r| r.entity).collect();
    assert!(!kept.contains(&all[129].index()) && !kept.contains(&all[128].index()));
    assert!(kept.windows(2).all(|w| w[0] < w[1]), "in entity order");
}

#[test]
fn a_sun_that_gives_nothing_takes_no_slot() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    let off_layers = spawn(&mut world);
    world.insert(
        off_layers,
        DirectionalLight3D {
            energy: 9.0,
            layers: 0,
            ..DirectionalLight3D::default()
        },
    );
    let dark = spawn(&mut world);
    world.insert(
        dark,
        DirectionalLight3D {
            energy: 0.0,
            ..DirectionalLight3D::default()
        },
    );
    let suns: Vec<Entity> = (0..MAX_DIRECTIONAL)
        .map(|_| {
            let e = spawn(&mut world);
            world.insert(e, DirectionalLight3D::default());
            e
        })
        .collect();
    let lit = gather(&world, camera, &view());
    assert_eq!(lit.directional, suns, "the four that light are kept");
    assert_eq!(lit.dropped_directional, 0, "nothing said dropped");
    assert!(lit.broken.is_empty(), "skipped quietly");
}

#[test]
fn a_point_light_lights_whatever_its_scale_a_spot_needs_a_direction() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    let flat = Transform3D::from_translation(Vec3::new(1.0, 0.0, 0.0)).with_scale(Vec3::ZERO);
    let parent = spawn(&mut world);
    world.insert(parent, flat);
    let point = lamp(
        &mut world,
        Vec3::new(0.0, 1.0, 0.0),
        PointLight3D::default(),
    );
    crate::hierarchy::set_parent(&mut world, point, parent).expect("no cycle");
    let spot = spawn(&mut world);
    world.insert(spot, flat);
    world.insert(spot, SpotLight3D::default());
    let lit = gather(&world, camera, &view());
    assert_eq!(lit.lighting.punctual.len(), 1, "the point light lights");
    assert_eq!(lit.punctual[0].entity, point.index());
    assert!(
        lit.lighting.punctual[0]
            .position
            .abs_diff_eq(Vec3::new(1.0, 0.0, 0.0), 1e-6),
        "at its parent's origin, flattened"
    );
    assert_eq!(lit.broken.len(), 1, "the spot has no way to shine");
    assert_eq!(lit.broken[0].0, spot);
}
