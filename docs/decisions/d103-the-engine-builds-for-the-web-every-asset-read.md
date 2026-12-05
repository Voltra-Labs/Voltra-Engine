# The engine builds for the web; every asset read goes through one funnel

The first web stage. `cargo clippy -p fanalor-player --target
wasm32-unknown-unknown` is clean and in CI; nothing native changed.

- **`fanalor_assets::fs`** is where asset bytes come from:
  `read`/`read_to_string` answer from a pack [`mount`]ed in memory when one
  covers the path (a path inside a pack's root that the pack lacks is
  missing, not looked for on disk), and from the disk otherwise — natively;
  the web has none. Textures, atlases, fonts, clips
  (`fanalor_audio::decode_bytes`), scenes, prefabs, RON stores, the input
  map, sorting layers and `build.ron` all read through it. A web build will
  fetch one pack before the game starts; a native test mounts one to test
  that path without a browser.
- **`MaybeSend` / `MaybeSync`** (`fanalor-jobs`): `Send`/`Sync` natively,
  nothing on the web, where a job runs where it is spawned and GPU handles
  are not `Sync` — wgpu's `WasmNotSendSync`, for the same reason.
  `TextureSizes` is `MaybeSync`.
- **`web-time`** stands in for `std::time::Instant`, which panics on
  `wasm32-unknown-unknown`, in `fanalor-core::time` and `fanalor-profile`;
  it is a web-only dependency, so native builds keep `std`'s.
- **`egui-winit` without its defaults** at the workspace, turned back on
  natively by `fanalor-core`: the web build leaves out the native clipboard
  (`arboard`), which does not build there.
- **`uuid`'s `js` feature** on the web: ids need randomness, and the
  browser's crypto is the source there.

Pinned by `fs.rs` (a mounted pack answering for its root, the disk for the
rest, gone when unmounted) and the `wasm32` CI job.
