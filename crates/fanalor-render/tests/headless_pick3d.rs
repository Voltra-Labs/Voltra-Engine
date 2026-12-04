//! The editor's ID pass on a headless device: a pick names the front of
//! two overlapping cubes and the point on its face, a masked quad is
//! picked only where it is opaque, and the selection outline borders the
//! selected mesh and nothing else — in the rest of the selection's
//! colour, and round a selected mesh hidden behind another.

mod common;

use common::*;
use fanalor_render::glam::{Quat, UVec2, Vec2, Vec3};
use fanalor_render::render3d::{
    unproject, AlphaMode, IdScene3D, Mesh3D, MeshDraw3D, Outline3D, PickPixels, PickWindow,
    StandardSurface, SurfaceLighting, SurfaceMaterial3D, SurfaceTextures, Winding, PICK_NONE,
};
use fanalor_render::{read_rgba8, Filter, RenderTarget};

const SIZE: u32 = 64;

/// The pick of `scene` at `pointer`, waited for: the test's only wait, a
/// frame's worth of polling in the editor.
fn pick(gpu: &mut Gpu, scene: &IdScene3D<'_>, pointer: Vec2) -> PickPixels {
    let window = PickWindow::new(pointer, UVec2::splat(SIZE)).expect("inside");
    assert!(gpu.renderer.pick_3d(scene, window, 11), "not busy");
    assert!(
        !gpu.renderer.pick_3d(scene, window, 12),
        "one pick in flight at a time"
    );
    for _ in 0..100 {
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the device answers");
        if let Some(answer) = gpu.renderer.picked_3d() {
            let pixels = answer.expect("the readback maps");
            assert_eq!(pixels.tag, 11);
            assert!(!gpu.renderer.pick_3d_busy());
            return pixels;
        }
    }
    panic!("the pick never came back");
}

fn draws<'a>(
    mesh: &'a Mesh3D,
    material: &'a SurfaceMaterial3D,
    runs: &[(u32, u32)],
) -> Vec<MeshDraw3D<'a>> {
    runs.iter()
        .map(|&(start, end)| MeshDraw3D {
            mesh,
            material,
            instances: start..end,
            winding: Winding::CounterClockwise,
        })
        .collect()
}

#[test]
fn a_pick_names_the_front_of_two_cubes_and_the_point_on_its_face() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a cube");
    let material = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, None);
    // A 1 m cube 3 m ahead (its face at z = −2.5) in front of a 4 m one
    // 8 m ahead; drawn back to front, so only depth can decide.
    let instances = [
        instance(Vec3::new(0.0, 0.0, -8.0), Quat::IDENTITY, 4.0, GREEN),
        instance(Vec3::new(0.0, 0.0, -3.0), Quat::IDENTITY, 1.0, RED),
    ];
    let ids = [7, 9];
    let draws = draws(&mesh, &material, &[(0, 2)]);
    let scene = IdScene3D {
        view,
        instances: &instances,
        ids: &ids,
        draws: &draws,
        time: 0.0,
    };
    let centre = pick(&mut gpu, &scene, Vec2::new(32.4, 32.6));
    let (pixel, texel) = centre.nearest().expect("drawn");
    assert_eq!(texel.id, 9, "the front cube");
    assert_eq!(pixel, Vec2::new(32.0, 32.0), "under the pointer");
    // The point under it: on the front face, within 1 cm.
    let ndc = centre.window.ndc_of(pixel);
    let point = unproject(view.view_projection(), ndc, texel.depth).expect("a point");
    let along = Vec3::new(ndc.x, ndc.y, 0.0);
    assert!((point.z + 2.5).abs() < 0.01, "on the face: {point:?}");
    let expected_x = along.x * 2.5 * (30f32).to_radians().tan();
    assert!(
        (point.x - expected_x).abs() < 0.01,
        "{point:?} vs x {expected_x}"
    );

    // Near the corner the front cube does not reach: the back one.
    let side = pick(&mut gpu, &scene, Vec2::new(17.0, 17.0));
    assert_eq!(side.nearest().expect("drawn").1.id, 7);
    // Past both, on the clear: nothing in the whole window.
    let empty_draws: Vec<MeshDraw3D<'_>> = Vec::new();
    let empty = IdScene3D {
        view,
        instances: &[],
        ids: &[],
        draws: &empty_draws,
        time: 0.0,
    };
    let nothing = pick(&mut gpu, &empty, Vec2::new(5.0, 5.0));
    assert!(nothing.texels.iter().all(|t| t.id == PICK_NONE));
    assert_eq!(nothing.nearest(), None);
}

