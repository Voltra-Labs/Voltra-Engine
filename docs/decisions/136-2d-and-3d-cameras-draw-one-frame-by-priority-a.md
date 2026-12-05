# 2D and 3D cameras draw one frame by priority; a 3D shot is HDR, multisampled and tone mapped (stage 136)

"One frame, both worlds", built. It mirrors the 2D entries *Several
cameras draw a frame* (stage 84's shots, pruning and composite), *The
frame's post chain is a render graph* and *Post-processing is one graded
pass*, and replaces stage 135's lone-3D-camera rule.

- **The order** (`fanalor-scene` `camera/frame.rs`, `frame/order.rs`):
  `frame_shots(world, screen)` gives `FrameShots { shots: Vec<FrameShot>, cycle }`, each `FrameShot` a
  `shot: AnyShot::D2(Shot) | D3(Shot3D)` and whether it is an `overlay`.
  `camera::shots` is untouched — 2D cameras pruned among themselves, the
  0.4 tests unchanged — and `shots_3d` is its twin over `Camera3D`. Texture
  shots come first, then the screen's, each by `(priority, 3D before 2D,
  entity)`. **Texture shots are then ordered producer before consumer**
  (Kahn's, always taking the first ready): a 2D shot *may* show every
  render texture a world sprite names (a `UiRect` sprite is the HUD, drawn
  after every shot) but its own; a 3D shot none until surface materials
  (137). Where shots may show each other's textures, a **producer inside
  the cycle** — the first left whose own texture another waits for, never
  a mere consumer — draws first, with the other's last frame, is named in
  `cycle`, and warned once per camera (`World3D::warn_cycles`) as "may
  show": what a sprite names is all the order reads, not whether the
  camera's view takes the sprite in, so two monitors on one wall warn
  though neither sees the other. A view test needs each sprite's bounds
  in the world for each texture camera — worth it once someone hits it.
  (The review's probe: A, B, C into TA, TB, TC with sprites on TB and TC
  first drew A, B, C, cycle A and B; now B, C, A, cycle B.)
- **Overlay or framing**: a screen shot that an earlier screen shot of the
  other dimension overlaps — by a pixel of the screen, the whole-pixel
  rectangles `Viewport::pixels` draws them in, so viewports that adjoin
  never overlap by a rounding (fractions compared as floats did, 560
  adjoining pairs on a 0.01 grid) — is an overlay and starts transparent,
  unless it is a `Camera3D` with `clear: Color`. **Pruning** runs over
  both dimensions' screen shots in order: a shot is left out under a later
  full-screen shot of its own dimension **only with no shot of the other
  dimension between them**. Two full-screen 2D cameras still draw only
  the higher, and a 2D camera never hides a 3D one; but 3D p0, 2D p1,
  3D p2 keeps all three — the p0 world is a layer under the 2D one, not a
  framing p2 replaces, which pruning each dimension alone first lost.
  A texture shot is never an overlay.
- **Three paths** (`fanalor-core` `draw/frame.rs`, `plan`): `Flat` — no
  active 3D camera — is the 2D path as it was, direct or stage 84's shots;
  `Lone3D` — one full-screen 3D camera is the screen's only shot, texture
  shots aside — draws straight into the output, the HUD over it;
  `Composite` — anything else with a 3D camera — draws each screen shot
  into a picture of its viewport's size (the 2D shots' `camera_pool`) and
  lays them in order, the HUD over them once. The window, a headless
  screenshot and the editor's Game view take the same `FrameDraw`, so
  they cannot drift. **What a 2D-only frame pays**: one `Camera3D` query
  and the producer ordering of its texture shots; no pass, target or
  settings file is made or read. Measured below.
- **A 3D shot** (`fanalor-render` `renderer/world3d.rs`): `Targets3D` —
  colour in `Rgba16Float` at `Hdr3D::samples` (4 by default), resolved
  into a single-sampled texture at the end of the pass (the samples
  discarded), `Depth32Float` at the same count — kept in the renderer's
  `State3D`, each stamped with the frame it was drawn in;
  `Renderer::begin_frame`, which every draw path calls, lets go of the
  sets drawn in neither the frame just ended nor the one before (a window
  dragged through sizes, an MSAA since changed: some 350 MB of stale sets
  at 1080p before), with four kept at most as a backstop; `Pass3D` is made per
  `Hdr3D` (format and samples). Then the 2D frame's render graph with no
  light pass: bloom (already `Rgba16Float`) over the resolved picture, and
  the grade pass as `Grade::Tonemap(curve)` into a picture in the
  renderer's sRGB format — the same kind a 2D shot writes, which is what
  lets the composite, render textures and the editor's viewport take it
  as they are — premultiplied for the composite, **straight for a render
  texture** (`render_3d_texture`, `PictureAlpha::Straight`), which sprites
  and HUD images blend by its alpha: a 3D camera cleared to a colour at
  alpha 0.5 is blended once, not darkened twice. Order: (scene + glow) × `post.exposure` (× the EV100 exposure since 142) → curve → tint →
  contrast, saturation, vignette. **The colour is unpremultiplied around
  the curve** and the alpha passes through: an overlay's background is
  transparent black and an MSAA edge resolves to colour × coverage, and a
  curve is not linear. The unlit shader now writes alpha 1: an opaque
  surface is opaque in an overlay whatever its tint's alpha.
- **The curves** (`render3d::Tonemap`, `Camera3D::tonemap`, default
  **AgX**): `AgX` (Benjamin Wrensch's fit of Troy Sobotka's AgX, in linear
  sRGB primaries — the inset, the log2 encoding over 16.5 stops, the
  sixth-order sigmoid, the outset, 2.2 back to linear), `Aces` (Stephen
  Hill's fit of the RRT and ODT), `Reinhard` (`c / (1 + c)` per channel),
  `None` (clips; `scenes/shapes3d.ron` uses it so its flat colours read
  back as written; a save writes it `r#None`, `None` being RON's own word,
  and either reads). `Tonemap::apply` is the CPU twin, number for number.
  AgX by default as Blender 4 and Godot 4.4 chose: bright saturated light
  rolls off towards white as film does, where ACES skews hues and
  Reinhard never reaches white. Bevy defaults to TonyMcMapface (a 3D LUT
  texture, a sampler WebGL2 budgets count) and Unity URP to Neutral/ACES;
  an analytic curve needs no texture on any backend.
