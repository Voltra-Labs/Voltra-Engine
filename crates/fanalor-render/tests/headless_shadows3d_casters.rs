//! Who casts and who receives (stage 140): a surface told not to receive,
//! a masked surface and a custom cut-out casting only what they keep.

mod common;

use common::shadows::*;
use common::surface::{save, WHITE};
use common::*;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::{
    AlphaMode, Mesh3D, StandardSurface, SurfaceLighting, SurfaceTextures,
};
use fanalor_render::{Filter, Texture};

#[test]
fn a_surface_that_does_not_receive_shows_no_shadow() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let cube = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a mesh");
    let white = white(&mut gpu.renderer);
    let direction = Vec3::new(-0.5, -1.0, 0.0).normalize();
    let view = top_down(CENTER_X, 0.0, 10.0, HALF);
    let mut floor = ground(Vec3::ZERO, 20.0);
    floor.set_receives_shadows(false);
    let bodies = |floor| {
        [
            Body {
                mesh: &plane,
                material: &white,
                instances: vec![floor],
                casts: true,
            },
            Body {
                mesh: &cube,
                material: &white,
                instances: vec![instance(
                    Vec3::new(0.0, 3.0, 0.0),
                    Quat::IDENTITY,
                    1.0,
                    WHITE,
                )],
                casts: true,
            },
        ]
    };
    let unshadowed = shot(
        &mut gpu,
        SIZE,
        view,
        sun(direction, &view, None, 1024),
        &bodies(floor),
    );
    let lighting = sun(direction, &view, Some(one_cascade()), 1024);
    let pixels = shot(&mut gpu, SIZE, view, lighting.clone(), &bodies(floor));
    assert_eq!(darker(&unshadowed, &pixels, 1).0, 0, "no shadow on it");
    let receiving = shot(
        &mut gpu,
        SIZE,
        view,
        lighting,
        &bodies(ground(Vec3::ZERO, 20.0)),
    );
    let (dark, _) = darker(&unshadowed, &receiving, 8);
    assert!(dark > 5000, "{dark}: the same floor receiving does show it");
}

#[test]
fn a_masked_surface_casts_only_what_it_keeps() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let white = white(&mut gpu.renderer);
    // The first half of u kept, the second cut.
    let cut = Texture::from_rgba8(
        &gpu.device,
        &gpu.queue,
        "half-cut",
        &[
            [255, 255, 255, 255],
            [255, 255, 255, 255],
            [255, 255, 255, 0],
            [255, 255, 255, 0],
        ]
        .concat(),
        4,
        1,
        Filter::Linear,
    )
    .expect("a texture");
    let mask = gpu.renderer.surface_material(
        &StandardSurface {
            alpha: AlphaMode::Mask(0.5),
            double_sided: true,
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures {
            base_color: Some(&cut),
            ..SurfaceTextures::NONE
        },
    );
    half_plate_casts(&mut gpu, &plane, &white, &mask, "shadow3d_mask");
}

/// A 2 m plate 2 m up through `cut` (its first half of u kept), its u
/// along x from −1; the sun along (−1, −1): the whole plate's shadow would
/// be x −3 to −1, its kept half's −3 to −2.
fn half_plate_casts(
    gpu: &mut Gpu,
    plane: &Mesh3D,
    white: &fanalor_render::render3d::SurfaceMaterial3D,
    cut: &fanalor_render::render3d::SurfaceMaterial3D,
    name: &str,
) {
    let direction = Vec3::new(-1.0, -1.0, 0.0).normalize();
    let view = top_down(CENTER_X, 0.0, 10.0, HALF);
    let lighting = sun(direction, &view, Some(one_cascade()), 1024);
    let texel = lighting.shadow.as_ref().expect("fitted").cascades[0].texel;
    let bodies = [
        Body {
            mesh: plane,
            material: white,
            instances: vec![ground(Vec3::ZERO, 20.0)],
            casts: true,
        },
        Body {
            mesh: plane,
            material: cut,
            instances: vec![ground(Vec3::new(0.0, 2.0, 0.0), 1.0)],
            casts: true,
        },
    ];
    let pixels = shot(gpu, SIZE, view, lighting, &bodies);
    save(name, SIZE, SIZE, &pixels);
    let column = |x: f32| ((x - CENTER_X + HALF) / (2.0 * HALF) * SIZE as f32) as usize;
    let y = SIZE as usize / 2;
    let at = |x: usize| level(pixels[y * SIZE as usize + x]);
    let (lit, dark) = (at(column(-3.4)), at(column(-2.5)));
    assert!(lit - dark > 30, "lit {lit}, shadowed {dark}");
    assert!(
        (at(column(-1.5)) - lit).abs() <= 2,
        "the cut half casts nothing"
    );
    let levels: Vec<i32> = (0..column(-1.05)).map(at).collect();
    let threshold = (lit + dark) as f32 * 0.5;
    let (left, right) = crossings(&levels, threshold, |i| CENTER_X + world_of(i as f32));
    for (got, want) in [(left, -3.0), (right, -2.0)] {
        assert!(
            (got - want).abs() <= 2.0 * texel,
            "{name}: a cut-out's edge at {got}, its geometry's at {want}"
        );
    }
}

#[test]
fn a_custom_surface_cut_out_casts_as_it_is_drawn() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let white = white(&mut gpu.renderer);
    // Its own `surface()` keeps the first half of u: the shadow pass runs
    // it through `fs_cutout`, as the main pass draws it.
    let half = "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.alpha = select(0.0, 1.0, in.uv.x < 0.5);\n    return s;\n}\n";
    let shading = common::custom::shading(half, &[], &[], SurfaceLighting::Lit);
    let cut = gpu.renderer.custom_surface_material(
        &StandardSurface {
            alpha: AlphaMode::Mask(0.5),
            double_sided: true,
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures::NONE,
        Some(&shading),
    );
    half_plate_casts(&mut gpu, &plane, &white, &cut, "shadow3d_custom_cut");
}
