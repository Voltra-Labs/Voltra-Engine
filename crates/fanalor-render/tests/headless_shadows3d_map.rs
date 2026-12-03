//! The shadow map's life (stage 140): made at the project's resolution,
//! remade when it changes, let go once unused, and drawn at no size the
//! device cannot hold.

mod common;

use common::shadows::*;
use common::surface::WHITE;
use common::*;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::{Mesh3D, ShadowSettings3D};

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
    for _ in 1..fanalor_render::render3d::KEEP_IDLE_SHOTS {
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
