# A scene runs in a browser: one pack, an awaited renderer, an sRGB view

The second web stage. The player builds for `wasm32-unknown-unknown`,
fetches its game, and draws the sandbox on WebGPU and on WebGL2;
`crates/fanalor-player/web/test/first-frame.mjs` (Playwright) checks both.

- **The game is one pack** (`fanalor_assets::pack`, written by `cargo xtask
  pack`): the native build folder without the executable — the shipped
  `build.ron` and `assets/…` — as `"VPAK"`, a version, and length-prefixed
  paths and bytes. Godot's `.pck` and Unity's WebGL `.data` have the same
  shape: one fetch before the game starts, nothing fetched mid-frame, no
  compression (the server gzips). `decode` trusts nothing — every length is
  checked against what is left before allocating, paths must stay inside
  the pack, duplicates and trailing bytes are refused. The web player mounts
  it at `/game` (`fanalor_assets::pack::PACK_ROOT`), where a native build's
  executable would sit, and `launch::resolve` reads the manifest from there
  exactly as natively — so the launch rules have one implementation.
- **The renderer is awaited** (`GpuContext::new_async`, `Renderer::new_async`;
  the blocking `new` is native only). `App::resumed` makes the window, then
  `platform::start_renderer` either builds it inline (native) or in a
  `spawn_local` future that leaves it in a slot and wakes the loop through an
  `EventLoopProxy<()>`; `user_event` finishes startup (`finish_resume`). The
  slot rather than the renderer in the event keeps the event type `()` on
  both targets, and `finish_resume` resizes to the canvas and asks for the
  first frame, since both may have happened while the device was on its way.
  The web loop is `spawn_app`ed with `ControlFlow::Wait` — the frame asked
  for at the end of each frame is paced by the browser.
- **WebGPU first, WebGL2 after** (`wgpu::util::new_instance_with_webgpu_detection`,
  `webgl` feature on wasm only). On an adapter below wgpu's default limits
  the device asks for the adapter's own (`required_limits`): native and
  WebGPU keep the defaults.
- **The frame is always drawn sRGB.** A WebGPU canvas offers only linear
  formats; the surface keeps one and frames are drawn through its sRGB view
  (`view_formats`), so `GpuContext::format()` — not `config().format` — is
  what pipelines are built for and `frame_view` what passes draw into.
  Colours match a native window byte for byte (the test looks for the
  sandbox's linear colours sRGB-encoded).
- **No `VIEW_FORMATS` on GL.** wgpu 30's GL backend never reinterprets sRGB
  as linear, so `Texture` uploads its pixels a second time as `Rgba8Unorm`
  for its raw view there (normal maps stay data), and a `RenderTarget`'s raw
  view falls back to the sRGB one (only the editor reads it).
  `texture::reinterprets_srgb` decides, from the backend.
- **What a frame makes, a frame destroys.** On the web a dropped
  `wgpu::Buffer` is freed only when JavaScript collects it. `Mesh` destroys
  its buffers on drop, per-frame pass buffers (lights, shadow edges) go
  through `FrameBuffers`, destroyed by `GpuContext::submit`, and the light
  layers' per-mask uniforms are cached in `LayerPass`.
- **Saves are `localStorage`** under the key the folder rules give the slot
  (`Platform::Web`: `/<game>/saves/<slot>.save.ron`); **the log is the
  console** (`logging/web.rs`, with a panic hook); **the watcher refuses**
  on the web (`watch/web.rs`), which the loop already reads as "hot reload
  off". `env_logger` and `notify` are native-only dependencies.
- The canvas takes the page's size; a manifest's window size is a desktop
  setting.