- **A 2D overlay** (`Renderer::render_scene_as(.., Grade::Overlay)`):
  cleared transparent rather than to `clear_color`, so sprites blended
  with `ALPHA_BLENDING` over nothing come out premultiplied (wgpu's alpha
  component is `One, OneMinusSrcAlpha`). Its light map multiplies colour
  only (`lights_composite.wgsl` keeps alpha), so a transparent pixel stays
  transparent: a 2D camera's ambient does not darken the 3D layer under
  it. `post.wgsl`'s `fs_overlay` unpremultiplies (over `max(α, 10⁻⁶)`),
  grades, and premultiplies again; a glow over a pixel with nothing drawn
  has no alpha to show by and is left out.
- **The composite blends premultiplied**
  (`pipeline::create_premultiplied`, `PREMULTIPLIED_ALPHA_BLENDING`, made
  with the first composite): an opaque picture (alpha 1, every 2D
  framing) lands exactly as through the old `ALPHA_BLENDING` pipeline.
- **One grade, three entry points**: `grade.wgsl` (the uniform, the
  bindings, the full-screen triangle, contrast to vignette) is put before
  `post.wgsl` (`fs_main` — the 2D picture, the same arithmetic in the
  same order as before — and `fs_overlay`) and `tonemap.wgsl`
  (`fs_tonemap`). The curve's number rides in the uniform's unused
  `bloom.y`, so the 2D layout is unchanged. The overlay and tonemap
  pipelines are made on first use (`post/grade.rs`): a 2D game with no
  overlay builds neither. **Every sample comes before any choice**: Tint
  (Chromium's WebGPU) refuses `textureSample` outside uniform control
  flow, which naga accepts — the first version returned early for a
  transparent pixel, and the web test found the whole `post` module
  invalid on WebGPU, the 2D picture's `fs_main` with it. `select` instead.
- **`default.render.ron`** (`(version: 1, msaa: 4)`, `1` off, anything
  else refused with why): read with the first 3D frame — a 2D game never
  opens it — hot reloaded, edited in Project Settings ▸ Render, the
  bridge's `Settings { file: "render" }`, listed by the asset browser as
  its own kind (`*.render.ron` is no longer taken for a scene).
  `Renderer::set_msaa`.
- **Degrades, never fails**: `TargetSupport` (`context/formats.rs`),
  asked of the adapter once, as `wgpu-core`'s `describe_format_features`
  decides — WebGPU's guaranteed features where the adapter has
  `WEBGPU_TEXTURE_FORMAT_SUPPORT`, the backend's own where not (WebGL2).
  `Hdr3D::choose` falls back to the frame's sRGB format when
  `Rgba16Float` cannot be drawn and sampled (WebGL2 without
  `EXT_color_buffer_float`/`_half_float`) and to one sample when the
  colour format cannot be multisampled 4× and resolved or the depth
  format multisampled; each said once.
- **`Camera3D` gains** `viewport` (stage 84's rectangle), `tonemap` and
  `post` (exposure, bloom, the grade — a 2D camera's), each unwritten at
  its default; **`CameraTarget` on a `Camera3D`** draws it into a render
  texture whose picture the tone pass writes (the texture's 8-bit scene
  target is the 2D path's and goes unused).
- **Editor**: the Game view shows the whole frame when a 3D camera draws
  to the screen (`UiFrame::show_game_frame`); otherwise the 2D camera
  frames the 2D view as before. The Scene view stays 2D. The inspector
  edits a `Camera3D`'s viewport and render texture (`camera_view.rs`, both
  kinds), its tone curve and its grade (`post_fields.rs`, shared with
  `Camera2D`).
- **What the engines do**: Unity URP stacks a base camera and overlay
  cameras flagged as such; Godot draws its canvas layers over the 3D
  world, a `SubViewport` for anything else; Bevy orders cameras by
  `order`, each `Camera2d` or `Camera3d` running its own graph, an overlay
  being `ClearColorConfig::None`, `Tonemapping` and MSAA per camera. We
  take Bevy's order and per-camera curve, and Unity's overlay — decided by
  overlap rather than flagged, so a 2D HUD layer over a 3D game needs no
  setting, and an opaque 3D picture in a picture is just a camera with its
  own clear colour.
- **Found on the way**: `Textures::preload` decoded a `.rendertexture.ron`
  as a PNG when a world held it and another textured sprite, and drew the
  checker (fixed, `tests/preload.rs`); and `decode_file` itself, which a
  silhouette and `DecodedTexture` call directly, now answers
  `AssetError::MadeNotRead` for a render texture rather than a bogus PNG
  error.
- **Tests**: `camera/frame_tests.rs` (3D first at a tie and the 2D over it
  an overlay; a 3D picture in a picture over 2D by priority, opaque with
  its own colour; pruning per dimension; a split screen of both, no
  overlay; a texture shot after the one it shows, a HUD image ordering
  nothing; a cycle named; one broken at a producer inside it; 3D, 2D, 3D
  all kept; adjoining viewports on a 0.01 grid never overlays; unresolved
  and inactive left out),
  `draw/frame.rs` (a 2D frame keeps the 2D path, a lone full-screen 3D
  camera the direct one, a part of the screen composites),
  `render3d/hdr.rs` (WebGPU's rules give float at 4×; WebGL2 without float
  targets falls to sRGB, without resolve to one sample),
  `render3d/tonemap.rs` (each curve from black, rising, in range; middle
  grey and highlights where their authors put them; AgX desaturates
  bright red), `headless_tonemap.rs` (no curve of linear 0.5 reads 188,
  as `headless_post.rs`; each curve on the GPU within 1/255 of its CPU
  twin over 28 inputs; MSAA 4 gives some 100 edge pixels between the two
  colours, MSAA 1 none), `headless_3d.rs` (the targets follow the colour's
  size at 1 and 4 samples; sets unused two frames let go, a changed MSAA
  too, four at most), `fanalor-core/tests/frame_both.rs` and
  `frame_both_cameras.rs` (a half-transparent 3D render texture blended
  once on its sprite, within 1/255 of the CPU; a 2D
  sprite over the 3D cube, the cube around it and the sky past it; a 2D
  ambient of 0.25 lighting its sprite and not the cube; a graded overlay's
  alpha-0.5 pixel within 1/255 of the CPU — graded premultiplied it is
  off by more than 6 — and the sky exact where nothing is drawn; a 3D
  picture in a picture at priority 1 over a full-screen 2D game, opaque
  and overlay; two full-screen 2D cameras drawing only the higher beside a
  3D one; a 3D camera into a render texture on a sprite and in the HUD;
  split screen 3D left, 2D right), `scene3d.rs` (`scenes/mixed3d.ron`: the
  meshes in their AgX colours, none in their raw ones, the 2D banner
  exact, the HUD over both), `draw/render_settings.rs`,
  `project_settings.rs`. Web: `mixed3d.mjs` on WebGPU and WebGL2, the same
  picture on both; `shapes3d.mjs` and `first-frame.mjs` still pass.
- **Bench** (release, this container, best of 3 runs):

  | Benchmark | Before | After |
  | --- | --- | --- |
  | `frame/headless/sandbox-640x360` | 2.42 ms | 2.33 ms |
  | `frame/headless/mixed3d-640x360` | — | 7.77 ms |

  The 2D frame is unchanged within noise (`fanalor-bench compare`: −3.7 %,
  no regression), the two builds measured back to back in target dirs of
  their own. The mixed frame, new, is the cost of both worlds on lavapipe:
  a 640 × 360 `Rgba16Float` target at 4× MSAA, resolved, tone mapped, a 2D
  overlay graded unpremultiplied, the composite and the HUD — most of it a
  software rasterizer filling four samples a pixel.

- **For stage 137**: a `Winding::Flat` instance gets the cofactor
  unnegated, so a flat model's normal points along whichever side the
  flattening left — the opposite way for a mirrored one. Both faces are
  drawn, so the lit shader must flip the normal by `front_facing`, as a
  double-sided material does.
- **Not yet**: a `Camera2D` clear colour (a 2D camera over a 3D one is
  always an overlay); MSAA per camera and on the options screen; two
  cameras of different dimensions into one render texture (the later
  replaces the earlier); a glow over an overlay's transparent pixels; a 3D
  surface showing a render texture (137 leaves such a slot empty, warned
  once: the frame order does not read surface images yet); ~~exposure modes~~
  (built in 142); ~~alpha to coverage~~ (built in 137); the sRGB fallback is pinned by `Hdr3D::choose`'s
  unit test only — headless Chromium's SwiftShader has float targets.
