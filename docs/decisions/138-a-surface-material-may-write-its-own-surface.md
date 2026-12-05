# A surface material may write its own `surface()`, composed around the engine's vertex stage and lighting (stage 138)

"Materials", built for custom surfaces. It mirrors *A sprite material is a
WGSL fragment function and its uniforms* (stage 83) as stage 137 mirrored
its file: the game writes one function, the engine keeps the vertex stage,
the passes and the lighting, the shader is checked when it loads, and a
broken one is a material with an error, never a crash.

- **The format** (`fanalor-assets` `material.rs`, `material/custom.rs`): a
  `domain: Surface` file may name `shader: "materials/x.wgsl"` (refused
  until now), with `uniforms` by stage 83's rules (`f32`, `vec2`, `vec4`,
  name order, ≤ 256 bytes, NaN read as 0 and said), **`textures: {"noise":
  Data("textures/noise.png"), "decal": Color("…")}`** — at most four, by
  WGSL name, colour decoded from sRGB, data read as stored (Godot's
  `source_color` hint, the other way round: a picture says so, as in our
  standard slots) — and **`lighting: Lit | Unlit`** (Lit not written).
  Without a shader, the three are ignored and each said once a read (the
  standard's own `unlit` is the knob there). `MaterialFile::
  surface_texture_paths` lists the standard's images and its own, which
  the scene loader's prefetch and the frame's resolve both read.
- **The composition** (`render3d/surface/compose.rs`): `compose_surface`
  writes the material's source **first** — WGSL resolves module scope in
  any order, so naga reports an error at the `.wgsl`'s own line (`wgsl:3:24`
  is line 3 of the file) — then `struct Material` at group 1 binding 7
  (raised to a 16-byte alignment: WebGL2 refuses a uniform binding of 4 or
  8 bytes, found by the web test), its textures at 8–11, the prelude
  (`shaders/surface3d.wgsl`: the bindings, the vertex stage, `SurfaceInput`,
  `Surface`, `standard_surface(in)`, `surface_uv(in)`, `light_surface`) and
  the entry points. `SurfaceInput` hands the fragment's position, world
  point, normal and tangent frame (turned to the side seen), the mesh's UV,
  the tint, the way to the eye, `front_facing` and **`time`** (seconds,
  wrapped at an hour — Godot's `TIME` and Bevy's `globals.time` wrap there
  too — carried in `Frame3D`'s spare `ambient.w`, so the frame block stays
  144 bytes; `Scene3D::time`, the loop's clock wrapped in `f64` first).
  `Surface` returns base colour, alpha, metallic, roughness, a world
  normal, emissive and occlusion — the standard's inputs, so a custom
  surface is lit exactly as a standard one is. **The standard surface is
  the same composition** of a `surface()` returning `standard_surface(in)`:
  one shader path, so `headless_surface.rs`'s BRDF and normal-map pins
  cover custom surfaces too, and the restructure moved no pixel of them.
  `Unlit` composes `surface_color` as the base colour, the lighting dead
  code. Godot's spatial shader (write `ALBEDO`, `render_mode unshaded`)
  and Bevy's `ExtendedMaterial` (start from the standard, change a part)
  are the shape; Unity's Shader Graph and an HLSL surface shader the
  rejected one (as in stage 83: no graph, no vertex stage).
- **The entry points** (`SURFACE_ENTRIES`): the main pass's `fs_opaque`,
  `fs_mask`, `fs_mask_coverage`, `fs_blend`, and **`fs_cutout`** — no
  colour, `surface()` run for its alpha and discarded under the cutoff:
  the masked fragment stage of a depth-only pass, so a dissolving or
  leafy material casts (140) and picks (146) as it is drawn. The spec
  named three entry points (main, shadow, ID); the ID pass writes an id
  per instance `Instance3D` does not carry yet, so its entry is 146's,
  around the same `surface()`. Mask coverage writes its colour whole (the
  fix to stage 137's review fix, *A mesh draws…*'s Alpha line), custom or
  not.
- **Checked before compiled** (`render3d/surface/shader.rs`):
  `SurfaceShader::new` parses, refuses any resource bound but the
  composer's — a material's own `@group`/`@binding` is a pipeline-layout
  mismatch, which wgpu reports as a device error, not to the caller — and
  validates with naga. **Its revision is its source's hash**: the same text
  is one pipeline whichever material or preview composed it, a standard
  surface written out as a custom one shares the standard's, and an edit
  is a new one. The spec's key named the material's revision; the store's
  counter would have made the editor's draft (composed outside the store)
  collide with it, and a hash of what is compiled is what a pipeline
  depends on.
- **A broken material draws its standard block** — what its `surface()`
  would have started from — its error on `Material::error`, logged once a
  read ("its meshes draw its standard block") and shown in the inspector;
  a missing `.wgsl` likewise, its path kept so writing the file reloads
  it. A standard texture path that is no asset path still leaves no
  surface (the default white, as in 137). Five textures, a bad name, a
  uniform that will not lay out, a binding of its own: the same fallback,
  each with its reason. `Material::surface` no longer hides a surface
  behind an error. A texture named with no image yet (the inspector's
  Add) is a slot that reads white, not an error: `CustomTexturePath::path`
  is an `Option`, so the slots keep their order.
- **The GPU side**: group 1 grows to binding 11 for every material — the
  custom block (a zeroed 256 bytes for a standard one) and four textures
  (white when unnamed) — so one pipeline layout serves all; 5 standard + 4
  custom = 9 sampled textures, 12 with 140's and 141's three, of WebGL2's
  16 (asserted against `downlevel_webgl2_defaults`), and three uniform
  blocks a fragment stage. `CustomShading` (the shader and its block) and
  `SurfaceTextures::custom` (`CustomImage`: a texture and its
  `TextureSpace`) make a `SurfaceMaterial3D` through
  `Renderer::custom_surface_material`; `is_current` compares the shading
  too. `SurfaceKey` gains `shader` (the revision) and `vertex`
  (`SurfaceVertex::Plain`, skinned is 155's) — the spec's full key with
  the pass. **`SurfaceBank` keeps a custom shader while a material holds
  it**: a `Weak` to its `Arc<SurfaceShader>`, its module and pipelines let
  go once that no longer upgrades — an edited material's old shader, a
  closed preview's draft — and never because it was not drawn for a while
  (the first fix counted 600 shots, so a culled or absent material's
  pipelines were rebuilt, a hitch, when it came back). The standard's are
  kept for the bank's life.
- **What naga passes, a GPU may still refuse — never a black frame.**
  naga 30 lifts WGSL's fragment uniformity rule
  (`DISABLE_UNIFORMITY_REQ_FOR_FRAGMENT_STAGE`, `valid/analyzer.rs`),
  Chromium's Tint holds it: a `textureSample` or `dpdx` inside an `if`, or
  `standard_surface(in)` called there, passes the load-time check, then
  Tint refuses the module, and every command buffer drawing with a
  pipeline built from it is invalid — the reviewer's branchy `scroll.wgsl`
  blacked out the whole WebGPU frame. So `SurfaceBank` makes a custom
  shader's module and each of its pipelines **inside a validation error
  scope** (`surface/check.rs`, `GpuCheck`), and draws them only once the
  scope has answered with nothing; until then — at once on wgpu-core, a
  promise later on WebGPU — and for good if it answers with an error, the
  draws use the standard pipeline of the same alpha, sides and winding,
  so the material shows its standard block, and the refusal is logged once
  with the GPU's own message (Tint's, with its caret) and a hint (sample
  first, then `select`). **On WebGPU the scope is the browser's own**
  (`webgpu_errors.rs`, through `Device::as_webgpu`): wgpu 30's WebGPU
  backend panics converting the `GPUValidationError` a scope hands back
  ("Unexpected error", `Error::from_js`), found by the web test.
  **Uncaptured errors log instead of panicking**, engine-wide
  (`context/errors.rs`): wgpu's default handler panics on any; ours logs
  each distinct message once — digits folded, so the same error on
  another object is one, and at most 64 (`MAX_SAID`), counted past it —
  and counts them all (`GpuContext::uncaptured_errors`), through the
  browser's `onuncapturederror` on WebGPU for the same reason. **On a
  headless device in a debug build it then panics** (the re-review: with
  only a log, an invalid buffer made by an engine bug passed every
  headless test): a headless device is a test's or a tool's, and a game's
  own shaders never reach the handler, their banks catching them in
  scopes. Pinned by `context/errors.rs` (a stray mapped buffer of 3 bytes
  panics headless, said and counted first; 192 messages of one shape said
  once, 192 distinct ones capped at 64, all 384 counted). A lost device is not
  one of these: its own callback still says so as an error. Two cases
  are refused at load instead, natively, because they would fail at
  pipeline creation on every backend or on WebGL2 alone: an `override`
  (the engine sets no pipeline constants; one left unset panics in
  `create_render_pipeline`), and anything naga cannot write as WebGL2's
  GLSL ES 300 — `textureNumLevels`, `pack4x8unorm` — checked per entry
  point by `naga::back::glsl` (a direct `naga` dependency of
  fanalor-render, for its `glsl-out`), only when the composed text changes.
  **Sprite materials take the same protection** (the review's last
  item): `material::validate` refuses an `override` and runs the same
  GLSL ES 300 check (`shader_check.rs`, shared), and `MaterialBank` makes
  each pipeline in the same scope (`gpu_check.rs`, shared) and draws a
  material only once the GPU has taken it — meanwhile and when refused,
  its sprites draw plainly, stage 83's fallback for a broken material,
  the refusal said once. Before, a sprite shader Tint refused made every
  sprite pass drawing it invalid on WebGPU. Pinned by `material/bank/
  tests.rs` (a shader binding what the layout lacks: refused, drawn
  plainly, the other material drawn through its own, 0 uncaptured
  errors, not made again), `compose.rs` (an `override` and
  `textureNumLevels` refused), and the refusal fixture below.
- **Colour buttons write only on change**, everywhere in the editor
  (`panels/colour_edit.rs`): egui's `color_edit_button_*` round-trips the
  colour through HSV each frame it is drawn and writes the result back —
  about nine colours in ten an ulp off — so a field handed to it directly
  changed while merely shown: selecting a mesh rewrote its
  `.material.ron` and reloaded it (the standard block's colours, stage
  137's), a sprite material's colour uniform (stage 83's) and every
  component colour drifted under a still inspector. `rgba` / `rgb` take a
  copy and assign it on `changed()`; all 25 call sites go through them.
- **Materials are trusted content**, as in Godot and Unity: a
  `surface()` that loops forever is a lost device, and a huge source costs
  naga's parse, validation and GLSL writing on the main thread when it
  loads. Nothing here sandboxes a shader; the checks are for mistakes, not
  malice.
- **Draw order groups by shader** within an alpha class, sides and
  winding (`draw3d/group.rs`): the order key holds 16 bits of the shader's
  revision (0 for the standard) between the pipeline bits and the
  material's slot, so the materials of one custom shader sit together and
  the pass switches pipelines once per shader, not per material. A clash
  of two shaders' bits only interleaves them.
- **Hot reload**: `Materials::reload` already reloaded every material
  naming a changed shader, but **the file watch dropped `.wgsl`** — no
  texture, scene or project extension — so editing a stage-83 sprite
  shader on disk never reloaded either; `watch::is_shader` adds it. The
  frame remakes a GPU material whose shading changed (`is_current`), under
  the same handle. `Headless::reload(path)` applies a change as the watch
  does, for tests without its timing.
- **Editor**: under the standard block, **custom surface**: the shader's
  path (dropped or typed), `lighting`, a field per uniform (a colour past 1
  — light, not paint — as four numbers, since the picker would clamp it;
  any value written only when changed), a row
  per texture (path, Color/Data), each removable, and rows to add a
  uniform of a kind or a texture (four at most). **The live preview
  recompiles on edit, not on frame** (`surface_doc/draft.rs`): the draft is
  composed every frame — a string — and checked only when the composed
  text changes; a uniform's value is the block's, so dragging it never
  recompiles. The draft's shader text is read again when the store's
  revision of the material changes (the `.wgsl` edited elsewhere). Its
  error, else the store's for the file as saved, is shown above the
  preview in monospace, naga's caret under the line. The asset browser's
  tile of a custom material draws it too (its `SurfaceSource` carries the
  shading).
- **Tests**: `surface/custom_tests.rs` (composes valid from the standard
  one, every entry point, `fs_cutout` with no output; Unlit composes the
  base colour; the same source is the same revision, the standard is
  composed once a process; a missing field says `nope`, a missing or
  mistyped `surface()` refused; five textures and bad names refused, four
  fit as 9 of 12 sampled textures; an own binding refused, one past the
  named textures too; the block 16, 32, 16 bytes for a lone `vec2`, a lone
  `f32`, none), `headless_surface_custom.rs` and `_bank.rs` (the shipped world tint at 8
  pixels within 1/255 of `mix(start, end, fract(x / period))`, the square
  moved under the view and the colour unmoved; the shipped scroll moving a
  4-texel strip one texel a second at 0–3 s and at 3601 s (wrapped); a
  128 texel read as data 0.502 and as colour 0.216, times a uniform, ±1;
  the shipped dissolve cutting texels 0 and 100 and keeping 140 and 255
  against 0.45, at 1 and 4 samples; a custom surface returning the
  standard drawing the standard pixel for pixel, lit; an edited shader's
  pipelines let go once no material holds it, the standard's kept; the four
  on spheres, the dissolved one with holes), fanalor-assets'
  `materials/custom_tests.rs` (the shipped dissolve composed, its block's
  offsets 0 and 16, its texture after the standard's as data; a broken
  shader the standard block with `nope` in its error; a binding of its own
  the same; broken and mended under one handle by writing the `.wgsl`; a
  missing `.wgsl` reloaded once written; five textures refused, standard
  drawn; blocks without a shader warned; the writer reads back), the
  watcher's `tests/watch.rs` (a rewritten `.wgsl` arrives),
  `surface_doc/draft.rs` (a value does not recompile, a texture does; a
  broken file read again at the store's next revision only),
  `surface_doc.rs` (the custom fields written and drawn), and
  `fanalor-core/tests/custom3d.rs` (the shipped `scenes/custom3d.ron`: the
  floor warm a quarter through a band and cool three quarters through,
  the bands sphere the stripes' bytes as data through AgX ±2 and none of
  the sRGB readings within 6, the dissolve's rim over 100 pixels; its
  shader broken under the running session — drawn whole, grey, no rim,
  said once with `nope` at `wgsl:3:` — and mended to red the next frame).
  Web: `custom3d.mjs` on WebGPU and WebGL2 — the bands in the native
  frame's colours within 6 (3 900 and 9 900 pixels on each), the rim 362
  on each, no magenta; it found the 16-byte rule.
- **The review's fixes are pinned by** `surface/bank_tests.rs` (a shader
  binding what the layout lacks, made unchecked, caught in its scope:
  marked broken, its draws on the standard's pipeline, 0 uncaptured
  errors, not made again, its mark gone with its last holder),
  `headless_surface_custom_bank.rs` (a held shader kept through 1000
  shots undrawn, let go the shot after its last `Arc` drops),
  `custom_tests.rs` (an `override` refused; `textureNumLevels` and
  `pack4x8unorm` refused as WebGL2 cannot run them, the standard writing
  as GLSL ES 300; a texture named `standard`, `frame`, `surface_uv`,
  `Surface`, `fs_mask` or `material` refused by name, one clashing with
  the source's own function reported at `wgsl:1:`; the uniformity opt-out
  taken as the source's first line), `material/compose.rs` (a sprite
  material's block 16 bytes for a lone `f32` or `vec2`),
  `panels/colour_edit.rs` (64 colours shown three frames each through
  `rgba` and `rgb` bit for bit, while the plain button changed more than
  10 of them), `draw3d/material_tests.rs` (two materials of one custom
  shader drawn together after the standard's, though a standard one's
  slot lies between theirs), fanalor-assets' `custom_tests.rs` (a texture
  named with no image a white slot, the shading compiled),
  and **the refusal fixture** — not a sample: the deliberately broken
  materials live under `crates/fanalor-player/web/test/fixtures/` with
  their own `refusals.build.ron`, which only `refusals.mjs` builds, so the
  guide's samples stay clean. A sphere and a sprite bar whose shaders
  sample inside a branch, beside a plain sphere and bar:
  `fanalor-core/tests/refusals.rs` draws both branchy ones as written
  natively (yellow, blue); `refusals.mjs` requires on WebGPU the
  sphere's standard block (red, 15 650 pixels, none yellow) and the bar
  plain (orange, 11 340, none blue) with the plain ones drawn (15 657 and
  11 340), each refusal logged once with Tint's message — and on WebGL2
  both as written.
- **Bench** (`draw3d`, release, this container) after the shader group
  joined the order key: `cull-group/10k` 1.23 ms, `cull-group-jobs/10k`
  1.12 ms against stage 137's 1.47 and 1.34 — `fanalor-bench compare`: no
  regression (the container's noise is of this size; the key is still 24
  bytes, the candidate 2 bytes longer).
- **What the engines do**: Godot's spatial shader writes `ALBEDO`,
  `ROUGHNESS`, `NORMAL`… into the engine's lighting, `render_mode
  unshaded` compiles it out, `TIME` wraps at an hour by default, a
  `uniform sampler2D` is declared in the shader and its `source_color`
  hint picks sRGB; Unity's surface shaders (built-in pipeline) filled a
  `SurfaceOutputStandard`, URP's Shader Graph is a graph; Bevy's
  `ExtendedMaterial` wraps `StandardMaterial` and edits its `PbrInput` in
  WGSL. Ours is Godot's model with Bevy's start-from-the-standard and
  stage 83's file: textures and uniforms are named in the file, not the
  shader, so the inspector edits them and the shader cannot bind anything
  the layout does not have.
- **Not yet**: per-instance uniform overrides (a mesh's own values over
  the file's, as a sprite's `SpriteMaterial` has); materials writing the
  vertex stage (wind, displacement); a custom texture's own sampler or
  mipmaps; a preview that animates (a preview of a time-driven surface is
  drawn once, at time 0, and again when the material changes); line
  numbers of a 2D sprite material's errors (its source still follows the
  prelude); the editor's loop waking on a file change by itself — the
  watch is drained when the loop next runs, so a change on disk shows
  with the next event (pre-existing, 2D alike). **Fixed in review**: stage
  83's sprite materials composed their uniform struct at its raw size, so
  one `f32` or `vec2` failed on WebGL2 with `UnalignedShader` (a panic);
  `material::compose` now declares it with `wgsl_struct_aligned`, pinned
  by `compose.rs`.
