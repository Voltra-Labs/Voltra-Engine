//! A texture the device cannot hold is refused with its size, never handed
//! to wgpu: an empty image, or a side over `max_texture_dimension_2d`.

use fanalor_render::texture::{Filter, Texture, TextureError};
use fanalor_testkit::headless_device;

#[test]
fn an_empty_or_oversized_texture_is_refused_before_wgpu_sees_it() {
    let Some((device, queue)) = headless_device() else {
        return;
    };
    let max = device.limits().max_texture_dimension_2d;
    for (width, height) in [(0, 4), (4, 0), (max + 1, 1)] {
        // No pixel data is needed to be refused: the size is judged first.
        let e = Texture::from_rgba8(&device, &queue, "big", &[], width, height, Filter::Linear)
            .expect_err("refused");
        assert!(
            matches!(e, TextureError::Size { max: m, .. } if m == max),
            "{width}x{height}: {e}"
        );
    }
    Texture::from_rgba8(&device, &queue, "ok", &[0; 4], 1, 1, Filter::Linear).expect("1x1 fits");
}
