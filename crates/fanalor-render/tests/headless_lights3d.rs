//! Point, spot and several directional lights and the per-instance light
//! list, in pixels: each read back and compared with the CPU twins —
//! `render3d::surface::brdf` for the surface, `PunctualLight::attenuation`
//! for the falloff and the cone.
//!
//! Set `FANALOR_SHOT_DIR` to keep the pictures.

mod common;

use common::lights::*;
use common::surface::*;
use common::*;
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::{
    DirectionalLight, LightList3D, Lighting3D, PunctualLight, SpotCone, SurfaceTextures,
};

#[test]
fn a_point_light_falls_off_as_the_cpu_says_and_reaches_zero_at_its_range() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = gpu
        .renderer
        .surface_material(&MATTE, &SurfaceTextures::NONE);
    let lamp = PunctualLight {
        position: Vec3::new(0.3, 0.2, -DISTANCE + 1.0),
        color: [1.0, 0.8, 0.6],
        energy: 1.5,
        range: 1.6,
        spot: None,
    };
    let lighting = Lighting3D {
        punctual: vec![lamp],
        ..Lighting3D::DARK
    };
    let pixels = wall_under(&mut gpu, &material, lighting, LightList3D::new(0, &[0]));
    save("lights3d_point", SIZE, SIZE, &pixels);
    let (count, worst) = misses(&pixels, 2, |x, y| {
        expected_lit(&MATTE, &[], &[lamp], [0.0; 3], x, y)
    });
    assert_eq!(
        count, 0,
        "{count} pixels off the CPU by more than 2 (worst {worst})"
    );
    // Past the range: nothing at all; inside it, light.
    let mut dark = 0;
    let mut lit = 0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = pixels[(y * SIZE + x) as usize];
            let distance = (lamp.position - on_wall(x, y)).length();
            if distance >= lamp.range {
                assert_eq!(&p[..3], &[0, 0, 0], "lit past the range at {x}, {y}");
                dark += 1;
            } else if distance < lamp.range - 0.2 {
                assert!(p[0] > 0, "dark inside the range at {x}, {y}");
                lit += 1;
            }
        }
    }
    assert!(dark > 200 && lit > 1000, "{dark} dark, {lit} lit");
    eprintln!("point light: worst {worst}/255 of the CPU; {dark} pixels past the range");
}

#[test]
fn a_point_light_on_the_surface_is_finite() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = gpu
        .renderer
        .surface_material(&MATTE, &SurfaceTextures::NONE);
    // A millimetre off the wall, over the middle pixel: closer than the
    // centimetre the inverse square stops at.
    let lamp = PunctualLight {
        position: on_wall(32, 32) + Vec3::Z * 0.001,
        color: [1.0; 3],
        energy: 1.0,
        range: 1.0,
        spot: None,
    };
    let pixels = wall_under(
        &mut gpu,
        &material,
        Lighting3D {
            punctual: vec![lamp],
            ..Lighting3D::DARK
        },
        LightList3D::new(0, &[0]),
    );
    // Saturated there, not NaN (which reads back black) nor a hole, and
    // falling away around it.
    let middle = pixels[(32 * SIZE + 32) as usize];
    assert_eq!(&middle[..3], &[255, 255, 255], "{middle:?}");
    let corner = pixels[(8 * SIZE + 8) as usize];
    assert!(corner[0] < 255, "{corner:?}");
}

#[test]
fn a_spot_cone_is_whole_inside_its_inner_angle_and_dark_past_its_outer() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = gpu
        .renderer
        .surface_material(&MATTE, &SurfaceTextures::NONE);
    let (inner, outer) = (10f32, 18f32);
    let spot = PunctualLight {
        position: Vec3::ZERO,
        color: [1.0; 3],
        energy: 6.0,
        range: 10.0,
        spot: Some(SpotCone {
            direction: Vec3::NEG_Z,
            inner: inner.to_radians(),
            outer: outer.to_radians(),
        }),
    };
    let whole = PunctualLight { spot: None, ..spot };
    let pixels = wall_under(
        &mut gpu,
        &material,
        Lighting3D {
            punctual: vec![spot],
            ..Lighting3D::DARK
        },
        LightList3D::new(0, &[0]),
    );
    save("lights3d_spot", SIZE, SIZE, &pixels);
    let (count, worst) = misses(&pixels, 2, |x, y| {
        expected_lit(&MATTE, &[], &[spot], [0.0; 3], x, y)
    });
    assert_eq!(count, 0, "{count} pixels off the CPU (worst {worst})");
    let (mut inside, mut outside) = (0, 0);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = pixels[(y * SIZE + x) as usize];
            let angle = on_wall(x, y)
                .normalize()
                .angle_between(Vec3::NEG_Z)
                .to_degrees();
            if angle < inner - 1.0 {
                // The cone takes nothing: lit as the light without one.
                let want = expected_lit(&MATTE, &[], &[whole], [0.0; 3], x, y);
                assert!(
                    within(p, want, 2),
                    "{p:?} at {angle}° inside, want {want:?}"
                );
                inside += 1;
            } else if angle > outer + 1.0 {
                assert!(p[..3].iter().all(|&c| c == 0), "{p:?} at {angle}° outside");
                outside += 1;
            }
        }
    }
    assert!(
        inside > 100 && outside > 1000,
        "{inside} inside, {outside} outside"
    );
}

