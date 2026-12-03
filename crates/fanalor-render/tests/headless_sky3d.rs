//! A sky that lights, in pixels: the BRDF table as uploaded, the
//! prefiltered cube read back against the CPU — its mirror level the
//! panorama, its roughest the diffuse irradiance — and a chrome sphere
//! reflecting a red and blue sky on the sides it should, in front of that
//! sky drawn behind it.
//!
//! Set `FANALOR_SHOT_DIR` to keep the pictures.

mod common;

use common::sky::*;
use common::surface::*;
use common::*;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::{
    brdf_table, dfg, face_direction, Lighting3D, Look3D, Mesh3D, Panorama, Sky3D, SkyLight3D,
    StandardSurface, SurfaceTextures, BRDF_TABLE_SIZE,
};

#[test]
fn the_brdf_table_on_the_gpu_is_the_cpu_s_and_its_corners_known() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let table = gpu.renderer.surface_layouts().sky.table.clone();
    let size = BRDF_TABLE_SIZE;
    let texels = read_halves(&gpu, table.texture(), (0, 0), (size, size), 2);
    let cpu = brdf_table();
    for (got, want) in texels.iter().zip(&cpu) {
        // A half float's precision, and no more.
        assert!((got[0] - want[0]).abs() < 1e-3 && (got[1] - want[1]).abs() < 1e-3);
    }
    let corner = |x: u32, y: u32| &texels[(y * size + x) as usize];
    // Smooth, head on: a mirror reflects f0 — A 1, B 0.
    let head_on = corner(size - 1, 0);
    assert!(
        (head_on[0] - 1.0).abs() <= 0.01 && head_on[1].abs() <= 0.01,
        "{head_on:?}"
    );
    // Smooth, grazing: Fresnel's white, nearly all bias. (The rough
    // corners are pinned against a quadrature in `brdf_table`'s tests.)
    let grazing = corner(0, 0);
    assert!(grazing[0] < 0.1 && grazing[1] > 0.85, "{grazing:?}");
}

#[test]
fn the_cube_s_mirror_level_is_the_panorama_and_its_roughest_the_irradiance() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Smooth enough for a 32² cube, and within the harmonics' band, so
    // their irradiance is exact: 1 + 0.5 x + 0.3 y.
    let sky = panorama(256, 128, |d| [1.0 + 0.5 * d.x + 0.3 * d.y; 3]);
    let map = map(&mut gpu, sky.clone(), 32);
    assert_eq!((map.size(), map.mips()), (32, 3));
    let last = map.mips() - 1;
    let side = 32 >> last;
    let mut worst_mirror = 0.0f32;
    let mut worst_rough = 0.0f32;
    for face in 0..6 {
        let mirror = read_halves(&gpu, map.cube(), (0, face), (32, 32), 4);
        let rough = read_halves(&gpu, map.cube(), (last, face), (side, side), 4);
        let at = |n: u32, x: u32, y: u32| {
            let s = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let t = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            face_direction(face, s, t)
        };
        for y in 0..32 {
            for x in 0..32 {
                let want = sky.radiance(at(32, x, y)).x;
                let got = mirror[(y * 32 + x) as usize][0];
                worst_mirror = worst_mirror.max((got - want).abs() / want);
            }
        }
        for y in 0..side {
            for x in 0..side {
                let want = map.irradiance().at(at(side, x, y)).x;
                let got = rough[(y * side + x) as usize][0];
                worst_rough = worst_rough.max((got - want).abs() / want);
            }
        }
    }
    // Each face looks where the lookup says: a misturned face would read
    // the far side of the sky, up to 2 × 0.58 off.
    assert!(
        worst_mirror < 0.03,
        "mirror level off the panorama by {worst_mirror}"
    );
    assert!(
        worst_rough < 0.05,
        "roughness 1 off the irradiance by {worst_rough}, not within 5 %"
    );
}

