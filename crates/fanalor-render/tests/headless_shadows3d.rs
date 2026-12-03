//! Directional shadows, cascaded (stage 140): a cube's shadow where its
//! geometry puts it, no acne on a grazing plane, and casters out of view
//! still shadowing.

mod common;

use common::shadows::*;
use common::surface::{save, WHITE};
use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{Mesh3D, ShadowSettings3D, View3D};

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
            fanalor_render::glam::camera::rh::view::look_to_mat4(Vec3::ZERO, direction, Vec3::Y);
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
