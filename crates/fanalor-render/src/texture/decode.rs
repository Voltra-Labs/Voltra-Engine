//! Decoding a PNG or a JPEG, apart from uploading it: no device needed,
//! so any thread can do it.

use super::TextureError;

/// A PNG's pixels, decoded and not yet uploaded: what can be made on any
/// thread, since it needs no device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    /// Pixels as RGBA8, row by row from the top-left.
    pub rgba: Vec<u8>,
    /// Width, in pixels.
    pub width: u32,
    /// Height, in pixels.
    pub height: u32,
}

/// Decodes a PNG to RGBA8. Pure CPU work — the inflate is most of a
/// texture's load — so callers may run it off the thread that uploads.
pub fn decode_png(bytes: &[u8]) -> Result<DecodedImage, TextureError> {
    decode_as(bytes, image::ImageFormat::Png)
}

/// Decodes a PNG or a JPEG — told apart by their first bytes, not a file
/// name — to RGBA8. Anything else is read as a PNG, and fails as one.
/// The two formats a glTF image may be, and what a texture may be.
pub fn decode_image(bytes: &[u8]) -> Result<DecodedImage, TextureError> {
    let format = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Jpeg) => image::ImageFormat::Jpeg,
        _ => image::ImageFormat::Png,
    };
    decode_as(bytes, format)
}

fn decode_as(bytes: &[u8], format: image::ImageFormat) -> Result<DecodedImage, TextureError> {
    let image = image::load_from_memory_with_format(bytes, format).map_err(TextureError::Decode)?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(DecodedImage {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use image::ImageEncoder;

    use super::*;

    #[test]
    fn a_png_and_a_jpeg_are_told_apart_by_their_bytes() {
        let rgb = [200u8, 100, 50];
        let pixels: Vec<u8> = (0..16).flat_map(|_| rgb).collect();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 100)
            .write_image(&pixels, 4, 4, image::ExtendedColorType::Rgb8)
            .expect("encodes");
        let decoded = decode_image(&jpeg).expect("a JPEG");
        assert_eq!((decoded.width, decoded.height), (4, 4));
        for (got, want) in decoded.rgba[..3].iter().zip(rgb) {
            assert!(got.abs_diff(want) <= 3, "{got} vs {want}");
        }
        assert_eq!(decoded.rgba[3], 255);
        assert!(decode_png(&jpeg).is_err(), "decode_png stays PNG-only");

        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&pixels, 4, 4, image::ExtendedColorType::Rgb8)
            .expect("encodes");
        assert_eq!(
            &decode_image(&png).expect("a PNG").rgba[..4],
            &[200, 100, 50, 255]
        );
        assert!(decode_image(b"neither").is_err());
    }
}
