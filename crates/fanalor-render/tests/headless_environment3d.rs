//! The 3D environment in pixels: the fog and the sky, read back and
//! compared with the CPU twins — `Fog::amount` and `SkyGradient::color`.
//!
//! Set `FANALOR_SHOT_DIR` to keep the pictures.

mod common;

use common::lights::*;
use common::surface::*;
use common::*;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::{
    AlphaMode, Fog, Instance3D, LightList3D, Lighting3D, Mesh3D, SkyGradient, StandardSurface,
    SurfaceMaterial3D, SurfaceTextures,
};

fn white_unlit(gpu: &mut Gpu) -> SurfaceMaterial3D {
    unlit(&mut gpu.renderer)
}

#[test]
fn fog_fades_by_distance_and_height_as_the_cpu_says() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = white_unlit(&mut gpu);
    let fog = Fog {
        color: [0.2, 0.4, 0.6],
        density: 0.25,
        height: -0.5,
        height_falloff: 0.8,
        sky_tint: 0.0,
    };
    let pixels = wall_under(
        &mut gpu,
        &material,
        Lighting3D {
            fog: Some(fog),
            ..Lighting3D::DARK
        },
        LightList3D::default(),
    );
    save("lights3d_fog_wall", SIZE, SIZE, &pixels);
    let fogged = |x: u32, y: u32| {
        let amount = fog.amount(Vec3::ZERO, on_wall(x, y));
        let c = Vec3::ONE.lerp(Vec3::from(fog.color), amount);
        [encode(c.x), encode(c.y), encode(c.z)]
    };
    let (count, worst) = misses(&pixels, 2, fogged);
    assert_eq!(count, 0, "{count} off the CPU's fog (worst {worst})");
    // Thicker below: the bottom row is nearer the fog's colour.
    let (top, bottom) = (pixels[32], pixels[((SIZE - 1) * SIZE + 32) as usize]);
    assert!(bottom[0] < top[0], "{bottom:?} below {top:?}");

    // Plain distance fog at known depths: squares at 2, 5, 10 and 20 m.
    let distance_fog = Fog {
        height_falloff: 0.0,
        density: 0.08,
        ..fog
    };
    let square = Mesh3D::new(&gpu.device, "square", &square(0.5)).expect("a square");
    let depths = [2.0f32, 5.0, 10.0, 20.0];
    let instances: Vec<Instance3D> = depths
        .iter()
        .enumerate()
        .map(|(i, &d)| {
            // Side by side, each filling a quarter of the view's width.
            let x = (i as f32 - 1.5) * 0.25;
            let at = Vec3::new(x, 0.0, -1.0) * d;
            instance(at, Quat::IDENTITY, 0.2 * d, WHITE)
        })
        .collect();
    let pixels = picture(
        &mut gpu,
        (SIZE, SIZE),
        looking_down_minus_z(FOV, None),
        Lighting3D {
            fog: Some(distance_fog),
            ..Lighting3D::DARK
        },
        &[Draw {
            mesh: &square,
            material: &material,
            instances,
        }],
    );
    save("lights3d_fog_depths", SIZE, SIZE, &pixels);
    let tan = (FOV.to_radians() * 0.5).tan();
    for (i, &d) in depths.iter().enumerate() {
        // The square's centre on screen.
        let nx = (i as f32 - 1.5) * 0.25 / tan;
        let x = ((nx * 0.5 + 0.5) * SIZE as f32) as u32;
        let p = pixels[(32 * SIZE + x) as usize];
        let point = Vec3::new((i as f32 - 1.5) * 0.25, 0.0, -1.0) * d;
        let amount = distance_fog.amount(Vec3::ZERO, point);
        let c = Vec3::ONE.lerp(Vec3::from(distance_fog.color), amount);
        let want = [encode(c.x), encode(c.y), encode(c.z)];
        assert!(within(p, want, 2), "{d} m: {p:?}, want {want:?} ({amount})");
    }
}

/// A sky of three distinct colours.
const SKY: SkyGradient = SkyGradient {
    top: [0.05, 0.15, 0.6],
    horizon: [0.7, 0.75, 0.8],
    bottom: [0.25, 0.2, 0.1],
};

fn sky_at(x: u32, y: u32) -> [u8; 3] {
    let c = SKY.color(on_wall(x, y).normalize());
    [encode(c.x), encode(c.y), encode(c.z)]
}

