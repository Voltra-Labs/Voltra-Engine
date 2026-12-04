//! A 3D shot's exposure in pixels and EV: a manual EV100 scales the light
//! by `2^(15 − EV100)`; an automatic one meters the picture on the GPU,
//! walks towards it at its speed, holds on a still frame, starts over on
//! a reset, a new eye or a cut, leaves black out, and is not poisoned by
//! NaN light.

mod common;

use common::*;
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{
    Exposure3D, Lighting3D, Look3D, Mesh3D, MeshDraw3D, Scene3D, ShadowCasters3D, Tonemap, View3D,
    Winding,
};
use fanalor_render::{read_rgba8, wgpu, Filter, Layer, RenderTarget};

const SIZE: u32 = 32;

/// Linear to the 8-bit sRGB a picture stores.
fn encode(linear: f32) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// The middle pixel of a frame filled, across its `covered` share of its
/// width from the left, with flat light `light` (no tone curve), the rest
/// cleared to `clear`, drawn by `eye` through `exposure`.
fn frame(
    gpu: &mut Gpu,
    light: f32,
    covered: f32,
    clear: wgpu::Color,
    exposure: Exposure3D,
    eye: u64,
) -> [u8; 4] {
    let square = Mesh3D::new(&gpu.device, "square", &square(0.5)).expect("a square");
    let view = View3D::orthographic(Affine3A::IDENTITY, 0.5, 1.0, 0.1, 10.0);
    let instances = [scaled(
        Vec3::new(-0.5 + covered * 0.5, 0.0, -5.0),
        Quat::IDENTITY,
        Vec3::new(covered, 1.0, 1.0),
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
    let target = RenderTarget::new(&gpu.device, "exposure", format, SIZE, SIZE, Filter::Linear);
    let scene = Scene3D {
        view,
        instances: &instances,
        draws: &draws,
        clear,
        lighting: Lighting3D::DARK,
        time: 0.0,
        casters: ShadowCasters3D::NONE,
        environment: None,
        overlay: fanalor_render::render3d::Overlay3D::NONE,
    };
    let look = Look3D {
        tonemap: Tonemap::None,
        exposure,
        eye,
        ..Look3D::NEUTRAL
    };
    gpu.renderer
        .render_3d_into(&target, &scene, &look, Layer::EMPTY);
    let pixels = read_rgba8(&gpu.device, &gpu.queue, target.texture(), SIZE, SIZE);
    let at = ((SIZE / 2 * SIZE + SIZE / 4) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// Frames of `seconds` each, every one a new frame of the renderer.
fn run(gpu: &mut Gpu, frames: u32, seconds: f32, light: f32, exposure: Exposure3D) -> [u8; 4] {
    let mut last = [0; 4];
    for _ in 0..frames {
        gpu.renderer.begin_frame();
        gpu.renderer.set_exposure_seconds(seconds);
        last = frame(gpu, light, 1.0, CLEAR, exposure, 1);
    }
    last
}

/// What a uniform frame of `light` meters at.
fn metered(light: f32) -> f32 {
    Exposure3D::metered_ev100(light.log2())
}

const AUTO: Exposure3D = Exposure3D::Auto {
    min_ev100: -2.0,
    max_ev100: 22.0,
    compensation: 0.0,
    speed_up: 3.0,
    speed_down: 1.0,
};

#[test]
fn a_manual_ev100_scales_light_by_two_to_fifteen_minus_it() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let at =
        |gpu: &mut Gpu, ev100: f32| frame(gpu, 0.5, 1.0, CLEAR, Exposure3D::Manual { ev100 }, 0)[0];
    let simple = frame(&mut gpu, 0.5, 1.0, CLEAR, Exposure3D::SIMPLE, 0)[0];
    assert_eq!(
        at(&mut gpu, 15.0),
        simple,
        "EV100 15 is the light as stored"
    );
    assert!((i32::from(simple) - i32::from(encode(0.5))).abs() <= 1);
    for (ev100, want) in [(16.0, 0.25), (14.0, 1.0), (17.0, 0.125)] {
        let got = at(&mut gpu, ev100);
        assert!(
            (i32::from(got) - i32::from(encode(want))).abs() <= 1,
            "EV100 {ev100}: {got}, want {}",
            encode(want)
        );
    }
}

#[test]
fn auto_exposure_converges_from_dark_to_bright_at_its_speed_and_holds() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let (dark, bright) = (0.01, 1.0);
    // The first frame starts at what it meters.
    run(&mut gpu, 1, 1.0 / 30.0, dark, AUTO);
    let start = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((start - metered(dark)).abs() < 0.1, "{start}");
    // Bright for one second: up 3 EV of the 6.64 between them.
    run(&mut gpu, 30, 1.0 / 30.0, bright, AUTO);
    let after_one = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!(
        (after_one - (metered(dark) + 3.0)).abs() < 0.1,
        "after a second {after_one}, want {}",
        metered(dark) + 3.0
    );
    // Another 1.5 s takes it the rest of the way (6.64 EV at 3 EV/s is 2.2 s).
    run(&mut gpu, 45, 1.0 / 30.0, bright, AUTO);
    let settled = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((settled - metered(bright)).abs() < 0.1, "{settled}");
    // A still frame holds: two seconds more move it under 0.01 EV.
    let pixel = run(&mut gpu, 60, 1.0 / 30.0, bright, AUTO);
    let held = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((held - settled).abs() < 0.01, "{settled} → {held}");
    // Exposed at the metered EV, the frame's light is 2^(15 − EV100).
    let want = encode(bright * Exposure3D::scale(metered(bright)));
    assert!(
        (i32::from(pixel[0]) - i32::from(want)).abs() <= 2,
        "{pixel:?}, want {want}"
    );
    // Back to dark, falling at 1 EV/s: two seconds, two EV down.
    run(&mut gpu, 60, 1.0 / 30.0, dark, AUTO);
    let falling = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((falling - (held - 2.0)).abs() < 0.1, "{falling}");
}

/// One frame of the renderer, `seconds` long, drawn by `eye` alone.
fn step(gpu: &mut Gpu, light: f32, exposure: Exposure3D, eye: u64) -> [u8; 4] {
    gpu.renderer.begin_frame();
    gpu.renderer.set_exposure_seconds(1.0 / 30.0);
    frame(gpu, light, 1.0, CLEAR, exposure, eye)
}

#[test]
fn a_reset_or_a_new_eye_starts_at_what_it_meters() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    run(&mut gpu, 3, 1.0 / 30.0, 0.01, AUTO);
    gpu.renderer.reset_exposure();
    run(&mut gpu, 1, 1.0 / 30.0, 1.0, AUTO);
    let reset = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((reset - metered(1.0)).abs() < 0.1, "{reset}");
    // A camera cut: eye 2 draws for the first time, at its own metering.
    step(&mut gpu, 0.05, AUTO, 2);
    let cut = gpu.renderer.read_exposure_now(2).expect("adapted");
    assert!((cut - metered(0.05)).abs() < 0.1, "{cut}");
}

#[test]
fn an_eye_cut_away_from_for_a_frame_starts_over() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    // Eye 1 dark on frames 1–3, kept (it adapted the frame before)…
    for _ in 0..3 {
        step(&mut gpu, 0.01, AUTO, 1);
    }
    let dark = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((dark - metered(0.01)).abs() < 0.1, "{dark}");
    // …frame 4 drawn by eye 2 alone: eye 1 is cut away from, not yet let go.
    step(&mut gpu, 0.01, AUTO, 2);
    assert!(gpu.renderer.read_exposure_now(1).is_some(), "kept a frame");
    // Frame 5, eye 1 again and bright: it starts at the bright metering,
    // not one 0.1 EV step (3 EV/s · 1/30 s) up from the dark.
    step(&mut gpu, 1.0, AUTO, 1);
    let back = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!(
        (back - metered(1.0)).abs() < 0.1,
        "{back}: want {}, not {}",
        metered(1.0),
        dark + 0.1
    );
    // Drawn on consecutive frames it walks instead: down 1/30 EV.
    step(&mut gpu, 0.01, AUTO, 1);
    let walked = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((walked - (back - 1.0 / 30.0)).abs() < 0.01, "{walked}");
}

