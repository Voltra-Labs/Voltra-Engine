# `image` 0.25 notes

| Thing | 0.25.10 |
| --- | --- |
| `HdrDecoder::new` reads the header only (stage 141) | `with_strictness` reads the signature, the attribute lines and the dimensions line, then returns (`codecs/hdr/decoder.rs`): `dimensions()` is known before a pixel is decoded, so a too-large file is refused there. `read_image(self, buf: &mut [u8])` asserts `buf.len() == total_bytes()` and writes `Rgb32F` texels in native byte order (`bytemuck::cast_slice` of `[f32; 3]`), so it can write straight into a `Vec<[f32; 3]>` through `bytemuck::cast_slice_mut` |
