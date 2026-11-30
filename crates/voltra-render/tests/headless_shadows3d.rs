//! Directional shadows, cascaded (stage 140): a cube's shadow where its
//! geometry puts it, no acne on a grazing plane, cascades that do not
//! shimmer as the camera moves, casters out of view, cut-outs, and a
//! surface that does not receive.

mod common;

use common::shadows::*;
use common::surface::{save, WHITE};
use common::*;
use voltra_render::glam::{Affine3A, Quat, Vec3};
use voltra_render::render3d::{
    AlphaMode, Mesh3D, ShadowCascades3D, ShadowSettings3D, StandardSurface, SurfaceLighting,
    SurfaceTextures, View3D,
};
use voltra_render::{Filter, Texture};

const SIZE: u32 = 256;
/// The top-down camera's view: over x = −1.5, 2 m to each side.
const CENTER_X: f32 = -1.5;
const HALF: f32 = 2.0;

fn one_cascade() -> ShadowSettings3D {
    ShadowSettings3D {
        cascades: 1,
        max_distance: 30.0,
        ..ShadowSettings3D::default()
    }
}

/// The world x of pixel column `px` of the top-down shot, and z of row
/// `py`.
fn world_of(p: f32) -> f32 {
    -HALF + (p + 0.5) * (2.0 * HALF / SIZE as f32)
}

/// Where along `levels` (pixel centres at `world(i)`) brightness first
/// falls below `threshold` from `from`, and where it rises again: the
/// crossings, interpolated between pixels.
fn crossings(levels: &[i32], threshold: f32, world: impl Fn(usize) -> f32) -> (f32, f32) {
    let cross = |i: usize| {
        let (a, b) = (levels[i - 1] as f32, levels[i] as f32);
        let t = (threshold - a) / (b - a);
        world(i - 1) + (world(i) - world(i - 1)) * t
    };
    let fall = (1..levels.len())
        .find(|&i| (levels[i] as f32) < threshold && (levels[i - 1] as f32) >= threshold)
        .expect("a shadow's edge");
    let rise = (fall + 1..levels.len())
        .find(|&i| (levels[i] as f32) >= threshold && (levels[i - 1] as f32) < threshold)
        .expect("its far edge");
    (cross(fall), cross(rise))
}

#[test]
fn a_cube_s_shadow_falls_where_its_geometry_says() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let cube = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a mesh");
    let white = white(&mut gpu.renderer);
    // A unit cube 3 m up; the sun half a metre across for every metre
    // down, along −X. Its shadow: x from −0.5 − 0.5·3.5 to 0.5 − 0.5·2.5,
    // z from −0.5 to 0.5.
    let direction = Vec3::new(-0.5, -1.0, 0.0).normalize();
    let view = top_down(CENTER_X, 0.0, 10.0, HALF);
    let lighting = sun(direction, &view, Some(one_cascade()), 1024);
    let texel = lighting.shadow.as_ref().expect("fitted").cascades[0].texel;
    let bodies = [
        Body {
            mesh: &plane,
            material: &white,
            instances: vec![ground(Vec3::ZERO, 20.0)],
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
    ];
    let pixels = shot(&mut gpu, SIZE, view, lighting, &bodies);
    save("shadow3d_cube", SIZE, SIZE, &pixels);
    let at = |x: usize, y: usize| level(pixels[y * SIZE as usize + x]);
    let column = |x: f32| ((x - CENTER_X + HALF) / (2.0 * HALF) * SIZE as f32) as usize;
    let row = |z: f32| ((z + HALF) / (2.0 * HALF) * SIZE as f32) as usize;
    let lit = at(column(-3.3), row(0.0));
    let dark = at(column(-1.5), row(0.0));
    assert!(lit - dark > 30, "lit {lit}, shadowed {dark}");
    let threshold = (lit + dark) as f32 * 0.5;
    // Across, at z = 0, short of the cube's own top at x = −0.5.
    let y = row(0.0);
    let levels: Vec<i32> = (0..column(-0.55)).map(|x| at(x, y)).collect();
    let (left, right) = crossings(&levels, threshold, |i| CENTER_X + world_of(i as f32));
    // Along, at x = −1.5.
    let x = column(-1.5);
    let levels: Vec<i32> = (0..SIZE as usize).map(|y| at(x, y)).collect();
    let (near, far) = crossings(&levels, threshold, |i| world_of(i as f32));
    for (got, want) in [(left, -2.25), (right, -0.75), (near, -0.5), (far, 0.5)] {
        assert!(
            (got - want).abs() <= 2.0 * texel,
            "an edge at {got}, the geometry's at {want}: {} texels off",
            (got - want).abs() / texel
        );
    }
}

