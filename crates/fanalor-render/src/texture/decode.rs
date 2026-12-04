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

/// The longest side [`decode_png`] and [`decode_image`] decode: the
/// largest 2D texture desktop GPUs hold. A device that holds less refuses
/// the upload ([`Texture::from_decoded`](super::Texture::from_decoded));
/// [`decode_image_within`] takes the device's own limit instead.
pub const MAX_DECODE_SIDE: u32 = 16_384;

/// Decodes a PNG to RGBA8. Pure CPU work — the inflate is most of a
/// texture's load — so callers may run it off the thread that uploads.
/// Sides over [`MAX_DECODE_SIDE`] are refused before any pixel is made.
pub fn decode_png(bytes: &[u8]) -> Result<DecodedImage, TextureError> {
    decode_as(bytes, image::ImageFormat::Png, MAX_DECODE_SIDE)
}

/// Decodes a PNG or a JPEG — told apart by their first bytes, not a file
/// name — to RGBA8. Anything else is read as a PNG, and fails as one.
/// The two formats a glTF image may be, and what a texture may be. Sides
/// over [`MAX_DECODE_SIDE`] are refused before any pixel is made.
pub fn decode_image(bytes: &[u8]) -> Result<DecodedImage, TextureError> {
    decode_image_within(bytes, MAX_DECODE_SIDE)
}

/// [`decode_image`], refusing a side over `max_side` — the device's
/// `max_texture_dimension_2d`, for bytes that are untrusted — before any
/// pixel is allocated.
pub fn decode_image_within(bytes: &[u8], max_side: u32) -> Result<DecodedImage, TextureError> {
    let format = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Jpeg) => image::ImageFormat::Jpeg,
        _ => image::ImageFormat::Png,
    };
    decode_as(bytes, format, max_side)
}

/// Bytes per pixel of the widest layout a PNG or JPEG decodes to (16-bit
/// RGBA), which the decoder's own buffer may take.
const WIDEST_PIXEL: u64 = 8;

/// Reads the header's size first, refuses it, then decodes with `image`'s
/// limits set from that size: a few hundred bytes declaring 22000x22000
/// never become gigabytes. The decoder's buffer is capped at the widest
/// layout the size needs; the RGBA8 copy after it is `width * height * 4`.
fn decode_as(
    bytes: &[u8],
    format: image::ImageFormat,
    max_side: u32,
) -> Result<DecodedImage, TextureError> {
    let reader = || image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let (width, height) = reader().into_dimensions().map_err(TextureError::Decode)?;
    check_size(width, height, max_side)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    limits.max_alloc = Some(u64::from(width) * u64::from(height) * WIDEST_PIXEL);
    let mut decoding = reader();
    decoding.limits(limits);
    let image = decoding.decode().map_err(TextureError::Decode)?;
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(DecodedImage {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

/// Refuses an image with no pixels or a side over `max_side`.
pub(super) fn check_size(width: u32, height: u32, max_side: u32) -> Result<(), TextureError> {
    if width == 0 || height == 0 || width > max_side || height > max_side {
        return Err(TextureError::Size {
            width,
            height,
            max: max_side,
        });
    }
    Ok(())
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

    /// A PNG's header names its size: a small file declaring a huge one is
    /// refused from the header, before its pixels are allocated.
    fn png_declaring(width: u32, height: u32) -> Vec<u8> {
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&[0], 1, 1, image::ExtendedColorType::L8)
            .expect("encodes");
        // The IHDR chunk's width and height, and its CRC made again.
        png[16..20].copy_from_slice(&width.to_be_bytes());
        png[20..24].copy_from_slice(&height.to_be_bytes());
        let crc = crc32(&png[12..29]);
        png[29..33].copy_from_slice(&crc.to_be_bytes());
        png
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[test]
    fn a_huge_declared_size_is_refused_from_the_header() {
        let e = decode_image(&png_declaring(22_000, 22_000)).expect_err("too large");
        assert!(
            matches!(
                e,
                TextureError::Size {
                    width: 22_000,
                    height: 22_000,
                    max: MAX_DECODE_SIDE
                }
            ),
            "{e}"
        );
        let e = decode_image_within(&png_declaring(4_096, 1), 2_048).expect_err("over the device");
        assert!(matches!(e, TextureError::Size { max: 2_048, .. }), "{e}");
        // Within the sides, a cut file still fails as a decode, not a panic.
        assert!(matches!(
            decode_image(&png_declaring(9_000, 9_000)),
            Err(TextureError::Decode(_))
        ));
    }

    #[test]
    fn an_image_with_no_pixels_is_refused() {
        assert!(check_size(0, 16, 64).is_err());
        assert!(check_size(16, 0, 64).is_err());
        assert!(check_size(16, 16, 64).is_ok());
    }
}