/// A chrome ball, two metres across, three metres ahead.
fn chrome_ball(gpu: &mut Gpu, sky: Panorama, roughness: f32) -> Vec<[u8; 4]> {
    let ball = Mesh3D::new(&gpu.device, "sphere", &sphere(32, 64)).expect("a sphere");
    let chrome = gpu.renderer.surface_material(
        &StandardSurface {
            base_color: [1.0; 4],
            metallic: 1.0,
            roughness,
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures::NONE,
    );
    let map = map(gpu, sky, 64);
    let lighting = Lighting3D {
        sky_light: Some(SkyLight3D {
            irradiance: *map.irradiance(),
            energy: 1.0,
        }),
        sky: Some(Sky3D::Panorama { energy: 1.0 }),
        ..Lighting3D::DARK
    };
    picture_in(
        gpu,
        (SIZE, SIZE),
        looking_down_minus_z(FOV, None),
        lighting,
        &[Draw {
            mesh: &ball,
            material: &chrome,
            instances: vec![instance(
                Vec3::new(0.0, 0.0, -DISTANCE),
                Quat::IDENTITY,
                2.0,
                WHITE,
            )],
        }],
        (0.0, &Look3D::NEUTRAL),
        Some(&map),
    )
}

#[test]
fn a_chrome_sphere_reflects_a_red_and_blue_sky_on_the_right_sides() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let pixels = chrome_ball(&mut gpu, red_blue(), 0.0);
    save("sky3d_chrome", SIZE, SIZE, &pixels);
    let at = |x: u32, y: u32| pixels[(y * SIZE + x) as usize];
    // The sky behind: +X to the right is red, −X to the left blue.
    for (x, red) in [(1, false), (SIZE - 2, true)] {
        let p = at(x, 1);
        let want = if red { [255, 0, 0] } else { [0, 0, 255] };
        assert!(within(p, want, 1), "the sky at ({x}, 1): {p:?}");
    }
    // The ball's right half faces +X: it reflects the red side; its left
    // half the blue. Halfway out from the centre the normal is 30° over,
    // the reflection 60° round toward that side.
    let middle = SIZE / 2;
    let quarter = 7;
    let right = at(middle + quarter, middle);
    let left = at(middle - quarter, middle);
    assert!(right[0] > 200 && right[2] < 30, "the right half: {right:?}");
    assert!(left[2] > 200 && left[0] < 30, "the left half: {left:?}");
    // Up and down along the middle the split stays: still the side seen.
    for y in [middle - quarter, middle + quarter] {
        assert!(at(middle + quarter, y)[0] > at(middle + quarter, y)[2]);
        assert!(at(middle - quarter, y)[2] > at(middle - quarter, y)[0]);
    }
}

#[test]
fn a_rough_metal_blurs_the_split_and_a_white_sky_reflects_the_table() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Rough: both sides of the ball are purple-ish, the split smeared.
    let pixels = chrome_ball(&mut gpu, red_blue(), 1.0);
    save("sky3d_rough", SIZE, SIZE, &pixels);
    let middle = SIZE / 2;
    let p = pixels[(middle * SIZE + middle + 7) as usize];
    assert!(
        p[0] > p[2] && p[2] > 40,
        "rough right half still leans red, blurred: {p:?}"
    );

    // A white sky through the cube and the table: a white metal facing
    // the eye reflects the table's A + B at n·v 1 — and more than the
    // uniform white ambient through Karis's fit, made for UE4's Smith
    // rather than the height-correlated one the table and the lights use.
    let white = panorama(64, 32, |_| [1.0; 3]);
    let lit = chrome_ball(&mut gpu, white, 0.5);
    let ball = Mesh3D::new(&gpu.device, "sphere", &sphere(32, 64)).expect("a sphere");
    let metal = gpu.renderer.surface_material(
        &StandardSurface {
            base_color: [1.0; 4],
            metallic: 1.0,
            roughness: 0.5,
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures::NONE,
    );
    let uniform = picture(
        &mut gpu,
        (SIZE, SIZE),
        looking_down_minus_z(FOV, None),
        Lighting3D {
            ambient: [1.0; 3],
            ..Lighting3D::DARK
        },
        &[Draw {
            mesh: &ball,
            material: &metal,
            instances: vec![instance(
                Vec3::new(0.0, 0.0, -DISTANCE),
                Quat::IDENTITY,
                2.0,
                WHITE,
            )],
        }],
    );
    let centre = (middle * SIZE + middle) as usize;
    let [a, b] = dfg(1.0, 0.5);
    let want = encode(a + b);
    let (got, fit) = (lit[centre], uniform[centre]);
    assert!(within(got, [want; 3], 3), "{got:?}, the table's {want}");
    assert!(got[0] > fit[0] + 10, "{got:?} over the fit's {fit:?}");
}
