# `cpal` 0.18 and `symphonia` 0.6 API notes

Both differ from most training data and from every tutorial written against
`cpal` 0.15 or `symphonia` 0.5.

| Thing | 0.18 / 0.6 |
| --- | --- |
| `cpal::SampleRate` | a `u32` type alias, not a newtype — `sample_rate: 48_000`, not `SampleRate(48_000)` |
| `build_output_stream` | takes `config: StreamConfig` **by value**, plus a trailing `timeout: Option<Duration>` |
| Starting a stream | `stream.play()` is required on every backend; before 0.18 some started themselves |
| Error type | one `cpal::Error` with an `ErrorKind`, in place of the old per-operation error enums |
| Picking a format | `default_output_config()` may not be `F32`; filter `supported_output_configs()` by `sample_format()` and take `try_with_standard_sample_rate()` |
| `symphonia` probe | `get_probe().probe(&hint, mss, fmt_opts, meta_opts)` returns the `FormatReader` directly, not a `ProbedFormat` with a `.format` field |
| Track selection | `reader.default_track(TrackType::Audio)`, which falls back to the first track with a known codec |
| Decoder | `get_codecs().make_audio_decoder(params.audio()?, &AudioDecoderOptions)` — audio codec params are a variant of `CodecParameters` now |
| End of stream | `next_packet()` returns `Ok(None)`; it is not an `IoError` of kind `UnexpectedEof` any more |
| Samples out | `decoded.copy_to_vec_interleaved(&mut vec)` **resizes** its destination, so decode into a scratch `Vec` and extend from it |
| `AudioSpec` | not `Copy`; read `rate()` and `channels().count()` rather than storing the spec |
| Seeking | `reader.seek(SeekMode::Accurate, SeekTo::Timestamp { ts: Timestamp::new(i64), track_id })` lands at or *before* the target; call `decoder.reset()` after it. `Timestamp`/`Duration` are newtypes (`.get()`), not bare integers |
| Packet timing | `packet.pts` is the presentation time of the packet's first *valid* frame; decoders trim encoder delay and padding themselves (`trim_start`/`trim_end`). WAV and Vorbis use a time base of one over the rate, so `pts` is a frame index |
| Vorbis after a reset | with gapless on (the default) the first packet decodes to nothing, so seek a little early and drop frames by `pts` |
| In-memory source | `io::Cursor<T>` is a `MediaSource` for any `T: AsRef<[u8]> + Send + Sync`, so `Cursor<Arc<[u8]>>` streams shared bytes without a copy per reader |
| Web | Without the `wasm-bindgen` feature cpal on `wasm32-unknown-unknown` has only the null host (no device). With it, the WebAudio host makes an `AudioContext` per stream and schedules buffers on timers; `play()` is `ctx.resume()`, which a browser honours only during a user gesture. `audioworklet` needs atomics (threads) |
