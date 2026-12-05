# A sky lights by nine harmonics and a cube prefiltered per roughness, made when its panorama loads (stage 141)

An equirectangular Radiance `.hdr` drawn as the sky and, with the ambient
taken from it, lighting the scene: the diffuse from its irradiance, the
specular from its reflection blurred per roughness — image-based light,
Filament's split sum, made when a panorama is first drawn, on hot reload
and when the cube size changes — and for a gradient that lights whenever
its colours change, so one animated every frame re-filters every frame.

- **The components** (`fanalor-scene`): `Background3D::Panorama { path }`
  (an `AssetPath`, so `Background3D` and `Environment3D` are no longer
  `Copy`) and `Environment3D::ambient: Ambient3D` — `Color([f32; 3])` or
  `FromSky`, Godot's `ambient_light_source` Color and Sky. The colour is
  written as the bare tuple every stage-137 to 140 file has: a private
  `#[serde(untagged)]` mirror (`(r, g, b)` or the word `FromSky`) that
  `Ambient3D` converts through, so old files load unchanged and the
  defaults stay unwritten (ron 0.12 reads a bare identifier inside an
  untagged enum as its unit variant — checked against the vendored
  source and pinned by `environment3d/tests.rs`). `ambient_light()`
  answers the uniform colour — for `FromSky` a `Color` background's
  colour — or `None`; `sky_ambient()` the energy the frame lights the sky
  by. `lighting3d::gather` carries both, the panorama's path in
  `Gathered3D::background` and the energy in `sky_ambient`; the frame
  does the rest, since only it has the device and the files.
