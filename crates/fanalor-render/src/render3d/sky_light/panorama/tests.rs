use std::borrow::Cow;

use glam::Vec3;

use super::*;

/// A Radiance file of `width` × `height` texels, each `color(x, y)`.
pub(crate) fn hdr_bytes(width: u32, height: u32, color: impl Fn(u32, u32) -> [f32; 3]) -> Vec<u8> {
    let texels: Vec<image::Rgb<f32>> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| image::Rgb(color(x, y)))
        .collect();
    let mut bytes = Vec::new();
    image::codecs::hdr::HdrEncoder::new(&mut bytes)
        .encode(&texels, width as usize, height as usize)
        .expect("encodes");
    bytes
}

#[test]
fn a_file_decodes_to_its_linear_radiance() {
    let bytes = hdr_bytes(8, 4, |x, _| {
        if x < 4 {
            [2.0, 0.5, 0.0]
        } else {
            [0.0, 0.0, 8.0]
        }
    });
    let panorama = Panorama::decode_hdr(&bytes).expect("decodes");
    assert_eq!((panorama.width(), panorama.height()), (8, 4));
    // RGBE keeps 8 bits a channel under a shared exponent: exact here.
    assert_eq!(panorama.texels()[0], [2.0, 0.5, 0.0]);
    assert_eq!(panorama.texels()[7], [0.0, 0.0, 8.0]);
    assert!(matches!(
        Panorama::decode_hdr(b"not a sky"),
        Err(PanoramaError::Decode(_))
    ));
}

#[test]
fn a_file_too_large_is_refused_from_its_header_with_the_reason() {
    // A header and no pixels: refused before decoding anything.
    for (width, height) in [(16384u32, 4096u32), (8192, 4097), (8193, 64)] {
        let header = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n");
        let e = Panorama::decode_hdr(header.as_bytes()).expect_err("too large");
        assert_eq!(e, PanoramaError::TooLarge { width, height });
        let said = e.to_string();
        assert!(said.contains(&format!("{width} × {height}")), "{said}");
        assert!(said.contains("8192 × 4096"), "{said}");
    }
    // The largest accepted gets as far as its (missing) pixels.
    let header = "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 4096 +X 8192\n";
    assert!(matches!(
        Panorama::decode_hdr(header.as_bytes()),
        Err(PanoramaError::Decode(_))
    ));
}

#[test]
fn a_4096_wide_file_on_a_2048_limit_is_downsampled_keeping_its_light() {
    // Left half 1, right half 3: halving keeps both, and the mean.
    let bytes = hdr_bytes(
        4096,
        2048,
        |x, _| if x < 2048 { [1.0; 3] } else { [3.0; 3] },
    );
    let panorama = Panorama::decode_hdr(&bytes).expect("decodes");
    assert_eq!(panorama.width(), 4096);
    let fitted = panorama.fit_within(2048);
    assert_eq!((fitted.width(), fitted.height()), (2048, 1024));
    assert_eq!(fitted.texels()[0], [1.0; 3]);
    assert_eq!(fitted.texels()[2047], [3.0; 3]);
    let mean: f32 = fitted.texels().iter().map(|t| t[0]).sum::<f32>() / (2048.0 * 1024.0);
    assert!((mean - 2.0).abs() < 1e-4, "{mean}");
    // One within the limit is left alone.
    let small = Panorama::uniform([1.0; 3], 64, 32).expect("a panorama");
    assert!(matches!(small.fit_within(2048), Cow::Borrowed(kept) if *kept == small));
    // An odd size halves to a texture mip's: max(1, n / 2).
    let odd = Panorama::uniform([1.0; 3], 5, 1)
        .expect("a panorama")
        .halved();
    assert_eq!((odd.width(), odd.height()), (2, 1));
    assert_eq!(odd.texels(), &[[1.0; 3]; 2]);
}

