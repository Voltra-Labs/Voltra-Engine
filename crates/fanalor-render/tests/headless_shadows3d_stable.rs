//! Cascades that do not shimmer (stage 140): a quarter texel's move
//! leaves the first cascade bit-identical, and a whole texel's step slides
//! the map under the world without changing the shadow anywhere.

mod common;

use common::shadows::*;
use common::surface::{save, WHITE};
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{Mesh3D, ShadowCascades3D, ShadowSettings3D, View3D};

#[test]
fn a_quarter_texel_s_move_leaves_the_first_cascade_bit_identical() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let cube = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a mesh");
    let white = white(&mut gpu.renderer);
    let direction = Vec3::new(-0.3, -1.0, -0.5).normalize();
    let settings = ShadowSettings3D::default();
    let camera = |x: f32| {
        View3D::perspective(
            Affine3A::from_rotation_translation(
                Quat::from_rotation_x(-0.5),
                Vec3::new(x, 2.5, 4.0),
            ),
            60f32.to_radians(),
            1.0,
            0.1,
            None,
        )
    };
    let fit =
        |x: f32| ShadowCascades3D::fit(&camera(x), 0, direction, &settings, 1024).expect("fits");
    let texel = fit(0.0).cascades[0].texel;
    // Where a quarter texel's move does not cross a texel of the snap —
    // the next one over steps the box a whole texel, which is the point.
    let start = (0..64)
        .map(|i| i as f32 * texel * 0.1)
        .find(|&x| fit(x).cascades[0] == fit(x + texel * 0.25).cascades[0])
        .expect("a start inside a texel");
    let bodies = [
        Body {
            mesh: &plane,
            material: &white,
            instances: vec![ground(Vec3::ZERO, 30.0)],
            casts: true,
        },
        Body {
            mesh: &cube,
            material: &white,
            instances: (0..5)
                .map(|i| {
                    let at = Vec3::new(i as f32 * 1.3 - 2.6, 0.5 + 0.2 * i as f32, -i as f32);
                    instance(at, Quat::from_rotation_y(0.3 * i as f32), 0.7, WHITE)
                })
                .collect(),
            casts: true,
        },
    ];
    let main = camera(start);
    let with = |gpu: &mut Gpu, x: f32| {
        let mut lighting = sun(direction, &main, None, 1024);
        lighting.shadow = Some(fit(x));
        let pixels = shot(gpu, 128, main, lighting, &bodies);
        (pixels, shadow_layer(gpu, 0))
    };
    let (pixels, layer) = with(&mut gpu, start);
    let (moved_pixels, moved_layer) = with(&mut gpu, start + texel * 0.25);
    save("shadow3d_stable", 128, 128, &pixels);
    assert!(
        layer.iter().any(|&d| f32::from_bits(d) < 1.0),
        "casters drawn"
    );
    let differing = layer
        .iter()
        .zip(&moved_layer)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0, "texels of the first cascade changed");
    let changed = pixels
        .iter()
        .zip(&moved_pixels)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(changed, 0, "pixels whose shadow changed");
    let (dark, _) = darker(
        &shot_unshadowed(&mut gpu, &main, direction, &bodies),
        &pixels,
        8,
    );
    assert!(dark > 200, "{dark} pixels in shadow");
    // A move of a texel and a half steps the box: the readback sees it…
    let step = start + texel * 1.5;
    assert_ne!(fit(step).cascades[0], fit(start).cascades[0], "it stepped");
    let (stepped_pixels, stepped) = with(&mut gpu, step);
    assert!(layer != stepped, "a stepped cascade reads differently");
    // …but it stepped by whole texels, so the map slid under the world
    // and the shadow at every world point the camera sees is the same —
    // what keeps a moving camera's shadows from shimmering. Allowed: a
    // pixel or two of a depth rounded the other way at an edge.
    let shimmered = pixels
        .iter()
        .zip(&stepped_pixels)
        .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 2))
        .count();
    assert!(
        shimmered * 1000 <= pixels.len(),
        "{shimmered} of {} pixels changed as the box stepped",
        pixels.len()
    );
}

fn shot_unshadowed(
    gpu: &mut Gpu,
    view: &View3D,
    direction: Vec3,
    bodies: &[Body<'_>],
) -> Vec<[u8; 4]> {
    shot(gpu, 128, *view, sun(direction, view, None, 1024), bodies)
}