/// Two suns: a warm one from the upper right, a cool one from the left.
fn two_suns() -> [DirectionalLight; 2] {
    [
        DirectionalLight {
            direction: Vec3::new(-0.6, -0.5, -1.0).normalize(),
            color: [1.0, 0.7, 0.4],
            energy: 1.2,
        },
        DirectionalLight {
            direction: Vec3::new(0.9, 0.1, -0.6).normalize(),
            color: [0.3, 0.5, 1.0],
            energy: 0.8,
        },
    ]
}

#[test]
fn two_suns_add_and_an_instance_s_bits_choose_between_them() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = gpu
        .renderer
        .surface_material(&MATTE, &SurfaceTextures::NONE);
    let suns = two_suns();
    let ambient = [0.02, 0.02, 0.03];
    let lighting = Lighting3D {
        directional: suns.to_vec(),
        ambient,
        ..Lighting3D::DARK
    };
    let both = wall_under(
        &mut gpu,
        &material,
        lighting.clone(),
        LightList3D::default(),
    );
    save("lights3d_two_suns", SIZE, SIZE, &both);
    let (count, worst) = misses(&both, 2, |x, y| {
        expected_lit(&MATTE, &suns, &[], ambient, x, y)
    });
    assert_eq!(count, 0, "both: {count} off (worst {worst})");
    for (bits, sun) in [(0b01, 0), (0b10, 1)] {
        let one = wall_under(
            &mut gpu,
            &material,
            lighting.clone(),
            LightList3D::new(bits, &[]),
        );
        let (count, worst) = misses(&one, 2, |x, y| {
            expected_lit(&MATTE, &suns[sun..=sun], &[], ambient, x, y)
        });
        assert_eq!(count, 0, "sun {sun} alone: {count} off (worst {worst})");
    }
    // Each adds: the pair is brighter than either.
    let middle = both[(32 * SIZE + 32) as usize];
    let warm = expected_lit(&MATTE, &suns[..1], &[], ambient, 32, 32);
    assert!(middle[2] > warm[2] + 20, "{middle:?} over {warm:?}");
}

#[test]
fn an_instance_is_lit_by_the_lights_its_list_names_and_no_other() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = gpu
        .renderer
        .surface_material(&MATTE, &SurfaceTextures::NONE);
    // Nine lights in front of the wall, the ninth bright and central.
    let mut lamps: Vec<PunctualLight> = (0..8)
        .map(|i| {
            let angle = i as f32 / 8.0 * std::f32::consts::TAU;
            PunctualLight {
                position: Vec3::new(angle.cos(), angle.sin(), -DISTANCE + 0.8),
                color: [0.4 + 0.07 * i as f32, 0.5, 0.9 - 0.08 * i as f32],
                energy: 0.3,
                range: 3.0,
                spot: None,
            }
        })
        .collect();
    lamps.push(PunctualLight {
        position: Vec3::new(0.0, 0.0, -DISTANCE + 0.5),
        color: [1.0; 3],
        energy: 5.0,
        range: 3.0,
        spot: None,
    });
    let lighting = Lighting3D {
        punctual: lamps.clone(),
        ..Lighting3D::DARK
    };
    let eight: Vec<u8> = (0..8).collect();
    let pixels = wall_under(
        &mut gpu,
        &material,
        lighting.clone(),
        LightList3D::new(0, &eight),
    );
    save("lights3d_eight_of_nine", SIZE, SIZE, &pixels);
    let (count, worst) = misses(&pixels, 2, |x, y| {
        expected_lit(&MATTE, &[], &lamps[..8], [0.0; 3], x, y)
    });
    assert_eq!(count, 0, "the eight named: {count} off (worst {worst})");
    // An index past the frame's lights lights nothing; the ninth alone
    // lights as itself.
    let past = wall_under(
        &mut gpu,
        &material,
        lighting.clone(),
        LightList3D::new(0, &[100]),
    );
    assert!(
        past.iter().all(|p| p[..3] == [0, 0, 0]),
        "an index past 9 lit"
    );
    let ninth = wall_under(&mut gpu, &material, lighting, LightList3D::new(0, &[8]));
    let (count, _) = misses(&ninth, 2, |x, y| {
        expected_lit(&MATTE, &[], &lamps[8..], [0.0; 3], x, y)
    });
    assert_eq!(count, 0);
}

/// An unlit white surface: what the fog tests fade.

#[test]
fn every_light_kind_at_once_stays_within_the_budget_and_draws() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = gpu
        .renderer
        .surface_material(&MATTE, &SurfaceTextures::NONE);
    // 128 lights and four suns: the full array.
    let lamps: Vec<PunctualLight> = (0..128)
        .map(|i| PunctualLight {
            position: Vec3::new(
                (i % 16) as f32 * 0.2 - 1.5,
                (i / 16) as f32 * 0.3 - 1.0,
                -2.5,
            ),
            color: [1.0; 3],
            energy: 0.05,
            range: 1.0,
            spot: None,
        })
        .collect();
    let suns = [two_suns(), two_suns()].concat();
    let picked: Vec<u8> = vec![120, 3, 64, 127, 0, 15, 77, 99];
    let named: Vec<PunctualLight> = picked.iter().map(|&i| lamps[usize::from(i)]).collect();
    let pixels = wall_under(
        &mut gpu,
        &material,
        Lighting3D {
            directional: suns.clone(),
            punctual: lamps,
            ..Lighting3D::DARK
        },
        LightList3D::new(0b1111, &picked),
    );
    let (count, worst) = misses(&pixels, 2, |x, y| {
        expected_lit(&MATTE, &suns, &named, [0.0; 3], x, y)
    });
    assert_eq!(count, 0, "{count} off (worst {worst})");
}