#[test]
fn an_odd_side_s_last_texel_is_folded_in_not_dropped() {
    // 5 × 3: columns 0..2 and 2..5, rows 0..3 (one texel high, three).
    let texels = (0..3)
        .flat_map(|y| (0..5).map(move |x| [(x + 10 * y) as f32; 3]))
        .collect();
    let panorama = Panorama::new(5, 3, texels).expect("a panorama");
    let halved = panorama.halved();
    assert_eq!((halved.width(), halved.height()), (2, 1));
    // Left: x 0..2 over rows 0..3 — mean of x 0.5, row 10.
    assert_eq!(halved.texels()[0], [10.5; 3]);
    // Right: x 2..5, the last column folded in — mean of x 3, row 10.
    assert_eq!(halved.texels()[1], [13.0; 3]);
    // One texel wide stays one, its column kept.
    let thin = Panorama::new(1, 2, vec![[1.0; 3], [3.0; 3]]).expect("a panorama");
    assert_eq!(thin.halved().texels(), &[[2.0; 3]]);
}

#[test]
fn a_web_build_refuses_past_twice_webgl2_s_limit_with_the_reason() {
    assert_eq!(Panorama::admit(4096, 2048, true), Ok(()));
    assert_eq!(Panorama::admit(8192, 4096, false), Ok(()));
    let e = Panorama::admit(8192, 4096, true).expect_err("too large for the web");
    assert_eq!(
        e,
        PanoramaError::TooLargeForWeb {
            width: 8192,
            height: 4096
        }
    );
    let said = e.to_string();
    assert!(
        said.contains("8192 × 4096") && said.contains("4096 a side") && said.contains("2048"),
        "{said}"
    );
    assert_eq!(Panorama::admit(0, 8, true), Err(PanoramaError::Empty));
}

#[test]
fn texels_are_made_finite_and_within_a_half_float() {
    let panorama = Panorama::new(
        2,
        1,
        vec![[f32::NAN, -1.0, 1.0e9], [0.5, f32::INFINITY, 2.0]],
    )
    .expect("a panorama");
    assert_eq!(panorama.texels()[0], [0.0, 0.0, Panorama::MAX_RADIANCE]);
    assert_eq!(panorama.texels()[1], [0.5, Panorama::MAX_RADIANCE, 2.0]);
    assert_eq!(Panorama::new(0, 4, Vec::new()), Err(PanoramaError::Empty));
    assert_eq!(
        Panorama::new(2, 2, vec![[0.0; 3]; 3]),
        Err(PanoramaError::Empty)
    );
}

#[test]
fn the_centre_looks_forward_and_directions_round_trip() {
    let near = |a: Vec3, b: Vec3| a.abs_diff_eq(b, 1e-6);
    assert!(near(Panorama::direction(0.5, 0.5), Vec3::NEG_Z));
    assert!(near(Panorama::direction(0.75, 0.5), Vec3::X));
    assert!(near(Panorama::direction(0.25, 0.5), Vec3::NEG_X));
    assert!(near(Panorama::direction(0.0, 0.5), Vec3::Z));
    assert!(near(Panorama::direction(0.3, 0.0), Vec3::Y));
    assert!(near(Panorama::direction(0.3, 1.0), Vec3::NEG_Y));
    for (u, v) in [(0.1f32, 0.2f32), (0.5, 0.5), (0.9, 0.7), (0.62, 0.05)] {
        let (back_u, back_v) = Panorama::uv(Panorama::direction(u, v));
        assert!(
            (back_u - u).abs() < 1e-5 && (back_v - v).abs() < 1e-5,
            "{u} {v}"
        );
    }
}

#[test]
fn a_gradient_becomes_the_panorama_of_its_colours() {
    let sky = SkyGradient {
        top: [0.0, 0.0, 1.0],
        horizon: [1.0, 1.0, 1.0],
        bottom: [1.0, 0.0, 0.0],
    };
    let panorama = Panorama::from_gradient(&sky, 64, 32);
    for direction in [
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::X,
        Vec3::new(0.3, 0.5, -0.8).normalize(),
    ] {
        // Within a texel's elevation of the gradient itself.
        let got = panorama.radiance(direction);
        let want = sky.color(direction);
        assert!(got.abs_diff_eq(want, 0.07), "{direction}: {got} {want}");
    }
}
