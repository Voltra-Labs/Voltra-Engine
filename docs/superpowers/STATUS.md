# 0.5 progress — where to pick up

Working file, beside the spec (`specs/0.5-3d.md`). Delete it with the
spec once 0.5 lands.

## Done (reviewed, tests green)

Stages 132–140 — see the README roadmap rows and each stage's decision
in ARCHITECTURE.md. Last full check, after stage 140's review fixes
(`068bfe4`): `cargo test --workspace` 3 343 passed, 14 ignored, 0
failed; `cargo clippy --workspace --all-targets -D warnings` clean;
`lights3d.mjs` and `shadows3d.mjs` pass on WebGPU and WebGL2.

## Stage 141 — image-based light: done, not yet cold-reviewed

All six items below are built (branch `feature/3d-141`): the scene's
`Background3D::Panorama` and `Ambient3D::FromSky`, the frame's `Skies`
(`fanalor-core/src/app/draw/world3d/skies.rs`), `radiance_size` in
`default.render.ron`, the inspector's modes, `fanalor-core/tests/sky3d.rs`
and `web/test/sky3d.mjs`, and the docs (ARCHITECTURE's stage 141
decision). Left: the cold review of `eb2b607..HEAD` against the spec.

### As it stood before (kept for the review)

Built and committed (compiles, its own tests pass, clippy clean on
render, assets and editor):

- **render** (`eb2b607` move-only, `defe92a`): `render3d/sky_light/` —
  `.hdr` decode to a `Panorama` (refused over 8192 × 4096 from the header,
  halved to the device's limit), SH9 irradiance on the CPU from a
  128-wide copy, the GGX-prefiltered specular cube by fragment passes,
  the split-sum BRDF table (CPU, 32², Rg16Float), group 0 gains the cube,
  table and sampler (12 of WebGL2's 16 textures), the light block the SH
  (6 784 bytes), the sky pipeline a panorama group;
  `Renderer` side in `renderer/sky3d.rs`. Tests: `headless_sky3d.rs`
  (BRDF table GPU = CPU and corners, the cube's mirror level the
  panorama and its roughest the irradiance, a chrome sphere's red/blue
  split, a rough metal's blur), `sky_light/brdf_table/tests.rs`,
  `irradiance.rs` (white sky constant within 1 %), `panorama/tests.rs`.
  The workspace `image` has `hdr`.
- **assets** (`HEAD`): `Panoramas` — loads through the funnel (native
  root or web pack) under a stable handle, refuses too-large with the
  reason, downsamples, reloads in place keeping the old pixels on a bad
  file; the browser lists `.hdr` as panoramas. 5 tests.

Not built yet (the rest of the spec's 141 checklist):

1. **scene**: `Environment3D::background: Panorama { path }` and an
   ambient `FromSky`, existing files loading unchanged, defaults not
   written; `lighting3d::gather` carrying the panorama handle.
2. **core**: load the panorama with the first 3D frame that names it,
   hand it to the renderer, hot reload swapping the lighting, a missing
   or unreadable one falling back to the gradient — warned once; the
   cube size in `default.render.ron` (256 native, 128 WebGL2), validated
   like `shadow_resolution`; Project Settings.
3. **editor**: the environment inspector's Panorama mode (a path field
   taking a dropped `.hdr`) and `FromSky`.
4. **tests**: hot reload swaps the lighting (engine level); the
   fallback warned once; a shipped scene (e.g. `scenes/sky3d.ron` with a
   small procedurally made `.hdr`) through `fanalor-core/tests/`; a web
   check on both backends added to CI and WEB.md.
5. **docs**: the stage 141 decision in ARCHITECTURE (after stage 140's;
   what Godot, Filament and Bevy do), strike "metals are dark (141)" in
   the Not-yet lists, the guide's "Skies and image-based light" and its
   Not yet, CHANGELOG, the README row's state.
6. **review**: a cold review of `eb2b607..HEAD` against the spec, as
   every stage has had; `sky_light/prefilter.rs` is 375 lines — split it
   (move-only) before it grows.

## After 141

Stage 142 (physical light units and exposure), then the rest of the
spec in order. Per stage: implementer → cold reviewer → fixes → docs.
Build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0`:
the container's disk is a fixed allowance and a full debug `target/`
filled it once.