#[test]
fn the_sky_is_drawn_behind_the_geometry_only_and_under_what_blends() {
    for samples in [1, 4] {
        let Some(mut gpu) = gpu() else {
            eprintln!("no adapter: skipping");
            return;
        };
        gpu.renderer.set_msaa(samples);
        let red = unlit(&mut gpu.renderer);
        let glass = gpu.renderer.surface_material(
            &StandardSurface {
                alpha: AlphaMode::Blend,
                ..StandardSurface::UNLIT
            },
            &SurfaceTextures::NONE,
        );
        let square = Mesh3D::new(&gpu.device, "square", &square(0.5)).expect("a square");
        // A red square in the middle, a half-clear white one lower left.
        let middle = instance(Vec3::new(0.0, 0.0, -DISTANCE), Quat::IDENTITY, 0.8, RED);
        let pane = instance(
            Vec3::new(-0.7, -0.7, -DISTANCE),
            Quat::IDENTITY,
            0.6,
            [1.0, 1.0, 1.0, 0.5],
        );
        let pixels = picture(
            &mut gpu,
            (SIZE, SIZE),
            looking_down_minus_z(FOV, None),
            Lighting3D {
                sky: Some(SKY.into()),
                ..Lighting3D::DARK
            },
            &[
                Draw {
                    mesh: &square,
                    material: &red,
                    instances: vec![middle],
                },
                Draw {
                    mesh: &square,
                    material: &glass,
                    instances: vec![pane],
                },
            ],
        );
        save(&format!("lights3d_sky_{samples}x"), SIZE, SIZE, &pixels);
        // Whether pixel (x, y) lies on a square of `half` metres about `at`.
        let on = |x: u32, y: u32, at: Vec3, half: f32, margin: f32| {
            let p = on_wall(x, y);
            (p.x - at.x).abs() < half - margin && (p.y - at.y).abs() < half - margin
        };
        let (mut sky, mut wall, mut blended) = (0, 0, 0);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let p = pixels[(y * SIZE + x) as usize];
                let near_edge =
                    on(x, y, middle_at(), 0.4, -0.08) && !on(x, y, middle_at(), 0.4, 0.08);
                let near_pane = on(x, y, pane_at(), 0.3, -0.08);
                if on(x, y, middle_at(), 0.4, 0.08) {
                    assert!(is_red(p), "{p:?} on the square at {x}, {y}");
                    wall += 1;
                } else if on(x, y, pane_at(), 0.3, 0.08) {
                    // Half white over the sky: blended after it.
                    let s = sky_at(x, y).map(decode);
                    let mix = s.map(|c| c * 0.5 + 0.5);
                    let want = [encode(mix[0]), encode(mix[1]), encode(mix[2])];
                    assert!(within(p, want, 2), "{p:?} on the pane, want {want:?}");
                    blended += 1;
                } else if !near_edge && !near_pane {
                    let want = sky_at(x, y);
                    assert!(within(p, want, 2), "{p:?} at {x}, {y}: sky {want:?}");
                    sky += 1;
                }
            }
        }
        assert!(
            sky > 2000 && wall > 150 && blended > 80,
            "{sky} {wall} {blended}"
        );
    }
}

fn middle_at() -> Vec3 {
    Vec3::new(0.0, 0.0, -DISTANCE)
}

fn pane_at() -> Vec3 {
    Vec3::new(-0.7, -0.7, -DISTANCE)
}

#[test]
fn fog_tinted_by_the_sky_fades_distant_things_into_it() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let material = white_unlit(&mut gpu);
    let square = Mesh3D::new(&gpu.device, "square", &square(0.5)).expect("a square");
    let fog = Fog {
        color: [1.0, 0.0, 1.0],
        density: 0.06,
        height: 0.0,
        height_falloff: 0.0,
        sky_tint: 1.0,
    };
    // A near square on the left, a far one on the right, both a quarter
    // of the view across.
    let near = instance(Vec3::new(-0.5, 0.0, -2.0), Quat::IDENTITY, 0.5, WHITE);
    let far = instance(Vec3::new(20.0, 0.0, -80.0), Quat::IDENTITY, 20.0, WHITE);
    let pixels = picture(
        &mut gpu,
        (SIZE, SIZE),
        looking_down_minus_z(FOV, None),
        Lighting3D {
            sky: Some(SKY.into()),
            fog: Some(fog),
            ..Lighting3D::DARK
        },
        &[Draw {
            mesh: &square,
            material: &material,
            instances: vec![near, far],
        }],
    );
    save("lights3d_fog_into_sky", SIZE, SIZE, &pixels);
    let pixel_of = |p: Vec3| {
        let tan = (FOV.to_radians() * 0.5).tan();
        let ndc = (p.truncate() / -p.z) / tan;
        let x = ((ndc.x * 0.5 + 0.5) * SIZE as f32) as u32;
        let y = ((0.5 - ndc.y * 0.5) * SIZE as f32) as u32;
        (x, y)
    };
    // The far square: within 3/255 of the sky behind it, no magenta.
    let (x, y) = pixel_of(Vec3::new(20.0, 0.0, -80.0));
    let p = pixels[(y * SIZE + x) as usize];
    let want = sky_at(x, y);
    assert!(within(p, want, 3), "far {p:?}, sky {want:?}");
    // The near one: between white and the sky, as the CPU says.
    let (x, y) = pixel_of(Vec3::new(-0.5, 0.0, -2.0));
    let p = pixels[(y * SIZE + x) as usize];
    let amount = fog.amount(Vec3::ZERO, Vec3::new(-0.5, 0.0, -2.0));
    let sky = SKY.color(Vec3::new(-0.5, 0.0, -2.0).normalize());
    let c = Vec3::ONE.lerp(sky, amount);
    let want = [encode(c.x), encode(c.y), encode(c.z)];
    assert!(within(p, want, 2), "near {p:?}, want {want:?}");
    assert!(p[0] > 240, "near stays nearly white: {p:?}");
}
