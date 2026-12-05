# One sun a view casts shadows, through cascades fitted to spheres and snapped to texels (stage 140)

"Lights, shadows and the environment", built for the shadows bullet:
one directional light, cascaded. It mirrors nothing in 2D — the 2D
lights' shadows are polygons cast on the CPU (*2D lights*), a 3D
shadow map has no 2D twin — and changes no 2D type.

- **The components** (`fanalor-scene`): `DirectionalLight3D::shadows:
  Option<Shadows3D>` (`None`, the default and not written, casts none —
  Godot's default too) with `cascades` 1–4 (3), `max_distance` (100 m,
  Godot's), `bias` (0.5 texel), `normal_bias` (2 texels) and
  `split_blend` (0.75), each not written at its default;
  `MeshInstance3D::cast_shadows` and `receive_shadows` (true, not
  written). `Shadows3D::problem()` — a distance that is not positive, a
  cascade count out of 1–4, a negative or NaN bias, a blend out of 0–1 —
  is shown by the inspector and warned once; the light draws with the
  numbers kept in range (`ShadowSettings3D::sanitized`), or, with no
  distance, casts none. **One sun a view casts**: of the directional
  lights the view keeps (the four), the first by entity whose shadow can
  be drawn (`Gathered3D::shadow`); a second is drawn unshadowed and said
  once with the one that casts (`world3d/lights.rs`). The map's side is
  the project's: `default.render.ron` gains `shadow_resolution` (2048,
  URP's; a power of two from 256 to 8192, refused otherwise as `msaa`
  is, edited in Project Settings), cut to the device's
  `max_texture_dimension_2d` (2048 is all WebGL2 promises) and said once
  (`Renderer::shadow_resolution`). The file's version stays 1: the field
  has a default, so every file written before reads as it did.
- **The cascades** (`render3d/shadow/`, CPU): `cascade_splits` is the
  practical split — each split `split_blend` of the way from the uniform
  `n + (f − n)·i/k` to the logarithmic `n·(f/n)^(i/k)` — over the view's
  near plane to `max_distance` (or its far plane, if nearer); three over
  0.1–100 m split at 9.1 and 24 m, near Godot's 10/20/50 %. The spec's
  `split_blend` is read as this λ (Unity's and Bevy's split lambda), not
  as Godot's `blend_splits`, which cross-fades neighbouring cascades —
  that is under **Not yet**.
  `ShadowCascades3D::fit` covers each slice by **its bounding sphere**,
  computed in view space from the projection alone (the slice's corners
  unprojected along their rays, the centre on the axis where the far
  corners of both faces are as far), so the radius never changes as the
  camera moves or turns; the box is that radius plus a texel. Its
  centre, in the light's space (a turn only, up along world Y unless the
  light is nearly vertical), is **snapped to whole texels, depth too**:
  the camera moving steps the box a texel at a time, every texel keeps
  covering the same piece of the world, and the matrix of a camera
  moved within a texel is the same bits. The near face is pulled toward
  the light by another radius, so a caster crossing it is rarely
  flattened. `Cascade3D::may_shadow` is the caster test: overlapping
  the box across the light and not wholly past its far face — anything
  toward the light casts, however far.
- **Depth convention: standard, not reversed.** A cascade is
  orthographic, its depth linear: reversed Z's evening out of a
  perspective's `1/z` precision buys nothing, and 0 at the light lets a
  caster in front of the box be flattened by `max(z, 0)`. Cleared to 1,
  drawn `LessEqual`, compared `LessEqual` (`SHADOW_*` in `shadow/map.rs`).
  The main pass keeps reversed Z.
- **Casters** (`DrawList3D::cast_shadows`, `draw3d/casters.rs`): after
  the view's culling, every candidate that casts — in view or not;
  blended never — tested against each cascade's box, grouped into a draw
  per pipeline, material and mesh as the opaque are; one in two
  cascades is drawn in both. A seen instance is reused, an unseen one
  made there. `Scene3D::casters` (`ShadowCasters3D`) carries the
  instances, draws and each cascade's range of them.
