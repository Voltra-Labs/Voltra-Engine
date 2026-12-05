# A view's lights are one array; each instance is lit by the eight that matter most to it (stage 139)

"Lights, shadows and the environment", built for every light but the
shadows and the image-based sky. Forward with a per-object list, as
Godot's Mobile and Compatibility renderers do, because WebGL2 has no
storage buffers for a clustered grid; one path on every backend.

- **The components** (`fanalor-scene`): `PointLight3D` (Godot's
  `OmniLight3D`) and `SpotLight3D` (`color`, `energy`, `range` 5 m,
  `inner_angle` 30°/`outer_angle` 45° from the axis, up to 90°, glTF's
  angles), several `DirectionalLight3D`, and `layers` (every bit by
  default) on each; `MeshInstance3D::light_layers` (the first layer by
  default, a `Sprite2D`'s rule). A light shines down its entity's −Z from
  its world position; the range is metres, not scaled with the entity
  (Unity's and Godot's). Defaults are not written. `problem()` on each —
  a negative or non-finite colour, energy or range, a non-finite cone
  angle — is shown by the inspector and warned once by the frame, and the
  light lights nothing (a cone angle past 90°, below 0 or an inner past
  the outer is drawn clamped); one that gives nothing (energy 0, range 0, no layers) is
  skipped quietly. Shared colour/energy rules live in `light3d.rs`.
- **Falloff** (`render3d/lighting/falloff.rs`, `surface3d_light.wgsl`,
  number for number): Filament's `w / max(d², 1 cm²)` with the smooth
  window `w = (1 − (d²/r²)²)²` — zero at `range` with zero slope, finite at
  the light; a spot's cone is Filament's `saturate(cos·scale + offset)²`,
  scale and offset precomputed, a point light scale 0 and offset 1 so the
  shader has no branch. A spot's `energy` is its intensity whatever the
  cone (Filament's decoupled spot): widening lights more, not dimmer. The
  stored `energy` is the light units' (*Light units*): candela over K.
- **Gathering** (`lighting3d::gather`, per camera, per frame): directional
  lights sorted by entity; past `MAX_DIRECTIONAL` (4) the dimmest dropped.
  Point and spot lights whose reach sphere the view's frustum touches
  (`Frustum::intersects_sphere`); past `MAX_PUNCTUAL` (128) those
  mattering least to the eye — intensity over `1 + gap²`, the gap from
  the eye to the sphere — dropped. The kept lights go in **entity order**,
  so the array does not reshuffle as the camera turns. The camera's own
  `Environment3D` wins, else the world's (lowest index; the rest warned
  once), else the default.
- **The uniform** (`LightsUniform3D`, group 0 binding 1): counts, 4
  directional at 32 bytes (toward, colour × energy), 128 point/spot at
  **48 bytes** (position and `1/r²`, colour × energy and cone scale, axis
  and cone offset) — 6 288 bytes. A test holds it with 140's four
  cascades and 141's nine SH coefficients inside WebGL2's 16 KiB. A broken
  light keeps its slot, zeroed, so indices chosen for it stay valid.
- **The per-instance list** (`LightList3D`, `lighting3d::pick`,
  `DrawList3D::light`): each drawn instance's 8 point/spot lights by
  estimated contribution — intensity through the falloff at the nearest
  point of its world box, 0 outside range, cone (tested against the box's
  bounding sphere) or layers; ties to the lower entity, so the choice is
  stable frame to frame. Carried as eight `u8` indices and a bit per
  directional light (the layers' answer for the suns) in one `Uint32x3`
  instance attribute, so lights never split an instanced draw. An
  instance reached by more than 8 is counted; the frame warns once a
  session with the count and the most reached. Past 65 536
  instance × light pairs the choosing runs on the job pool, in chunks of
  at least 256 instances.
- **The environment** (`Environment3D`, `frame_uniform.rs`,
  `environment3d.wgsl`): `ambient × ambient_energy`; `background: Clear |
  Color | Gradient { top, horizon, bottom }` — `Clear` the camera's clear
  as before, `Color` the clear, `Gradient` a sky linear in the elevation
  angle, drawn by `sky3d.wgsl` as one triangle at depth 0 (the far plane,
  reversed Z) tested `GreaterEqual` without writing, after the opaque and
  masked draws and before the blended — so it lands only where nothing
  was drawn, per sample under MSAA, and blends sit over it. An overlay
  shot draws no sky (it would hide what is under it). **Fog**: Filament's
  height fog, `density · e^(−falloff·(y − height))` integrated exactly
  along the eye ray, `1 − e^(−∫)`; `falloff` 0 is distance fog;
  `sky_tint` mixes in the sky along the eye ray (Godot's aerial
  perspective, a flat background counting as a one-colour sky). Applied
  in `surface_color` to lit and unlit surfaces alike, before the light
  cap; not to the sky.
- **Editor**: Create ▸ 3D ▸ Point Light and Spot Light; inspector
  sections for both, the directional's layers, a mesh's light layers, and
  `Environment3D`'s ambient energy, background (a gradient starts from
  `Background3D::DAYLIGHT`, Godot's procedural sky colours) and fog.
- **Tests**: `headless_lights3d.rs` — a point light's falloff within 2/255
  of the CPU and zero at its range, finite on the surface; a spot's cone
  whole within the inner angle and dark past the outer (±1°); two suns
  adding and an instance's bits choosing between them; an instance lit by
  the lights its list names and no other; fog by distance and height and
  tinted by the sky; the sky behind geometry only and under a blend, at 1
  and 4 samples; every kind at once inside the budget.
  `lighting3d/tests.rs` — suns down −Z, five dropped to four by
  brightness; reach culling; 129 in view dropped by the eye's weight;
  nine on a mesh keep the eight brightest; the choice stable as the
  camera moves, ties to the lower entity; layers, reach and cones bound
  it; the camera's environment wins. `world3d/lights.rs` — each cap said
  once with its count. `fanalor-core/tests/lights3d.rs` — the shipped
  `scenes/lights3d.ron` (dusk: three coloured lamps on a wall, a spot's
  cone on the floor, two suns, a gradient sky, pillars receding into fog,
  a sphere ringed by ten small lamps): the lamps' colours, the cone, the
  sky, the farthest pillar faded into it, the crowded sphere lit by its eight (despawning the dimmest
  changes none of its pixels), each sun adding to the floor. Web:
  `lights3d.mjs` on WebGPU and WebGL2, in CI — the three lamps' glows
  and the sky in the native frame's colours, the same counts on both.
- **Bench** (`lights3d`, release, this container): 128 lights, 2 000
  visible instances, gather and pick:

  | Benchmark | Median |
  | --- | --- |
  | `lights3d/pick/128x2k` | 1.04 ms |
  | `lights3d/pick-jobs/128x2k` | 0.47 ms |

- **What the engines do**: Godot's Forward+ clusters lights, its Mobile
  and Compatibility renderers give each object 8 omni and 8 spot lights
  chosen on the CPU; Unity's URP Forward caps per-object lights at 8
  (Forward+ clusters); Bevy clusters on every backend, binning on the
  CPU and fitting the cluster data into uniforms on WebGL2. Ours is Godot's Mobile shape with one budget of 8 for
  point and spot together; the array's layout is the one a clustered
  lookup would index, so Forward+ for WebGPU/native can come later beside
  it when a measured scene needs more than 8 lights on one mesh.
- **Not yet**: clustered forward; ~~shadows~~ (built in 140); ~~a panorama sky and
  image-based light~~ (built in 141); ~~physical units and exposure~~ (built in 142); a light's
  gizmo (its range, its cone) in the 3D view (147); volumetric fog; light
  cookies; area lights.
