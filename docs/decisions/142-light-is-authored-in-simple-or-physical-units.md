# Light is authored in simple or physical units, and a 3D camera is exposed by EV100, fixed or adapted on the GPU (stage 142)

One stored number, two ways to read and type it, and a camera exposure
that only the physical way reads — Filament's photometric model, Godot
4's physical light units — so a project can switch at any time and no
file, and at the default exposure no pixel, changes.

- **The constant** (`render3d::PHOTOMETRIC_K`): **K = 1.2 · 2¹⁵ =
  39 321.6**, what an EV100 15 exposure maps to 1 (Filament's `exposure =
  1 / (1.2 · 2^EV100)`). Every stored `energy` is a photometric value over
  K: a `DirectionalLight3D`'s lux, a `PointLight3D`'s or `SpotLight3D`'s
  candela — lumens `4π` times that for a point, `π` times for a spot
  whatever its cone (Filament's decoupled spot) — and nits for an
  emissive surface and for a colour ambient (`fanalor_scene::Photometric`,
  `from_energy` / `to_energy` / `describe`, in `f64` so a value shown and
  typed back stores the same bits). 100 000 lux is an energy of 2.543.
- **The project's switch** (`default.render.ron`'s `light_units: Simple |
  Physical`, `fanalor_scene::LightUnits`, read into core's
  `RenderSettings`; no version bump, the field defaults). **It is never
  what is stored**: Simple shows `energy` as it is (Godot's unitless
  default) and exposes every camera at EV100 15; Physical shows lux,
  lumens and candela, nits, and reads each camera's exposure. So the
  shipped scenes are not migrated and nothing is breaking: they hold
  `energy` and keep it.
- **The sky's units.** A sky has no energy of its own yet (141 left
  `SkyLight3D::energy` as the environment's ambient energy, and the
  background draws at the file's radiance). Decided: **a sky's texel, or a
  background colour, is a luminance over K** — a panorama's 1.0 is
  39 322 nits, drawn under EV100 15 as 1.0, as before — so a background
  needs no conversion and is exposed like everything else. A **colour
  ambient's** `ambient_energy` is shown in Physical as the nits of a
  uniform white sky lighting that much; **`FromSky`'s** stays a unitless
  multiplier (shown "×"), since the sky's own luminance is in its file. A
  sky luminance of its own (Godot's `background_intensity` in nits,
  Unreal's sky light intensity) is **Not yet**.
- **`Camera3D::exposure: Exposure3D`** (`render3d::Exposure3D`, serde,
  unwritten at its default): `Manual { ev100 }`, default 15, or `Auto {
  min_ev100, max_ev100, compensation, speed_up, speed_down }` (defaults
  `Exposure3D::AUTO`: −2 to 18, 0, 3 and 1 EV a second — Bevy's speeds,
  faster out of the dark; a field left out of an `Auto` reads as its
  default). The light is multiplied by `2^(15 − EV100)`
  (`Exposure3D::scale`) before the curve, after bloom is added, with
  `post.exposure` still a linear multiplier on top. **EV100 is held in
  −20..40** (`Exposure3D::held`; the inspector's fields are ranged, and
  an exposure outside is a `problem()`), so no scale, bloom threshold or
  knee overflows. **A fixed exposure's scale is made on the CPU** and
  handed to the post pass: `exp2` of an integer is exact, so EV100 15 is
  bit for bit 1.0 and simple units multiply every pixel by one — the
  shader works the scale out only for an adapted EV100. `Camera3D::look(units)`
  answers `Exposure3D::SIMPLE` under simple units whatever the camera
  says; `Look3D` carries the exposure and the **eye**, the camera's
  entity bits (index and generation), which keys its adaptation.
- **Auto exposure on the GPU, no readback** (`render3d/exposure/`,
  `exposure3d.wgsl`, `renderer/exposure3d.rs`): after the 3D pass, a
  fragment pass meters the resolved picture into a 256² `Rgba16Float`
  level — each texel four bilinear taps of its share, `(w · log₂ L, w,
  dark w)` with `w` the centre weight (4 × at the centre to 1 × at the
  corners) times alpha, so an overlay's transparent background meters
  nothing, and `L` unpremultiplied (luminance / alpha) so its soft edge
  meters as the light it is, not darker. **A tap darker than the darkest
  scene the camera adapts to** — `log₂ L < min_ev100 − log₂(K · 100 /
  12.5) + compensation` (`AutoSettings::dark_log`), and black always —
  **weighs nothing in the average** and counts in the dark weight
  instead: forty per cent of black clear would otherwise aim about six EV
  too bright. A frame of nothing but dark aims at `min_ev100`. Then
  `fs_reduce` takes it by fours to 64², 16², 4², 1² (four bilinear
  taps on 2 × 2 corners average 4 × 4 texels). `fs_adapt` reads that 1 × 1
  and the eye's last exposure, aims at `log₂ L̄ + log₂(K · 100 / 12.5) −
  compensation` (Lagarde's `EV100 = log₂(L · S / K)`) within the range,
  and walks at most `speed_up` or `speed_down` EV a second of the frame
  (`Renderer::set_exposure_seconds`, the app's frame delta) into the other
  of two 1 × 1 targets (`AdaptedExposure3D`, ping-pong: GL cannot sample
  what it draws into). The tone curve's pass `textureLoad`s the latest at
  a new binding 4 — a black placeholder for a fixed exposure and for 2D.
  **EV100 is stored split**, a coarse eighth in red and the rest in green:
  one half float keeps 1/128 EV at EV 15, and a slow adaptation's
  per-frame step (0.3 EV/s at 60 Hz is 0.005) would round to nothing; the
  split keeps a thousandth. `AutoSettings::adapt` is the shader's walk on
  the CPU, number for number.
- **NaN and resets.** A tap whose luminance or alpha is not finite (tested
  by its bits — a compiler may fold `v != v`) weighs nothing; a frame that
  meters nothing keeps the last exposure; a last exposure that is not
  finite, unwritten (alpha 0) or reset jumps to the target; neither, 15
  within the range. **A cut** — an eye that did not adapt the frame
  before (a camera switched to, or back to) — starts over at what it
  meters; **a scene change** (`sweep_roots`, so a replace and a change
  over frames) calls `Renderer::reset_exposure`. An eye unused for two
  frames is let go. One eye drawn twice a frame (a texture shot and a
  screen shot) adapts once. Auto exposure on a device with no float 3D
  target (8 bits, light clipped at 1) is exposed at 15 within its range,
  said once.
- **Bloom's threshold** is in exposed light, fixed or adapted: the bloom
  uniform's `w` is a fixed exposure's `1 / scale` (exactly 1 at EV100 15),
  or 0 to make the prefilter `textureLoad` the eye's 1 × 1 and multiply
  threshold and knee by `2^(EV100 − 15)` there (bloom binding 3, a
  placeholder for 2D). The knee's and the brightness's epsilons move with
  it, so a dark exposure's small knee is not swamped; at a scale of 1
  they are what they were. A scene at EV100 17 blooms where it did at 15,
  and an adapted bright scene does not bloom from its stored light.
- **Eyes.** `Look3D::eye` defaults to 0 in `Look3D::NEUTRAL`, one eye
  shared by every shot that leaves it — the engine gives each camera its
  own (`eye_of`: index and generation). Adapting needs
  `Renderer::begin_frame` each frame: a renderer never told meters each
  shot afresh.
- **Editor**: Project Settings ▸ Render has a **light units** switch over
  the file's text — it rewrites the field's value, found at a field
  position of the settings struct with comments and strings skipped, or
  adds the field before that struct's own closing parenthesis, comments
  kept (`light_units::with_light_units`) — and saves at once, the one
  file it writes (`light_units::switch`); the inspector's labels and conversions follow the
  same frame (`ProjectLightUnits`, read again after any save of the file).
  Physical: a sun's **illuminance** in lx; a point's or spot's **flux** in
  lm and **intensity** in cd, either typed; a colour ambient's
  **luminance** in nt; a surface material's emissive **luminance** in nt.
  A field writes only when dragged or typed, and a value typed back as
  shown stores the same bits (`light_energy::stored`). `Camera3D` gains
  an **exposure** section — Manual with its EV100, Auto with its five
  numbers — greyed under simple units with why. The **game view** shows
  the game camera's exposure in its corner: a manual EV100 as set, an
  automatic one read back without waiting (`AdaptedExposure3D::readout`,
  a copy and `map_async` collected a frame or two later; the tone curve
  never waits for it), "EV100 15.0 (8-bit fallback)" where an automatic
  camera cannot adapt (`Renderer::auto_exposure_falls_back`), nothing once
  the camera is gone. A spot's lumens read **flux (decoupled)**, with why.
  The editor and the MCP tools read the units through core's
  `read_render_settings`, the engine's own reader.
- **MCP**: `scene_read` answers the project's `light_units` and, under
  Physical, each entity's `photometric` values by component (`"100000
  lx"`, `"800 lm (63.662 cd)"`, a colour ambient's nits). The glTF
  importer (143) converts `KHR_lights_punctual` through K.
- **What the engines do**: **Godot 4** has a project switch
  (`use_physical_light_units`) that adds `light_intensity_lux` /
  `_lumens` beside the unitless `light_energy` — two stored fields — and
  `CameraAttributesPhysical` (aperture, shutter, ISO, auto exposure by
  min/max sensitivity); its sky has `background_intensity` in nits.
  **Unreal** stores one intensity with a unit per light (candela, lumens,
  EV), exposure by EV100 with manual and eye-adaptation modes (a
  histogram, compute), its sky light a multiplier. **Bevy** is physical
  only: lux and lumens, `Exposure { ev100 }` (default 9.7, indoor) and
  `AutoExposure` (a compute histogram, `speed_brighten` 3, `speed_darken`
  1). Ours is Filament's constant behind Godot's switch, but **one stored
  field** rather than Godot's two, so switching is free and scenes do not
  diverge between modes; EV100 directly (Bevy's and Unreal's) rather than
  Godot's aperture/shutter/ISO, which a game rarely needs and EV100
  summarises; a mean of log luminance by fragment passes rather than a
  histogram, because WebGL2 has no compute.
- **Tests**: render — `exposure/tests.rs` (K at EV100 15, a sunlit grey card at
  EV100 15.48, the walk at its speed and holding, NaN kept out,
  problems), `exposure/adapted.rs` (the split keeps 10⁻³ EV),
  `exposure/uniform.rs`, `post/uniform.rs` (the fixed scale bit for bit
  1.0 at EV100 15, held at 40), a partial `Auto` read with its defaults,
  the range held and said,
  `tests/headless_exposure.rs` (EV100 16, 14, 17 at 0.25, 1, 0.125 of the
  light ±1/255; dark to bright within 0.1 EV of 3 EV up after a second and
  of the target after 2.5 s, still within 0.01 EV over two more seconds,
  falling 2 EV in two; a reset and a new eye start at their metering
  within 0.1; an eye drawn on frames 1–3, skipped on 4 and bright on 5
  lands on the bright metering within 0.1, not one step on, then walks
  1/30 EV a frame; a manual eye keeps no adaptation, and one turned manual
  is let go; half a frame black metered as the lit half alone within 0.15
  EV, an all-black frame at `min_ev100`; half a frame of NaN metered over
  the finite half within 0.15 EV, an all-NaN frame keeping the exposure
  within 0.01), `tests/headless_exposure_bloom.rs` (stored 1.0 past a
  0.8 threshold glows at EV100 15, not at 17; adapted to 0.104 it does
  not glow, with four EV of compensation it does — failing if the
  prefilter ignores the adapted exposure), `bloom/settings.rs` (threshold
  × exactly 1 at 15, ×4 at 17, finite at any EV); scene —
  `light_units.rs` (100 000 lx = 2.543, lumens/candela 4π and π, round
  trips to the bit), `camera3d.rs` (simple units expose at 15, the field
  unwritten at its default); core — `render_settings.rs` (`light_units`
  read, a bad word refused), `world3d/readout.rs`,
  `tests/light_units.rs` (every shipped 3D scene byte-identical between
  Simple and Physical, ±0/255; a camera at EV100 17 unchanged under
  Simple, darker under Physical). Against the past: the seven shipped 3D
  scenes were drawn headless at the 141 tip (ab3a5e32) and at 142, byte
  for byte identical — a one-off check, as frames differ between GPUs;
  what keeps it so is the exact 1.0 above. Editor — `light_units.rs`
  (the switch writes `default.render.ron` alone on a project of scenes, a
  refused save changes nothing), `light_units/rewrite.rs` (only the field,
  never the word in a comment, a block comment or a nested value),
  `light_energy.rs`, `camera3d_exposure.rs`; MCP — `photometric.rs`.
- **Not yet**: a sky's luminance of its own (above); a meter that sees
  every pixel — each 256² texel takes four bilinear taps, 16 source
  pixels, so a 1080p picture is metered from about half its pixels and a
  lone bright pixel can be missed (a mip chain of the picture, or more
  taps, would see them all); a histogram with percentile clipping
  (Unreal's, Bevy's: compute); a metering mask or spot metering; exposure
  by aperture, shutter and ISO, and depth of field or motion blur from
  them; a game forcing a cut on a teleport (a new eye, or a scene change,
  is the only reset); `editor_read`'s answer in physical units (the
  bridge answers it; `scene_read` does); light units in the options
  screen (a project setting, not a player's); auto exposure on the web's
  8-bit fallback.
