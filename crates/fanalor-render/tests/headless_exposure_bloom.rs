//! Bloom under an exposure: its threshold is in light as exposed, so a
//! light an automatic exposure brings under the threshold does not glow,
//! and one it brings over does — read from the adapted exposure on the
//! GPU, as a fixed exposure's is moved on the CPU.

mod common;

use common::*;
use fanalor_render::bloom::BloomSettings;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::post::PostSettings;
use fanalor_render::render3d::{
    Exposure3D, Lighting3D, Look3D, Mesh3D, MeshDraw3D, Scene3D, ShadowCasters3D, Tonemap, View3D,
    Winding,
};
use fanalor_render::{read_rgba8, wgpu, Filter, Layer, RenderTarget};

const SIZE: u32 = 64;

/// The red channel just right of a frame's left half lit with flat light
/// `light`, the right half black, through `exposure` with bloom past
/// 0.8 — the glow spilling over the edge, or 0.
fn spill(gpu: &mut Gpu, light: f32, exposure: Exposure3D) -> u8 {
    gpu.renderer.begin_frame();
    gpu.renderer.set_exposure_seconds(1.0 / 30.0);
    let square = Mesh3D::new(&gpu.device, "square", &square(0.5)).expect("a square");
    let view = View3D::orthographic(Affine3A::IDENTITY, 0.5, 1.0, 0.1, 10.0);
    let instances = [scaled(
        Vec3::new(-0.25, 0.0, -5.0),
        Quat::IDENTITY,
        Vec3::new(0.5, 1.0, 1.0),
        [light, light, light, 1.0],
    )];
    let unlit = unlit(&mut gpu.renderer);
    let draws = [MeshDraw3D {
        mesh: &square,
        material: &unlit,
        instances: 0..1,
        winding: Winding::CounterClockwise,
    }];
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "bloom", format, SIZE, SIZE, Filter::Linear);
    let scene = Scene3D {
        view,
        instances: &instances,
        draws: &draws,
        clear: wgpu::Color::BLACK,
        lighting: Lighting3D::DARK,
        time: 0.0,
        casters: ShadowCasters3D::NONE,
        environment: None,
        overlay: fanalor_render::render3d::Overlay3D::NONE,
    };
    let look = Look3D {
        tonemap: Tonemap::None,
        exposure,
        eye: 1,
        post: PostSettings {
            bloom: BloomSettings {
                intensity: 1.0,
                threshold: 0.8,
                softness: 0.0,
                radius: 1.0,
            },
            ..PostSettings::NEUTRAL
        },
    };
    gpu.renderer
        .render_3d_into(&target, &scene, &look, Layer::EMPTY);
    let pixels = read_rgba8(&gpu.device, &gpu.queue, target.texture(), SIZE, SIZE);
    // Three texels into the black half, mid-height.
    pixels[((SIZE / 2 * SIZE + SIZE / 2 + 3) * 4) as usize]
}

fn auto(compensation: f32) -> Exposure3D {
    Exposure3D::Auto {
        min_ev100: -2.0,
        max_ev100: 30.0,
        compensation,
        speed_up: 3.0,
        speed_down: 1.0,
    }
}

#[test]
fn the_threshold_follows_the_adapted_exposure() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Stored 1.0 is past 0.8: at EV100 15 it glows.
    assert!(
        spill(&mut gpu, 1.0, Exposure3D::SIMPLE) > 0,
        "glows as stored"
    );
    // Two EV down, exposed 0.25: under the threshold, no glow.
    assert_eq!(spill(&mut gpu, 1.0, Exposure3D::Manual { ev100: 17.0 }), 0);
    // Adapted, the lit half shows at 0.104 (black left out of the meter):
    // under 0.8, no glow — the stored 1.0 alone would glow.
    gpu.renderer.reset_exposure();
    assert_eq!(
        spill(&mut gpu, 1.0, auto(0.0)),
        0,
        "adapted under the threshold"
    );
    // Four EV of compensation, ×16: 1.67 exposed, past it again.
    gpu.renderer.reset_exposure();
    assert!(
        spill(&mut gpu, 1.0, auto(4.0)) > 0,
        "adapted over the threshold"
    );
}