- **The asset** (`fanalor-assets`): `Panoramas`, keyed by path under
  stable handles through the asset funnel (native root or web pack),
  infallible as `Textures` is — a file that will not load gets a handle
  holding the reason, said once when first asked for; one over 8192 ×
  4096 refused from its header; one past the device's
  `max_texture_dimension_2d` (2048 on WebGL2) halved as it loads; a
  reload swaps the pixels behind the handle and bumps its revision, and
  a reload that fails keeps the pixels there were. Decoded straight into
  the texels (`read_image` into `bytemuck::cast_slice_mut`), so the file's
  bytes and the pixels are not held twice; a web build refuses past
  `WEB_MAX_SIDE` (4096, twice WebGL2's limit) from the header, the page's
  memory being the ceiling. Held as `Arc<Panorama>` and let go after
  `UNNAMED_FRAMES_KEPT` (60) ticks without a `load` — a broken path keeps
  only its reason, so it is said once; the next `load` reads the file
  again under a new handle.
- **The render half** (`render3d/sky_light/`, `renderer/sky3d.rs`):
  `EnvironmentMap3D` is the panorama uploaded with its mips
  (`Rgba16Float`, filterable everywhere), its irradiance as nine SH
  coefficients projected on the CPU from the upload's own mip chain, at
  its first level 128 wide or less — one chain for both (on the web on
  the main thread), and its specular cube — `radiance_size`², mips down
  to 8² (`cube_mips`), each level's roughness `mip_roughness` — drawn by
  fragment passes, 128 GGX importance samples a texel with
  PDF-chosen source mips, from the panorama (a separate source texture)
  into the cube (a separate target): WebGL2 has no compute and GL cannot
  sample what it draws into. `Rgba16Float` where it can be drawn into,
  else 8 bits, clipped at 1 — said once. The split-sum BRDF table is
  made on the CPU once per renderer (32², `Rg16Float`). Group 0 gains
  the cube, the table and their sampler (12 of WebGL2's 16 textures with
  a custom surface's), the light block the SH (6 784 bytes); the sky
  pipeline a panorama group. A surface's specular is the cube at its
  roughness's level times `F0·A + B`, its diffuse the SH times the
  albedo, both with stage 137's `(1 − E)` energy compensation.
- **The frame** (`fanalor-core`, `world3d/skies.rs`, `sky_key.rs`,
  `from_sky.rs`): `Skies` makes the `Panoramas` store with the first 3D
  frame that draws or lights by a panorama (rooted at the asset root, at
  the device's limit; a shot whose camera clears to its own colour and
  whose ambient is not `FromSky` loads nothing) and a map per key — a
  panorama's path, or a gradient's colours' bits — made again when the
  cube size asked for changes or the watch reloads the file. A
  gradient's map is let go after 4 frames undrawn (a gradient dragged in
  the inspector makes one a frame; the texture pass and the screen pass
  of one frame both mark it). A panorama's is kept however long it goes
  undrawn — cutting between cameras or scenes on different panoramas
  filters none again — until the undrawn ones pass 256 MiB
  (`PANORAMA_MAPS_BUDGET`, `EnvironmentMap3D::bytes`), least recently
  drawn first; it outlives the store's pixels, which are read again only
  to make it again. Maps made on 3 frames running are said once (an
  animated gradient lit by `FromSky`). `Pass3D` keeps the frame group it
  bound before by map id, so two shots a frame on two maps swap groups
  instead of making one each. A panorama that will not load is drawn as
  `Background3D::DAYLIGHT`, which lights in its place; the warning is the
  store's, once. `ambient: FromSky` lights by the map's SH and cube for a
  panorama, and for a gradient by a 64 × 32 panorama made from it (the
  same work: `Panorama::from_gradient`); a `Color` background lights with
  its colour (the gather's), `Clear` with the camera's clear colour. The
  watch's change to a `.hdr` reaches `Skies::reload` (its map made again
  next frame); `default.render.ron`'s change, the cube size.
- **Settings**: `default.render.ron` gains `radiance_size:
  Option<u32>`, a power of two from 32 to 2048 (Godot's choices),
  checked as `shadow_resolution` is — by the engine and by Project
  Settings before saving. Left out it is the renderer's: 256 natively
  (Godot's default), 128 on a device short of WebGPU (WebGL2), a quarter
  of the prefilter's work and memory; past the device's limit, cut to it
  and said once. The shipped file leaves it out, so each backend gets
  its own.
- **Editor**: the environment's section picks the ambient — colour or
  from the sky — and offers a panorama background, set once its path is:
  typed, or a `.hdr` dropped from the asset browser (whose panorama tiles
  drag their path), anything else refused with a warning.
- **Tests**: render — `headless_sky3d.rs` (the BRDF table GPU = CPU and
  its corners within 0.01, the cube's mirror level the panorama and its
  roughest within 5 % of the irradiance, a chrome sphere's red/blue split
  on the right sides, a rough metal's blur), `brdf_table/tests.rs`,
  `irradiance.rs` (a white sky constant within 1 %), `panorama/tests.rs`
  (a 4096-wide file on a 2048 limit halved, a too-large file refused
  with the reason, an odd side's last texel folded in, a web build's
  refusal past 4096), `renderer/sky3d.rs` (256 compliant, 128 downlevel,
  a size past the limit cut and said once); assets —
  `panoramas/tests.rs` (a panorama unnamed for 60 ticks let go and read
  again, a broken one's reason kept); scene — `environment3d/tests.rs`
  (`FromSky` and a panorama read back, written exactly; a stage-139
  colour written as the bare tuple; a bad word refused as "expected (r,
  g, b) or FromSky"), `lighting3d/tests/environment.rs` (the path and energy
  carried, no uniform colour); core — `render_settings.rs`
  (`radiance_size` read, refused off the powers of two from 32 to 2048),
  `world3d/clear.rs`, `world3d/sky_key.rs`, `world3d/skies.rs` (maps
  made on frames running said once), and
  `fanalor-core/tests/sky3d.rs` through the shipped `scenes/sky3d.ron`:
  the sky and the ground at five pixels within 8 of
  255 of the panorama's texel along each ray; the chrome's top bluer
  than red by 60 and its bottom redder than blue by 60, each within 24
  of the panorama times its base colour along the mirrored ray; the
  chalk toward three normals within 16 of its SH diffuse (measured
  within 1); a red panorama written and reloaded turning the chalk, the
  chrome and the sky red (red over green and blue by 80) the next
  frame, the chalk within 16 of the new diffuse; a missing file said
  once over four frames, the daylight gradient drawn within 2 and
  lighting the chalk, and the file's arrival and reload mending it. Web: `sky3d.mjs` on WebGPU and WebGL2.
- **What the engines do**: Godot 4 renders its `Sky` — a
  `PanoramaSkyMaterial` among others — into a radiance cubemap of
  `radiance_size` (32 to 2048, default 256) whose roughness layers it
  filters by GGX importance sampling, again only when the sky changes
  (`process_mode`), the ambient from the sky's roughest light; ambient
  sources Background, Disabled, Color and Sky. Filament bakes offline:
  `cmgen` prefilters the specular cube by GGX importance sampling into
  its mips and projects the irradiance onto three bands of spherical
  harmonics; the split-sum DFG table is computed once. Bevy's
  `EnvironmentMapLight` takes a diffuse and a specular cubemap already
  filtered offline (KTX2); its run-time filtering uses compute shaders,
  which WebGL2 lacks. Ours is Filament's math — nine SH for the
  diffuse, a GGX cube and the split-sum table for the specular — made at
  load as Godot does rather than offline, because the engine has no
  import step and a hot reload must swap the light, and by fragment
  passes because WebGL2 has no compute.
- **Not yet**: rotating a panorama (Godot's `sky_rotation`); a sky's
  energy apart from the ambient's (the background draws at the file's
  radiance; exposure is stage 142's); procedural, physical or
  time-of-day skies; reflection probes — every mesh reflects the one
  sky, indoors too; the prefilter's sample count as a setting (128);
  the filtering on a worker in the browser; filtered maps cached on
  disk; occlusion of the sky's light (no SSAO); an 8-bit cube on a
  WebGL2 device without `EXT_color_buffer_float` clips reflections at 1;
  an animated gradient sky re-filters each frame (said once; light it by
  a colour ambient instead) — a cheaper path would project its SH alone
  and skip the cube. No bench suite: the per-frame cost is that re-filter,
  which only an animated gradient lit by `FromSky` pays.