- **The shadow pass** (`ShadowPass3D`, before the main pass, inside
  `Pass3D::record`): a `Depth32Float` 2D array, one layer per cascade —
  **two layers at least**, since GL makes a one-layer texture a plain 2D
  one that cannot be viewed as the array the shader declares — each
  layer cleared and its casters drawn through the materials' new
  **`SurfacePass::Shadow`** variant (`SurfaceBank::shadow`, its group 0
  a cascade's `FrameUniform3D::shadow` alone): `vs_shadow` is the vertex
  stage with **pancaking** — `clip.z = max(clip.z, 0)` — since
  `unclipped_depth` needs `DEPTH_CLIP_CONTROL`, absent on WebGL2; an
  opaque surface has no fragment stage; a masked one, standard or
  custom, runs its `surface()` in stage 138's `fs_cutout` and is cut
  out as it is drawn. The shadow pipelines cull as the main ones do (a
  one-sided surface casts from its front), and a custom shader's go
  through the same error scope and standard fallback (stage 138). The
  shadow pass's group 0 binds the frame alone, so a masked custom
  surface whose `surface()` reads `lights` cannot be built for it: it
  casts its standard block's cut-out, said once by the bank. The
  map is kept while shots draw shadows and let go after 120 shots
  without one (`KEEP_IDLE_SHOTS`); a new size or more cascades makes a
  new one and the frame's group 0 is made again. Cascades fitted for a
  map past the device's limit (not through `Renderer::shadow_resolution`)
  draw nothing, said once, and the light uniform then says there is no
  shadow, so a map another shot drew is never read through them.
- **Blended surfaces cast nothing** (Godot's alpha transparency
  likewise): a translucent shadow needs a coloured or stochastic map;
  they still receive.
- **Receiving** (`shaders/shadow3d.wgsl`, `sun_shadow`): group 0 gains
  the map (binding 2, `texture_depth_2d_array`) and a comparison
  sampler (binding 3, linear, clamped) — the shadow array is the 10th
  of the 12 fragment textures the plan keeps of WebGL2's 16 (asserted).
  The cascade is the first whose split is past the point's view depth;
  the point is moved toward the light by `bias` texels and along its
  geometric normal by `normal_bias` texels times **the sine of its
  angle to the light** — the slope: nothing facing the light, all of it
  edge-on, which is what a texel-wide footprint's depth error grows
  with — then compared at **nine taps a texel apart, each a bilinear
  blend of four comparisons** (a 4 × 4-texel tent), every tap read
  whatever the answer at level 0 (`textureSampleCompareLevel`, no
  derivative, so no uniformity question; `textureGrad` in GLSL ES 300,
  which has no `textureLod` for a shadow array). Shadows fade out over
  the last tenth of `max_distance`; past it, outside the map, with
  `receive_shadows: false` (a bit above the directional bits in the
  light attribute, `Instance3D::RECEIVES_SHADOWS`) or no shadowed light,
  the factor is 1. It multiplies that sun's light only. The cascades
  ride in the light block (`ShadowGpu`, 336 bytes: four matrices, the
  splits, both biases in metres per cascade, the light and count, the
  fade and the texel): 6 624 bytes, inside 16 KiB with 141's sky.
- **Editor**: the light's section has "casts shadows" and the five
  knobs (`inspector/shadows3d.rs`), the mesh's "cast" and "receive";
  Project Settings checks `shadow_resolution`.
- **Tests**: `headless_shadows3d.rs` — a unit cube 3 m up casts on the
  ground where its geometry says, each of four edges within 2 shadow
  texels (measured 1.33, 0.18, 0.08, 0.08); an unoccluded plane lit at
  80° from its normal has 0 of 13 312 pixels shadowed by itself at the
  default bias (under 0.1 % required; with no bias 5.8 %); moving the
  camera a quarter texel of the first cascade leaves that layer's
  readback bit-identical and every pixel of the picture — the shadow at
  each world point it shows — the same, while a texel and a half steps
  it; a box behind the camera shadows the ground in view, and the same
  box 40 m toward the sun, in front of the cascade's box and flattened
  onto it, shadows the same 4 022 pixels; a masked plate and a custom
  `surface()` keeping half of u each cast only that half, edges within 2
  texels; a floor with `receive_shadows: false` darkens nowhere; the
  map follows the resolution and cascade count (two layers for one),
  is let go after 120 unshadowed shots, a size past the device is cut to
  its limit, and cascades fitted past it anyway darken nothing. Unit: `shadow/split.rs`, `cascade.rs` (the sphere
  inside, the snap a whole texel), `cascades/tests.rs` (every slice
  inside its cascade, the size unchanged as the camera turns, a quarter
  texel's move the same matrix or a whole texel over, an orthographic
  view, a caster behind the camera in the first cascade),
  `shadow/uniform.rs`, `settings.rs`, `instance.rs` (the receive bit
  kept as the lights change), `lighting3d/tests/shadow.rs` (the first
  that would casts, a second listed, a broken one said and the next
  casting), `draw3d/casters_tests.rs` (in view and behind cast, told
  not to or aside not; blended none, masked yes, the receiver marked),
  `world3d/lights.rs` (the second sun and a broken shadow said once),
  `render_settings.rs`. Bench: `shadows3d/fit-cast/10k` — three
  cascades fitted and the casters of the draw list's 10 000-instance
  field culled and grouped, 0.92 ms. `fanalor-core/tests/shadows3d.rs` — the shipped
  `scenes/shadows3d.ron`, each against the same frame with shadows
  off: the floating box's shadow 150 darker, the grate's bars dark and
  its holes lit, nothing under the box told not to cast, the glass box
  or on the tile told not to receive (±3), and a second shadowed sun
  casting nothing. Web: `shadows3d.mjs` on WebGPU and WebGL2.
- **What the engines do**: Godot 4 splits by fractions of
  `max_distance` (PSSM, 2 or 4 splits), stabilises by sphere and snap,
  biases by `shadow_bias` and a normal bias scaled by `1 − n·l`, and
  pancakes casters onto the near plane (`shadow_pancake_size`); Unity
  URP sets cascade ratios on the asset, fits stable cascades to spheres,
  applies a depth and a normal bias in texels, and clamps casters in its
  ShadowCaster vertex stage; Bevy fits each cascade to its slice's
  bounding sphere, applies `depth_bias` and a texel-scaled
  `normal_bias` on the receiver, filters by 2 × 2 hardware PCF or
  Castaño's 13 taps, and emulates unclipped depth by clamping in the
  vertex stage on WebGL2. Ours is the common shape: the practical split
  (Godot's and Unity's numbers fall out of one blend), sphere-and-snap
  stability, pancaking (WebGL2 leaves no other way), both biases on the
  receiver as Bevy does — so neither needs a pipeline per light or
  touches the caster pass — the normal one scaled by the sine, the exact
  slope of a texel's error.
- **Not yet**: point and spot light shadows; blending between cascades (the seam is a step in
  sharpness); a fade knob (fixed at the last tenth); softer filters
  (Castaño's, PCSS) and a per-light filter quality; transparent
  coloured shadows; shadow resolution on the options screen (the
  options screen exposes no render setting yet — MSAA neither — and
  needs a channel from a tick to the renderer: 140b); a second sun's
  shadows. (The cascade debug view is built: stage 145, View ▸ Cascade
  debug view.)
