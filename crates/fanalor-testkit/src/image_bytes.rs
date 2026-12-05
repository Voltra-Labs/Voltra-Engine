//! Images encoded in memory, for a fixture that embeds one.

/// The bytes of a PNG of `width` x `height` in one flat colour.
pub fn png_bytes(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    use image::ImageEncoder;

    let pixels: Vec<u8> = (0..width * height).flat_map(|_| rgba).collect();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
        .expect("encoding the test PNG");
    out
}

/// The bytes of a JPEG of `width` x `height` in one flat colour, at the
/// highest quality.
pub fn jpeg_bytes(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    use image::ImageEncoder;

    let pixels: Vec<u8> = (0..width * height).flat_map(|_| rgb).collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 100)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgb8)
        .expect("encoding the test JPEG");
    out
}