#[test]
fn a_masked_quad_is_picked_only_where_it_is_opaque() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let plane = Mesh3D::new(&gpu.device, "plane", &square(1.0)).expect("a mesh");
    let cube_mesh = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a cube");
    // Its own `surface()` keeps the left half of u (x < 0 in the world).
    let half = "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.alpha = select(0.0, 1.0, in.uv.x < 0.5);\n    return s;\n}\n";
    let shading = common::custom::shading(half, &[], &[], SurfaceLighting::Unlit);
    let cut = gpu.renderer.custom_surface_material(
        &StandardSurface {
            alpha: AlphaMode::Mask(0.5),
            ..StandardSurface::DEFAULT
        },
        &SurfaceTextures::NONE,
        Some(&shading),
    );
    let white = unlit(&mut gpu.renderer);
    // A 2 m quad 3 m ahead over a 6 m cube 9 m ahead.
    let instances = [
        instance(Vec3::new(0.0, 0.0, -3.0), Quat::IDENTITY, 1.0, RED),
        instance(Vec3::new(0.0, 0.0, -9.0), Quat::IDENTITY, 6.0, GREEN),
    ];
    let ids = [1, 2];
    let draws = vec![
        MeshDraw3D {
            mesh: &plane,
            material: &cut,
            instances: 0..1,
            winding: Winding::CounterClockwise,
        },
        MeshDraw3D {
            mesh: &cube_mesh,
            material: &white,
            instances: 1..2,
            winding: Winding::CounterClockwise,
        },
    ];
    let scene = IdScene3D {
        view: looking_down_minus_z(60.0, None),
        instances: &instances,
        ids: &ids,
        draws: &draws,
        time: 0.0,
    };
    // The quad spans columns ~14–50; its left half is kept.
    let kept = pick(&mut gpu, &scene, Vec2::new(24.0, 32.0));
    assert_eq!(kept.nearest().expect("drawn").1.id, 1, "the opaque half");
    let cut_away = pick(&mut gpu, &scene, Vec2::new(40.0, 32.0));
    let (_, behind) = cut_away.nearest().expect("drawn");
    assert_eq!(behind.id, 2, "through the cut-out half, the cube behind");
}

/// `instances` of `mesh` drawn through `view` into `target`, read back.
fn picture(
    gpu: &mut Gpu,
    target: &RenderTarget,
    view: fanalor_render::render3d::View3D,
    draw_list: &[MeshDraw3D<'_>],
    instances: &[fanalor_render::render3d::Instance3D],
) -> Vec<u8> {
    let scene = fanalor_render::render3d::Scene3D {
        view,
        instances,
        draws: draw_list,
        clear: CLEAR,
        lighting: fanalor_render::render3d::Lighting3D::DARK,
        time: 0.0,
        casters: fanalor_render::render3d::ShadowCasters3D::NONE,
        environment: None,
        overlay: fanalor_render::render3d::Overlay3D::NONE,
    };
    gpu.renderer.render_3d_into(
        target,
        &scene,
        &fanalor_render::render3d::Look3D::NEUTRAL,
        fanalor_render::Layer::EMPTY,
    );
    read_rgba8(&gpu.device, &gpu.queue, target.texture(), SIZE, SIZE)
}

/// The colour at `(x, y)` of a `SIZE`² picture.
fn at(pixels: &[u8], x: i32, y: i32) -> [u8; 4] {
    let i = (y as usize * SIZE as usize + x as usize) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

/// Whether some pixel within `width` of `(x, y)` is one `is`.
fn near(pixels: &[u8], x: i32, y: i32, width: i32, is: fn([u8; 4]) -> bool) -> bool {
    (-width..=width).any(|dy| {
        (-width..=width).any(|dx| {
            let (nx, ny) = (x + dx, y + dy);
            (0..SIZE as i32).contains(&nx)
                && (0..SIZE as i32).contains(&ny)
                && is(at(pixels, nx, ny))
        })
    })
}

fn is_yellow(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] > 200 && p[2] < 40
}

fn is_blue(p: [u8; 4]) -> bool {
    p[2] > 200 && p[0] < 40 && p[1] < 40
}

#[test]
fn the_outline_of_the_rest_of_the_selection_shows_through_what_hides_it() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a cube");
    let material = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, None);
    // Red, selected but not the primary, 6 m ahead; green, unselected,
    // 3.5 m ahead and to the left, hiding the red cube's left part.
    let instances = [
        instance(Vec3::new(0.6, 0.0, -6.0), Quat::IDENTITY, 1.0, RED),
        instance(Vec3::new(-0.3, 0.0, -3.5), Quat::IDENTITY, 1.0, GREEN),
    ];
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "hidden", format, SIZE, SIZE, Filter::Linear);
    // The selected cube alone: its whole silhouette, hidden part included.
    let alone = picture(
        &mut gpu,
        &target,
        view,
        &draws(&mesh, &material, &[(0, 1)]),
        &instances[..1],
    );
    let plain = picture(
        &mut gpu,
        &target,
        view,
        &draws(&mesh, &material, &[(0, 2)]),
        &instances,
    );
    let hidden = (0..SIZE as i32)
        .flat_map(|y| (0..SIZE as i32).map(move |x| (x, y)))
        .filter(|&(x, y)| is_red(at(&alone, x, y)) && is_green(at(&plain, x, y)))
        .count();
    assert!(
        hidden > 10,
        "the green cube hides part of the red: {hidden}"
    );
    let width = 2;
    gpu.renderer.outline_3d(
        &target,
        &IdScene3D {
            view,
            instances: &instances[..1],
            ids: &[Outline3D::OTHER],
            draws: &draws(&mesh, &material, &[(0, 1)]),
            time: 0.0,
        },
        &Outline3D {
            primary: [0.0, 0.0, 1.0, 1.0],
            other: [1.0, 1.0, 0.0, 1.0],
            width: width as f32,
        },
    );
    let outlined = read_rgba8(&gpu.device, &gpu.queue, target.texture(), SIZE, SIZE);
    let (mut edge, mut over_green) = (0, 0);
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let after = at(&outlined, x, y);
            assert!(!is_blue(after), "({x}, {y}): no primary was selected");
            if !is_yellow(after) {
                assert_eq!(
                    at(&plain, x, y),
                    after,
                    "({x}, {y}) changed without being edge"
                );
                continue;
            }
            edge += 1;
            assert!(
                !is_red(at(&alone, x, y)),
                "({x}, {y}): the edge is outside the silhouette"
            );
            assert!(
                near(&alone, x, y, width, is_red),
                "({x}, {y}) borders no part of the selected cube"
            );
            if is_green(at(&plain, x, y)) {
                over_green += 1;
            }
        }
    }
    assert!(edge > 40, "the edge goes round the cube: {edge} pixels");
    assert!(
        over_green > 3,
        "the edge of the hidden part is drawn over the cube hiding it: {over_green}"
    );
}