/// A camera 2 m up, 5 m back, looking at the origin.
fn looking_down() -> View3D {
    View3D::perspective(
        Affine3A::from_rotation_translation(
            Quat::from_rotation_x(-(2.0f32 / 5.0).atan()),
            Vec3::new(0.0, 2.0, 5.0),
        ),
        60f32.to_radians(),
        1.0,
        0.1,
        None,
    )
}

#[test]
fn a_plane_lit_at_80_degrees_does_not_shadow_itself() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let white = white(&mut gpu.renderer);
    // Toward the light 80° from the plane's normal.
    let angle = 80f32.to_radians();
    let direction = -Vec3::new(angle.sin(), angle.cos(), 0.0);
    let view = looking_down();
    let bodies = [Body {
        mesh: &plane,
        material: &white,
        instances: vec![ground(Vec3::ZERO, 60.0)],
        casts: true,
    }];
    let unshadowed = shot(
        &mut gpu,
        128,
        view,
        sun(direction, &view, None, 2048),
        &bodies,
    );
    let defaults = sun(direction, &view, Some(ShadowSettings3D::default()), 2048);
    let pixels = shot(&mut gpu, 128, view, defaults, &bodies);
    save("shadow3d_acne", 128, 128, &pixels);
    let (dark, drawn) = darker(&unshadowed, &pixels, 1);
    assert!(drawn > 5000, "{drawn} pixels of plane");
    assert!(
        (dark as f32) < drawn as f32 * 0.001,
        "{dark} of {drawn} plane pixels shadowed by the plane itself"
    );
    // Without bias it would be: the test can see acne.
    let unbiased = ShadowSettings3D {
        bias: 0.0,
        normal_bias: 0.0,
        ..ShadowSettings3D::default()
    };
    let acne = shot(
        &mut gpu,
        128,
        view,
        sun(direction, &view, Some(unbiased), 2048),
        &bodies,
    );
    let (dark, drawn) = darker(&unshadowed, &acne, 1);
    assert!(
        dark * 100 > drawn,
        "{dark} of {drawn} shadowed with no bias"
    );
}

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

/// A camera 3 m up looking 60° down along −Z, a sun low behind it, and a
/// box `back` metres back along the light from where it hangs over the
/// camera's shoulder: its shadow falls in view, the box does not.
fn behind(gpu: &mut Gpu, back: f32) -> (usize, usize) {
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let cube = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a mesh");
    let white = white(&mut gpu.renderer);
    let view = View3D::perspective(
        Affine3A::from_rotation_translation(
            Quat::from_rotation_x(-60f32.to_radians()),
            Vec3::new(0.0, 3.0, 0.0),
        ),
        60f32.to_radians(),
        1.0,
        0.1,
        None,
    );
    let direction = Vec3::new(0.0, -1.0, -1.0).normalize();
    let at = Vec3::new(0.0, 4.5, 4.0) - direction * back;
    let box_ = instance(at, Quat::IDENTITY, 1.5, WHITE);
    let bodies = [
        Body {
            mesh: &plane,
            material: &white,
            instances: vec![ground(Vec3::ZERO, 40.0)],
            casts: true,
        },
        Body {
            mesh: &cube,
            material: &white,
            instances: vec![box_],
            casts: true,
        },
    ];
    let lighting = sun(direction, &view, Some(ShadowSettings3D::default()), 1024);
    let near_face = lighting.shadow.as_ref().expect("fitted").cascades[0].max.z;
    let pixels = shot(gpu, 128, view, lighting, &bodies);
    save(&format!("shadow3d_behind_{back}"), 128, 128, &pixels);
    let light_space = |p: Vec3| {
        let view =
            voltra_render::glam::camera::rh::view::look_to_mat4(Vec3::ZERO, direction, Vec3::Y);
        view.transform_point3(p).z
    };
    if back > 10.0 {
        assert!(
            light_space(at) - 1.5 > near_face,
            "the box is in front of the first cascade: flattened onto it"
        );
    }
    let ground_only = [Body {
        mesh: &plane,
        material: &white,
        instances: vec![ground(Vec3::ZERO, 40.0)],
        casts: true,
    }];
    let reference = shot(
        gpu,
        128,
        view,
        sun(direction, &view, Some(ShadowSettings3D::default()), 1024),
        &ground_only,
    );
    // Nothing of the box itself is seen: every pixel is the ground's or
    // darker.
    let brighter = reference
        .iter()
        .zip(&pixels)
        .filter(|(r, p)| level(**p) > level(**r) + 1)
        .count();
    assert_eq!(brighter, 0, "the box is out of view");
    darker(&reference, &pixels, 8)
}