#[test]
fn a_manual_exposure_keeps_no_adaptation() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    step(&mut gpu, 0.5, Exposure3D::Manual { ev100: 12.0 }, 3);
    assert!(gpu.renderer.read_exposure_now(3).is_none());
    // An eye that was automatic and turns manual adapts no more: let go
    // two frames on.
    step(&mut gpu, 0.5, AUTO, 4);
    assert!(gpu.renderer.read_exposure_now(4).is_some());
    for _ in 0..3 {
        step(&mut gpu, 0.5, Exposure3D::SIMPLE, 4);
    }
    assert!(gpu.renderer.read_exposure_now(4).is_none());
}

#[test]
fn black_is_left_out_of_the_meter() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let black = wgpu::Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    // Half the frame lit at 0.5, half cleared black: meters as the lit
    // half alone (counted, black at 2⁻²⁰ would aim 9.8 EV lower).
    gpu.renderer.begin_frame();
    gpu.renderer.set_exposure_seconds(1.0 / 30.0);
    frame(&mut gpu, 0.5, 0.5, black, AUTO, 1);
    let ev = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!(
        (ev - metered(0.5)).abs() < 0.15,
        "metered over the lit half: {ev}, want {}",
        metered(0.5)
    );
    // An all-black frame aims at the darkest exposure, from a reset at once.
    gpu.renderer.reset_exposure();
    gpu.renderer.begin_frame();
    frame(&mut gpu, 0.0, 0.001, black, AUTO, 1);
    let night = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((night - (-2.0)).abs() < 0.01, "{night}");
}

#[test]
fn nan_light_cannot_poison_the_adaptation() {
    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let nan = wgpu::Color {
        r: f64::NAN,
        g: f64::NAN,
        b: f64::NAN,
        a: 1.0,
    };
    // Half the frame lit at 0.5, the other half cleared to NaN.
    let mut pixel = [0; 4];
    for _ in 0..10 {
        gpu.renderer.begin_frame();
        gpu.renderer.set_exposure_seconds(1.0 / 30.0);
        pixel = frame(&mut gpu, 0.5, 0.5, nan, AUTO, 1);
    }
    let ev = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!(ev.is_finite(), "{ev}");
    assert!(
        (ev - metered(0.5)).abs() < 0.15,
        "metered over the finite half: {ev}, want {}",
        metered(0.5)
    );
    let want = encode(0.5 * Exposure3D::scale(ev));
    assert!(
        (i32::from(pixel[0]) - i32::from(want)).abs() <= 2,
        "{pixel:?}, want {want}"
    );
    // An all-NaN frame meters nothing and keeps the exposure there was.
    for _ in 0..5 {
        gpu.renderer.begin_frame();
        gpu.renderer.set_exposure_seconds(1.0 / 30.0);
        frame(&mut gpu, 0.5, 0.001, nan, AUTO, 1);
    }
    let kept = gpu.renderer.read_exposure_now(1).expect("adapted");
    assert!((kept - ev).abs() < 0.01, "{ev} → {kept}");
}