#[test]
fn the_outline_borders_the_selected_mesh_only() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let mesh = Mesh3D::new(&gpu.device, "cube", &cube()).expect("a cube");
    let material = unlit(&mut gpu.renderer);
    let view = looking_down_minus_z(60.0, None);
    // Red on the left, selected; green on the right, not.
    let instances = [
        instance(Vec3::new(-1.0, 0.0, -4.0), Quat::IDENTITY, 1.0, RED),
        instance(Vec3::new(1.2, 0.0, -4.0), Quat::IDENTITY, 1.0, GREEN),
    ];
    let draw_list = draws(&mesh, &material, &[(0, 2)]);
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "outlined", format, SIZE, SIZE, Filter::Linear);
    let scene = fanalor_render::render3d::Scene3D {
        view,
        instances: &instances,
        draws: &draw_list,
        clear: CLEAR,
        lighting: fanalor_render::render3d::Lighting3D::DARK,
        time: 0.0,
        casters: fanalor_render::render3d::ShadowCasters3D::NONE,
        environment: None,
        overlay: fanalor_render::render3d::Overlay3D::NONE,
    };
    gpu.renderer.render_3d_into(
        &target,
        &scene,
        &fanalor_render::render3d::Look3D::NEUTRAL,
        fanalor_render::Layer::EMPTY,
    );
    let plain = read_rgba8(&gpu.device, &gpu.queue, target.texture(), SIZE, SIZE);
    // The outline's own scene: the selected instance alone.
    let selected = [instances[0]];
    let ids = [Outline3D::PRIMARY];
    let selected_draws = draws(&mesh, &material, &[(0, 1)]);
    let width = 2;
    gpu.renderer.outline_3d(
        &target,
        &IdScene3D {
            view,
            instances: &selected,
            ids: &ids,
            draws: &selected_draws,
            time: 0.0,
        },
        &Outline3D {
            primary: [0.0, 0.0, 1.0, 1.0],
            other: [1.0, 1.0, 0.0, 1.0],
            width: width as f32,
        },
    );
    let outlined = read_rgba8(&gpu.device, &gpu.queue, target.texture(), SIZE, SIZE);
    let at = |pixels: &[u8], x: i32, y: i32| -> [u8; 4] {
        let i = (y as usize * SIZE as usize + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    let blue = |p: [u8; 4]| p[2] > 200 && p[0] < 40 && p[1] < 40;
    let mut edge = 0;
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let before = at(&plain, x, y);
            let after = at(&outlined, x, y);
            if !blue(after) {
                // Not outlined: untouched.
                assert_eq!(before, after, "({x}, {y}) changed without being edge");
                continue;
            }
            edge += 1;
            assert!(!is_red(before), "({x}, {y}): the edge is outside the mesh");
            // A red pixel within the width: the edge borders the selected
            // mesh, and never only the green one.
            let near_red = (-width..=width).any(|dy: i32| {
                (-width..=width).any(|dx: i32| {
                    let (nx, ny) = (x + dx, y + dy);
                    (0..SIZE as i32).contains(&nx)
                        && (0..SIZE as i32).contains(&ny)
                        && is_red(at(&plain, nx, ny))
                })
            });
            assert!(near_red, "({x}, {y}) is edge but borders no selected pixel");
        }
    }
    assert!(edge > 40, "the edge goes round the cube: {edge} pixels");
    // Round the green cube, nothing: no blue next to any green pixel that
    // is far from red.
    let greens = (0..SIZE as i32)
        .flat_map(|y| (0..SIZE as i32).map(move |x| (x, y)))
        .filter(|&(x, y)| is_green(at(&plain, x, y)))
        .count();
    assert!(greens > 50, "the unselected cube is drawn");
}
