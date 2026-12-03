//! What the 3D light and environment tests share: a matte surface, the
//! CPU's reading of a lit wall, the wall drawn, and a count of misses.

use fanalor_render::glam::Vec3;
use fanalor_render::render3d::surface::brdf;
use fanalor_render::render3d::{
    DirectionalLight, LightList3D, Lighting3D, Mesh3D, PunctualLight, StandardSurface,
    SurfaceMaterial3D,
};

use super::surface::*;
use super::*;

/// A rough, light dielectric: what the light tests are lit on.
pub const MATTE: StandardSurface = StandardSurface {
    base_color: [0.8, 0.8, 0.8, 1.0],
    metallic: 0.0,
    roughness: 0.8,
    ..StandardSurface::DEFAULT
};

pub fn point(surface: &StandardSurface) -> brdf::Point {
    brdf::Point {
        base: Vec3::new(
            surface.base_color[0],
            surface.base_color[1],
            surface.base_color[2],
        ),
        metallic: surface.metallic,
        roughness: surface.roughness,
        occlusion: 1.0,
        emissive: Vec3::ZERO,
    }
}

/// What the CPU says the wall's pixel `(x, y)` reads under the
/// directional lights of `suns` and the point and spot lights of
/// `lamps`, with `ambient`: each light's direct share through the BRDF,
/// summed.
pub fn expected_lit(
    surface: &StandardSurface,
    suns: &[DirectionalLight],
    lamps: &[PunctualLight],
    ambient: [f32; 3],
    x: u32,
    y: u32,
) -> [u8; 3] {
    let p = on_wall(x, y);
    let n = Vec3::Z;
    let v = (-p).normalize();
    let point = point(surface);
    let shade = |l: Vec3, color: Vec3| {
        brdf::shade(
            &point,
            &brdf::Light {
                n,
                v,
                l,
                color,
                ambient: Vec3::ZERO,
            },
        )
    };
    let mut sum = brdf::shade(
        &point,
        &brdf::Light {
            n,
            v,
            l: n,
            color: Vec3::ZERO,
            ambient: Vec3::from(ambient),
        },
    );
    for sun in suns {
        sum += shade(
            -sun.direction.normalize(),
            Vec3::from(sun.color) * sun.energy,
        );
    }
    for lamp in lamps {
        let to_light = lamp.position - p;
        let l = if to_light.length_squared() > 1e-30 {
            to_light.normalize()
        } else {
            n
        };
        sum += shade(
            l,
            Vec3::from(lamp.color) * lamp.energy * lamp.attenuation(to_light),
        );
    }
    let sum = sum.min(Vec3::splat(brdf::MAX_LIGHT));
    [encode(sum.x), encode(sum.y), encode(sum.z)]
}

/// The wall through `material`, its instance lit by `list`, under
/// `lighting`.
pub fn wall_under(
    gpu: &mut Gpu,
    material: &SurfaceMaterial3D,
    lighting: Lighting3D,
    list: LightList3D,
) -> Vec<[u8; 4]> {
    let square = Mesh3D::new(&gpu.device, "square", &square(0.5)).expect("a square");
    let mut wall = wall();
    wall.set_lights(&list);
    picture(
        gpu,
        (SIZE, SIZE),
        looking_down_minus_z(FOV, None),
        lighting,
        &[Draw {
            mesh: &square,
            material,
            instances: vec![wall],
        }],
    )
}

/// How many of `pixels` are off the CPU's `want` by more than `by`, and
/// the worst.
pub fn misses(pixels: &[[u8; 4]], by: i32, want: impl Fn(u32, u32) -> [u8; 3]) -> (usize, i32) {
    let mut count = 0;
    let mut worst = 0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let got = pixels[(y * SIZE + x) as usize];
            let want = want(x, y);
            let off = (0..3)
                .map(|i| (i32::from(got[i]) - i32::from(want[i])).abs())
                .max()
                .unwrap_or(0);
            worst = worst.max(off);
            if off > by {
                count += 1;
            }
        }
    }
    (count, worst)
}