#[test]
fn a_caster_behind_the_camera_still_shadows_even_far_toward_the_light() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let (close, drawn) = behind(&mut gpu, 0.0);
    assert!(
        close > drawn / 50,
        "{close} of {drawn} pixels in its shadow"
    );
    // 40 m back toward the sun, in front of the cascade's box: flattened
    // onto its near face, the same shadow.
    let (far, _) = behind(&mut gpu, 40.0);
    assert!(
        (far as f32 - close as f32).abs() <= close as f32 * 0.05,
        "{far} pixels against {close}"
    );
}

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
    white: &voltra_render::render3d::SurfaceMaterial3D,
    cut: &voltra_render::render3d::SurfaceMaterial3D,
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

#[test]
fn the_map_follows_the_resolution_and_is_let_go_once_unused() {
    let Some(mut gpu) = gpu() else {
        eprintln!("skipped: no adapter");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let white = white(&mut gpu.renderer);
    let bodies = [Body {
        mesh: &plane,
        material: &white,
        instances: vec![ground(Vec3::ZERO, 20.0)],
        casts: true,
    }];
    let view = looking_down();
    let direction = Vec3::new(-0.3, -1.0, -0.2).normalize();
    let settings = ShadowSettings3D {
        cascades: 4,
        ..ShadowSettings3D::default()
    };
    assert!(
        gpu.renderer.shadow_map_3d().is_none(),
        "none before a shadow"
    );
    shot(
        &mut gpu,
        16,
        view,
        sun(direction, &view, Some(settings), 512),
        &bodies,
    );
    let map = gpu.renderer.shadow_map_3d().expect("drawn");
    assert_eq!((map.resolution(), map.layers()), (512, 4));
    let one = ShadowSettings3D {
        cascades: 1,
        ..settings
    };
    shot(
        &mut gpu,
        16,
        view,
        sun(direction, &view, Some(one), 256),
        &bodies,
    );
    let map = gpu.renderer.shadow_map_3d().expect("drawn");
    assert_eq!(
        (map.resolution(), map.layers()),
        (256, 2),
        "two layers for one"
    );
    for _ in 1..voltra_render::render3d::KEEP_IDLE_SHOTS {
        shot(
            &mut gpu,
            16,
            view,
            sun(direction, &view, None, 256),
            &bodies,
        );
    }
    assert!(gpu.renderer.shadow_map_3d().is_some(), "kept a while");
    shot(
        &mut gpu,
        16,
        view,
        sun(direction, &view, None, 256),
        &bodies,
    );
    assert!(gpu.renderer.shadow_map_3d().is_none(), "let go");
    // And drawn again from nothing, the frame bound to the new map.
    let pixels = shot(
        &mut gpu,
        16,
        view,
        sun(direction, &view, Some(one), 256),
        &bodies,
    );
    assert!(pixels.iter().any(|p| level(*p) > 0));
    let limit = gpu.device.limits().max_texture_dimension_2d;
    assert_eq!(gpu.renderer.shadow_resolution(1 << 20), limit);
    // Cascades fitted past the limit anyway draw no shadow — and the map
    // of the shot before is not read through them.
    let cube = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a mesh");
    let with_box = [
        Body {
            mesh: &plane,
            material: &white,
            instances: vec![ground(Vec3::ZERO, 20.0)],
            casts: true,
        },
        Body {
            mesh: &cube,
            material: &white,
            instances: vec![instance(
                Vec3::new(0.0, 1.0, 0.0),
                Quat::IDENTITY,
                1.0,
                WHITE,
            )],
            casts: true,
        },
    ];
    let top = top_down(CENTER_X, 0.0, 10.0, HALF);
    let plain = shot(
        &mut gpu,
        64,
        top,
        sun(direction, &top, None, 256),
        &with_box,
    );
    let shadowed = shot(
        &mut gpu,
        64,
        top,
        sun(direction, &top, Some(one), 256),
        &with_box,
    );
    assert!(darker(&plain, &shadowed, 8).0 > 20, "a shadow first");
    let oversized = shot(
        &mut gpu,
        64,
        top,
        sun(direction, &top, Some(one), limit * 2),
        &with_box,
    );
    assert_eq!(darker(&plain, &oversized, 1).0, 0, "none past the limit");
}
