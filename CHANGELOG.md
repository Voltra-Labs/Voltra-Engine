# Changelog

All notable changes, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/) — before 1.0, a minor version may
break the API.

## [Unreleased]

0.5 adds 3D beside 2D (`docs/superpowers/specs/0.5-3d.md`). Notes kept as
stages land, for the 0.5 entry.

### Breaking
- **3D exposure API** (stage 142): `Camera3D::look` takes the project's
  `LightUnits`; `Look3D` gains `exposure` and `eye` (a struct literal
  needs `..Look3D::NEUTRAL`); `PostPass::record_as` and `BloomPass::add`
  take an `Exposed` (`Exposed::SIMPLE` for what they did). No scene or
  file format changes.
- **Paired names** (stage 132): `Transform`, the scene's `Camera`,
  `Sprite`, `RigidBody`, `Collider` and `WorldTransforms` are
  `Transform2D`, `Camera2D`, `Sprite2D`, `RigidBody2D`, `Collider2D` and
  `WorldTransforms2D`; the hierarchy's `world_matrix`, `world_transform`,
  `set_world_transform` and `parent_matrix` end in `_2d`; in
  `fanalor-render`, `Camera2D` is `View2D`, `Vertex` `Vertex2D`, `Mesh`
  `Mesh2D`. The old names compile for 0.5 with a deprecation warning
  (`View2D`'s excepted) and go in 0.6. Clip properties
  `Translation2D`/`Rotation2D`/`Scale2D` and
  `PointLight2DColor`/`Intensity`/`Radius` read their old names too.
- **Scene format version 2**: components under their new names. A
  version 1 scene, prefab or clip still loads, renamed as it is read
  (overrides included); `cargo xtask migrate [--check]` rewrites a project.
  A 0.4 file holding a game's own component under a name 0.5 gives the
  engine (`Sprite2D`, …) is refused with a message to rename it.
- **Replication wire version 4**: the schema sends the new names, so a 0.4
  peer is refused at the handshake instead of connecting and matching no
  transform.
- **Replication wire version 5** (stage 134): `Transform3D` replicates,
  interpolated, by default, so a peer of the version before is refused
  rather than leaving every 3D entity where it spawned.
  `set_interest_points` takes any iterator of `Vec2`s, `Vec3`s or
  `InterestPoint`s — a non-empty `vec![Vec2]` compiles as before, but an
  empty `vec![]` no longer infers a type: call `clear_interest_points`.
  `interest_points` answers `InterestPoint`s; `InterestGrid::relevant`
  takes `InterestPoint`s.
- **A component name registered twice is refused**: the first type keeps
  it, the second is not registered, an error is logged, and
  `ComponentRegistry::refused` lists it.
- **A material file has a domain** (stage 137): `MaterialFile` gains
  `domain` (`Sprite`, the default, or `Surface`) and `standard`, and its
  `shader` may be empty; `Material` gains `domain` and `surface`. Every
  `.material.ron` written before still loads as the sprite material it
  was; code building a `MaterialFile` or `Material` field by field names
  the new fields (`MaterialFile::surface` makes a surface material).
- **Custom surface materials** (stage 138): `MaterialFile` gains
  `textures` and `lighting`, and a surface material may name a `shader`;
  `SurfaceSource` and `SurfaceTexturePaths` gain `custom`;
  `Material::build_surface` takes the shader's path and text;
  `Material::surface` answers a broken custom surface's standard block
  (its `error` still set). `SurfaceMaterial3D::new` and `is_current` take
  the custom shading (`None` for a standard surface),
  `SurfaceTextures` gains `custom`, `SurfaceKey` gains `shader` and
  `vertex`, `Scene3D` gains `time` and `FrameUniform3D::new` takes it.
  The file watch now reports `.wgsl` files, so editing a sprite or
  surface material's shader on disk reloads it.
- **GPU errors no scope catches are logged, not a panic** (stage 138
  review): `GpuContext::uncaptured_errors` counts them. A custom surface
  shader the GPU refuses draws its material's standard block.
  `SurfaceBank::prepare` takes the shader's `Arc`, and the bank keeps a
  custom shader while a material holds it. `CustomTexturePath::path` is
  an `Option` (a texture named with no image yet). A sprite material's
  uniform struct is declared 16-byte aligned, so one of a single `f32` or
  `vec2` runs on WebGL2.
- **A sprite material the GPU refuses draws plainly** (stage 138
  review): its pipelines are made in a validation scope, so a shader
  WebGPU's compiler refuses no longer invalidates the sprite pass.
  `material::validate` also refuses an `override` and what WebGL2 cannot
  run. `MaterialBank::is_refused` says which.
- **A headless device in a debug build panics on an uncaptured GPU
  error** after logging it (stage 138 re-review), so an engine bug fails
  its test; windowed and release, it is logged and counted. Distinct
  messages said are capped at 64.

- **Point and spot lights, several suns, sky and fog** (stage 139):
  every `DirectionalLight3D` now lights (up to four a view), not only the
  lowest entity's; `PointLight3D` and `SpotLight3D` are new, each mesh lit
  by the eight that matter most to it; every light has `layers` and
  `MeshInstance3D` `light_layers`. `Environment3D` gains `ambient_energy`,
  `background` (`Clear`, `Color`, `Gradient`) and `fog`. In
  `fanalor-render`, `Lighting3D::directional` is a `Vec` and gains
  `punctual`, `sky` and `fog`; `Instance3D` gains `lights` (a `Uint32x3`
  attribute at location 11); the frame's lights are a second uniform,
  `LightsUniform3D`, at group 0 binding 1, and `FrameUniform3D::new` takes
  the clear colour. `lighting3d::gather` answers a
  `Gathered3D`, and `DrawList3D::light` gives each instance its list.
- **Directional shadows, cascaded** (stage 140): `DirectionalLight3D`
  gains `shadows: Option<Shadows3D>` and `MeshInstance3D` `cast_shadows`
  and `receive_shadows` (true), so a struct literal of either needs the
  new fields; `default.render.ron` gains `shadow_resolution` (2048). In
  `fanalor-render`, `Lighting3D` gains `shadow` (`ShadowCascades3D`) and
  `Scene3D` `casters` (`ShadowCasters3D::NONE` for none); group 0 of the
  surface pipelines gains the shadow map and its comparison sampler
  (bindings 2 and 3), `LightsUniform3D` the cascades (6 624 bytes);
  `SurfacePass` gains `Shadow`; the third word of `Instance3D::lights`
  carries `RECEIVES_SHADOWS` above the directional bits.
  `Gathered3D` gains `shadow`, `unshadowed` and `shadow_problems`, and
  `DrawList3D` the casters.
- **Image-based light from an HDR sky** (stage 141): `Environment3D`'s
  `background` gains `Panorama(path: Path(...))`, an equirectangular Radiance
  `.hdr` drawn as the sky, and its `ambient` is an `Ambient3D` —
  `Color((r, g, b))`, written as the bare tuple every older file has, or
  `FromSky`, which lights by the background: a panorama's or gradient's
  irradiance (nine SH coefficients) and reflections (a GGX-prefiltered
  cube and a split-sum table), so metals reflect the sky. Read with the
  first frame that names it and on hot reload; missing or unreadable, the
  daylight gradient stands in, said once. `Environment3D` and
  `Background3D` are no longer `Copy`; `Environment3D::ambient_light`
  answers an `Option`. `default.render.ron` gains `radiance_size`
  (256 natively, 128 on WebGL2 when left out). In `fanalor-render`,
  `Lighting3D` gains `sky_light` and `Sky3D::Panorama`, `Scene3D`
  `environment` (`Renderer::environment_map` makes one); group 0 gains
  the cube, the BRDF table and their sampler, the light block the SH
  (6 784 bytes). `fanalor-assets` gains `Panoramas`; `Gathered3D` gains
  `sky_ambient`. The workspace `image` gains `hdr`.

- **Physical light units and exposure** (stage 142): `default.render.ron`
  gains `light_units: Simple | Physical` (Simple by default). It changes
  only how lights are shown and typed — a light, environment or material
  still stores `energy`, the photometric value over K = 1.2 · 2¹⁵ — so no
  scene is migrated and switching changes no pixel. Under Physical the
  inspector shows lux, lumens and candela, nits, and reads
  `Camera3D::exposure`: `Manual { ev100 }` (15 by default, unwritten) or
  `Auto { min_ev100, max_ev100, compensation, speed_up, speed_down }`,
  metered and adapted on the GPU — black left out of the meter, bloom's
  threshold following the exposure, EV100 held in −20..40, a field left
  out of an `Auto` read as its default. Project Settings ▸ Render has the
  switch; the game view shows the EV100; the MCP's `scene_read` answers
  `light_units` and each light's `photometric` value. In `fanalor-render`,
  `Look3D` gains `exposure` and `eye`, `PostPass::record_as` an
  `Exposed`, and the renderer `set_exposure_seconds`, `reset_exposure`,
  `exposure_readout`, `read_exposure_now` and `auto_exposure_falls_back`;
  `Camera3D::look` takes the project's `LightUnits`; core exports
  `read_render_settings`. Simple units draw every shipped 3D scene byte
  for byte as 141 did. `scenes/lights3d.ron` and `shadows3d.ron` are
  rewritten as `cargo xtask migrate` writes them (numbers only).
- **`fanalor-physics` is `fanalor-physics2d`** (stage 148): the crate, its
  path and `fanalor_physics::` are renamed, and its dimensioned types end
  in `2D` — `PhysicsWorld2D`, `CollisionEvent2D`, `Contact2D`,
  `RayHit2D`, `ShapeHit2D`, `PoseHistory2D`, `Rewound2D`, `Slide2D`. The
  old type names compile for 0.5 with a deprecation warning, in
  `fanalor_physics2d` and in `fanalor_core`'s re-exports; a manifest
  naming `fanalor-physics` must name `fanalor-physics2d`.
- **3D rigid bodies** (stage 148): `RigidBody3D` and `Collider3D` (sphere,
  box, capsule, cylinder, convex hull, triangle mesh) in `fanalor-scene`,
  registered, inspected and saved; the new `fanalor-physics3d` steps them
  in core's fixed tick after 2D, only while a 3D body exists, with
  `PhysicsMaterial`'s friction and restitution. `App` gains `gravity_3d`,
  `physics_3d` and `physics_3d_mut`. A body — 2D or 3D — may now have
  children that take no part in physics (they follow it); a body or a
  collider is still refused as a child, and `HierarchyError::PhysicsBody`
  says "a body or a collider cannot be a child".
  `PhysicsWorld3D::step_on` steps on a caller's job pool (core hands it
  the 3D draw list's), `steps()` counts steps since the last reset, and
  `Headless::physics_3d` reads the world. An entity whose transform cannot
  be a world pose (parented, missing, non-finite, a zero rotation) is left
  out with one warning; a non-finite velocity starts from rest.
- **3D compounds, sleep and events** (stage 149):
  `ColliderShape3D::Mesh` gains `convex` (serde default false: files
  load unchanged; a struct literal or pattern names it).
  `hierarchy::takes_part_in_physics` is `must_be_root` and lets a
  `Collider3D` be a child; `HierarchyError::PhysicsBody` says "a body, or
  a 2D collider, cannot be a child". `Touch` lives in `fanalor-scene`
  (`fanalor_physics2d::Touch` and `fanalor_core::Touch` still name it),
  and so does `SleepParams` (`fanalor_physics2d::SleepParams` and
  `fanalor_physics3d::SleepParams` still name it).
  In `fanalor-physics3d`: `step` returns `Stepped`, `Narrow::collide`
  `Collided`, `SolverBodies::gather` and `mass::of` take the step's sleep
  and a body's colliders, `Placed` loses `offset` for `owner`, `frame`,
  `local`, `sensor`, `layers` and `material`, `Contact3D` gains `body_a`,
  `body_b`, `friction` and `restitution`, and `ShapeError::MeshFile` is
  `NotLoaded`. `UiFrame::mesh_bounds` is `UiFrame::meshes()`.

### Added
- **3D compounds, sleeping, layers, sensors and events** (stage 149): a
  `Collider3D` on a body's descendant is part of that body — mass and
  inertia summed — and one with no body above it is static where the
  hierarchy puts it. Bodies at rest sleep by island (`can_sleep`,
  `SleepParams`) and wake when disturbed. `CollisionLayers` and `Sensor`
  filter 3D pairs as they do 2D's. `Tick::events_3d` hands games
  `CollisionEvent3D`s, once per begin and end, naming bodies, static
  colliders and sensors. A model's `colliders: Convex | Mesh` import
  setting gives each of its meshes a collider, loaded before the step
  that needs it. The editor inspects it all, draws the selection's
  colliders as wireframes in the 3D view, and play mode's Stop restores
  a simulated 3D compound.
- **glTF models** (stage 143): a new crate, `fanalor-gltf`, reads `.gltf`
  and `.glb` from bytes into engine-neutral model data — every accessor
  range checked, counts capped and every vertex, index, buffer byte and
  embedded image charged against a running total, URIs confined to the
  asset root, a file
  requiring Draco, meshopt, KTX2/BasisU or WebP refused by name, flat
  normals and MikkTSpace tangents made when missing. `fanalor-assets`
  gains `Models`: a model's primitives go into `Meshes`, its materials
  into `Materials` as surface materials and its images into `Textures`,
  each under a sub-asset path (`models/crate.glb#Mesh0/Primitive0`,
  `#Material0`, `#Image0`) a `MeshInstance3D` names; loaded on demand,
  natively and from the web build's pack, and hot reloaded under the
  handles they had (`.gltf`, `.glb` and `.bin` are watched).
  `Meshes::insert_file`/`remove_file`, `Materials::insert_surface`,
  `Textures::provide`; textures read JPEG as well as PNG
  (`fanalor_render::texture::decode_image`; the workspace `image` gains
  `jpeg`, and `TEXTURE_EXTENSIONS` lists `jpg` and `jpeg`). An image is
  refused from its header when a side is 0 or over the device's limit
  (`decode_image_within`, `TextureError::Size`), before its pixels are
  decoded. `fs::read_at_most` reads a file refused from its size first;
  `AssetWatcher::also_watch` passes on a file a model names whatever its
  extension. Guide chapter 14.
- **Models in scenes** (stage 144): a `.gltf`/`.glb` is a prefab the
  store generates from the file (`fanalor_scene::model`): a root named
  after the file, one entity per node with its `Name`, `Transform3D`,
  `MeshInstance3D` (a child per further primitive), `KHR_lights_punctual`
  light (through K) and camera (inactive); record ids from node paths
  (`Car/Wheel[1]`), instance ids `SceneId::derived` from the root. An
  instance follows re-imports keeping its overrides; a renamed node's
  lost overrides are reported (`SyncReport::lost`, `LostOverride`).
  Import settings beside the model (`fanalor_assets::ModelImport`,
  `crate.glb.import.ron`: `scale`, `materials` by name, `colliders`
  stored for stage 149) re-sync every instance when saved;
  `watch::is_model_import`. `fanalor_gltf::outline` reads a file's tree
  without its buffers; `fanalor_assets::read_outline`; `Models::unload`
  and `paths`, and a scene change lets go of models no instance names.
  `prefab::apply`/`write` refuse a model (`WriteError::Model`). Editor:
  `EntryKind::Model` and `ModelImport` in the asset browser, a model's
  tile drawn whole (`UiFrame::model_preview`), Instantiate at the
  origin, `t:model`, import settings in the inspector on an instance's
  root. `GltfBuilder::add_top_level_json` in the testkit. Hardened after
  review: record ids hash the parent's id and the segment
  (`record_path::child_id`, `root_id`, `import_id`), an empty name is
  `Node`, colliding records refuse the file; the import scale lives on
  an `Import` record (`model::IMPORT_NAME`) and scales light ranges and
  camera planes; `Limits::node_depth` (512) and `node_name_bytes` (1024);
  rotations made unit; `glb_json_range`, `GLB_HEAD_BYTES` and
  `fs::read_range`, so an outline reads a GLB's JSON chunk only;
  `model::write_import` (atomic) replaces `ModelImport::write`
  (`ModelImport::file_text`); `Models::dependencies_of`; a sync reports
  every lost override; thumbnails two a frame, redrawn per file, their
  models let go; the inspector's draft follows the disk, and a Save of
  import settings is not an undo entry.
- **The editor's 3D view** (stage 145): a `2D | 3D` switch in the
  toolbar, remembered per scene in `.fanalor/editor-state.ron` (with
  `editor.ron`'s `default_view`); a camera that flies, orbits, pans,
  dollies, frames with F, looks along an axis (numpad or the axis
  widget) and turns orthographic; a ground grid; a preview sun and sky
  where the scene has none, never saved; View ▸ Cascade debug view. The
  bridge gains `view_camera_3d` (MCP `editor_view_camera_3d`) and
  `status` a `view`. In `fanalor-render`, `Scene3D` gains `overlay`
  (`Overlay3D::NONE` for none: a grid, the cascade tint); in
  `fanalor-scene`, `lighting3d::gather_for` takes an optional camera and
  `Gathered3D::with_preview` adds the preview light; in `fanalor-core`,
  `UiFrame::show_view_3d` asks for the editor's view (`EditorView3D`).
- **Picking and placing in the 3D view** (stage 146): a click selects
  what is drawn under the pointer through a GPU ID pass (Ctrl toggles,
  Shift adds), lights, cameras and sound sources have clickable icons, a
  left drag draws a box that takes in what lies wholly inside it, a
  prefab or a glTF model (an instance, as 144's Instantiate makes) dropped
  from the browser lands on the surface under the pointer (or the ground), and the selection is outlined. In `fanalor-render`,
  `SurfacePass` gains `Id`, composed surface shaders `vs_id`, `fs_id` and
  `fs_id_cutout` (`SURFACE_ENTRIES` is seven), and `Renderer` gains
  `pick_3d`, `picked_3d` (a `PickLost` when a readback fails) and
  `outline_3d` (`render3d::pick`; `SurfaceBank::id` takes the target
  format); in `fanalor-scene`, `DrawList3D` gains `entities`; in
  `fanalor-assets`, `Meshes::bounds_of`; in `fanalor-core`,
  `EditorView3D` gains `picks` and `selection` (and is no longer
  `Copy`), and `UiFrame` `take_picked_3d` (every answer come back) and
  `mesh_bounds`.
- **Gizmos in the 3D view** (stage 147): move (an arrow per axis, a
  square per plane, a screen-plane centre), rotate (a ring per axis, a
  view ring, a free trackball inside) and scale (an arm per axis, a
  uniform centre), the same size on screen at any distance; an axis seen
  end-on fades and cannot be grabbed. Global/Local and Pivot/Centre in
  the toolbar; snapping as in 2D, Ctrl flipping it; a multi-selection
  moves as a group, children through their local values, one undo a
  drag; Escape mid-drag puts everything back (in the 2D view too). Selected cameras show their frustum, lights their range, cone or
  direction, sound sources their range; a selected `Camera3D` shows its
  picture in an inset. A turn shows its angles in the inspector as it
  goes, and the 3D lights' fields show a mixed selection. The bridge's
  `drag` takes 3D points with an `axis` and a `space`
  (`fanalor-bridge::DragPoint`), and `camera_inset` answers the inset's
  picture. In `fanalor-core`, `EditorView3D` gains `inset`
  (`CameraInset3D`) and `UiFrame` `view_3d_inset` and
  `capture_view_3d_inset`.
- The public site (`website/`): guide, changelog, roadmap, contributing, in
  English and Spanish, with `platformer`, `breakout` and `dodge` playable
  in the page; deployed to GitHub Pages at `fanalor.dev/Fanalor-Engine/`.
- The sample games restart: `R` in `platformer` (and a respawn after a
  fall), a new round in `dodge`, a new level in `breakout`, whose ball now
  waits on the paddle until launched.

### Changed
- Renamed the project from Voltra to Fanalor. Crates are `fanalor-*`,
  binaries follow them, and the public site is
  <https://fanalor-labs.github.io/Fanalor-Engine/>. Environment variables
  are `FANALOR_ASSET_ROOT`, `FANALOR_SAVE_DIR`, `FANALOR_KEEP_SCRATCH` and
  `FANALOR_BLESS`. The git tag `v0-cpp-final` is unchanged, and LAN
  discovery packets still start with the magic `VLDS`.
- `docs/ARCHITECTURE.md` is split: it keeps the principles, layers and
  frame and indexes `docs/decisions/` (one decision per file, the 3D design
  in `3d-overview.md`) and `docs/api-notes/` (one file per library).

### Fixed
- The web player focuses its canvas on a click, and the arrow keys and
  Space no longer scroll the page around it.

Found by a pass on Windows with a real GPU (stage 131a):
- A process opening wgpu devices from several threads could deadlock in
  NVIDIA's drivers; devices now open one at a time.
- `Game::start` in a game's own binary ran before its starting scene was
  loaded; the scene now opens before the first tick.
- The editor's hierarchy, and deleting or copying a parent, were quadratic
  in its children (7 s a frame for a parent of 100k).
- RON files saved on Windows had CRLF line ends.
- Seven editor icons showed as empty boxes.
- The web page logged a `favicon.ico` 404 in desktop browsers.
- `cargo xtask guide` ran WSL's bash on Windows.

## [0.4.0] — 2026-11-27

0.4 closes, stage by stage (119–131), the gaps the decisions
(`docs/decisions/`) listed under each subsystem's "Not yet" that a game author hits first.
Every stage is a row in the README's roadmap and a decision in
`docs/decisions/`; the guide (`docs/guide/`) covers each from a
user's side. 3D is not part of it: it comes next, with a plan of its own.

### 2D
- **Animation:** animator transitions crossfade over a `duration`, an
  interrupted fade fading on from what shows, and `exit_time` counts
  loops; blend trees (`Blend1D`, `Blend2D` simple directional) whose
  clips play in step; animator layers with masks, a weight a game can
  change, and override or additive blending. Clips are sampled apart
  from writing, so every mix goes through one N-input blend.
- **Timeline:** record mode keys what is edited under the previewing
  player; keys copied, cut and pasted at the playhead; the clip's own
  undo history.
- **Physics:** wheel, prismatic and mouse joints, a revolute's return
  spring, and `break_force` / `break_torque` on every joint, reported
  once through `Tick::broken_joints`. In play the editor drags bodies
  with a mouse joint. Characters push dynamic bodies (`push_force`),
  keep their speed on slopes, and turn with a turning floor;
  `Tick::gravity` for games moving them.
- **Camera:** the view turns with its camera's entity — culling,
  picking, parallax and the editor's viewport included; `CameraShake`
  turns too (`max_angle`) and moves only the view; `CameraFollow2D`
  frames several targets and zooms to fit them, its dead zone and bounds
  drawn in the viewport.
- **Editor:** the inspector edits the fields a selection shares, a field
  that differs shown mixed and an edit writing only that field, as one
  undo step; duplicates and pastes are numbered `Name (1)`, `Name (2)`.
- **Prefabs:** variants (a prefab that is another with overrides,
  "Create variant" in the asset browser); a prefab inside another follows
  its own file without the outer one being saved again; a prefab that
  would hold itself is refused before saving.
- `games/platformer`'s walker is a `CharacterBody2D` that pushes crates
  and climbs a hill; the `character` example blends idle, walk and run
  by speed with a landing squash on an additive layer.

### Networking
- **Interest management:** each client is sent what is within a radius
  of what it watches (its own entities, or points the game sets),
  answered by a grid rebuilt each tick, with hysteresis; always-relevant
  entities and a radius per entity. The Network window shows each
  client's relevant entities.
- **Lag compensation:** `LagCompensated` colliders' poses are kept for a
  second; `tick.net.rewound` answers ray, cast, point and overlap queries
  as the shooter saw them, bounded by that player's measured lag and
  `LagCompensation::max_rewind`. The arena's zap uses it.
- **Lobby and LAN discovery:** a server-held lobby (names, slots, ready,
  a host who starts, late joiners refused or let in), its own channel,
  replication only to its players; LAN servers found by a UDP probe
  (native only — the web joins by address). A lobby screen prefab in
  every `cargo xtask new-game`; the arena readies up in it before its
  match; `fanalor-server` gains `--lobby` and the discovery flags.
- **Wire:** the replication wire is versioned in the handshake
  (`REPLICATION_WIRE_VERSION` 3); a 0.3 peer is refused with
  `ProtocolMismatch` at connect.

### Fixed
- A networked build opened its level — first or changed to, with
  `load_scene` or `change_scene` — under fresh ids, so no client entity
  was the server's: the arena's coin had no sprite and its bot stood
  still. With replication on, the level keeps its file's ids; a client
  sets the level's replicated records aside — on `load_scene` as on
  `change_scene` — and spawns the server's copy of each from them when it
  arrives, so a coin keeps its sprite and one the server no longer has
  (taken) stays gone. A copy a change swept early is asked for again
  until it arrives — once a round trip, so a lost ask is not the end of
  it — and the server answers an ask for one it no longer has with a
  despawn.
  `ReplicaStats::level_waiting` counts what is set aside apart from
  `out_of_interest`.
- A level reloaded under its ids no longer spawns a twin of a
  `Persistent` entity it holds.
- A region unloading on a replication client let go of every entity the
  first snapshot swept, not only its own; a region now notes its
  replicated ids as each spawns, and a scene replaced lets go of the old
  level's unsent entries.
- The MCP `run_scene` screenshot drew HUD buttons unlaid out; the run now
  lays the HUD out on the shot's size, or on `WindowConfig::default()`'s.
- Test scratch folders are removed when their test ends, and those of
  ended processes swept — never one under a minute old
  (`FANALOR_KEEP_SCRATCH` keeps them).
- The new microsecond benchmarks (`keyframes/sample`, `keyframes/blend`,
  `lag/*`, `interest/grid`) take three times the samples
  (`Config::steady`) and keep their limits; only
  `interest/server-frame-without` went from 15 to 20 %.

## [0.3.0] — 2026-11-24

The plan split this into 0.2 (2D polish, stages 88–110) and 0.3
(networking, 111–118); both landed together, so they ship as one release.
Every stage is a row in the README's roadmap and a decision in
`docs/decisions/`; the guide (`docs/guide/`) covers each from a
user's side.

### 2D polish
- **Options and windows:** rebound controls saved on every platform, the
  web included; fullscreen, window size, vsync and monitor modes from a
  tick; a reusable options screen (display, audio, rebinding) that new
  games get from `cargo xtask new-game`.
- **Text:** shaped with HarfBuzz (`rustybuzz`) — ligatures, Arabic,
  Devanagari — with a fallback font chain per language, bidirectional
  order, Unicode line breaking, and rich text markup (`[b]`, `[color]`,
  `[size]`, `[font]`, `[icon]`).
- **UI:** dropdowns, tooltips, tabs, and themes (`.theme.ron`) swapped at
  run time.
- **Assets and levels:** a texture packer (`cargo xtask pack-atlas`, also in
  the editor) with trimmed regions and pivots; an atlas editor; a tile
  palette with stamps, rotation, flood fill and an eyedropper; per-tile
  collision shapes (slopes, halves, polygons) and custom data.
- **Effects and animation:** particles with curves, gradients, emitter
  shapes, spin and flipbooks on CPU and GPU, edited live; `Line2D`,
  `Polygon2D` and `Trail2D`; 2D bones with two-bone IK; skinned sprite
  meshes with painted weights.
- **Audio:** streamed clips with loop points, equal-power music
  crossfades, and bus effects — filters, delay, reverb, ducking — laid out
  in `default.buses.ron`.
- **Editor:** prefab edit mode, and search in the hierarchy and assets
  with Unity's `t:` syntax.
- **Scale:** a benchmark suite (`fanalor-bench`, `cargo xtask bench`) with a
  regression check in CI, the optimisations it pointed at, and big worlds
  streamed by region around anchors, with loading screens.

### Networking
- **`fanalor-net`:** UDP and WebSocket transports (the browser included),
  connections with a version handshake, reliable and unreliable channels,
  fragmentation, typed messages; untrusted input bounded throughout.
- **`fanalor-server`:** a headless authoritative server; host, join and
  listen servers from a tick.
- **`fanalor-replication`:** replicated components with snapshots, deltas
  and a per-client byte budget; interpolation through a jitter buffer;
  prediction and reconciliation of the local player.
- **Editor:** play with up to three clients, link conditions changed live,
  net counters in the profiler.
- **`games/arena`:** a networked sample for two to four players, native and
  on the web, played end to end in CI.

## [0.1.0] — 2026-11-24

The first release: a 2D engine an outsider can make and
ship a game with. The README's roadmap lists every stage; in short:

### Rendering
- Batched sprites with atlases, flips and frame animation; tilemaps with
  layers, animated tiles and auto-tiling (16-frame and 47-tile blob).
- Sorting layers and painter's-order drawing; parallax layers, repeating
  backgrounds; per-quad and per-chunk culling.
- 2D lights: point, spot and global lights, shadows from colliders, polygons
  or sprite silhouettes, normal maps, light layers and cookies.
- A render graph for post-processing (grading, bloom); CPU and GPU particles
  with collisions.
- Sprite materials: a game's own WGSL fragment with uniforms.
- Several cameras: split screen, render textures, pixel-perfect views.
- Runs on Vulkan, Metal, DirectX 12, OpenGL, WebGPU and WebGL2.

### Gameplay
- An in-house ECS; RON scenes, prefabs with overrides, additive scene loads,
  `Persistent` entities, save slots.
- Physics: box, circle, capsule and convex polygon bodies, layers, sensors,
  collision events, ray/shape/point queries, joints, continuous collision,
  sleeping islands, `CharacterBody2D` with slopes and steps, one-way
  platforms.
- Input actions from a map file: keys, pads, analog dead zones, rebinding,
  touch (fingers as pointers, virtual sticks and buttons).
- Audio: a mixer with buses, sources with distance, one-shots, WAV, OGG,
  FLAC and MP3.
- Property animation clips, state machines, tweens and timers; a camera rig
  with follow and shake; grid navigation with A*.
- Screen-space UI: text with wrapping and string tables per language,
  images and 9-slice panels, rows and columns, buttons, toggles, sliders,
  text fields with IME, scrolling lists — one focus for mouse, keys, pads
  and touch.

### Games and tools
- A game is a crate: the editor loads its library, plays it, and hot
  reloads it mid-play; `cargo xtask new-game` makes one.
- The editor: hierarchy, inspector, asset browser, gizmos with grid
  snapping, multi-selection, copy and paste, undo, a timeline, a profiler
  with GPU pass times, a console and project settings.
- The player binary; `cargo xtask dist` for native builds and
  `cargo xtask dist --web` for a static folder any host serves.
- An MCP server (`fanalor-mcp`) and a live editor bridge for AI clients.
- A user guide (`docs/guide/`), checked by CI; three sample games:
  `platformer`, `breakout` and `dodge`; every public item documented.

[Unreleased]: https://github.com/Fanalor-Labs/Fanalor-Engine/compare/V0.4.0...HEAD
[0.4.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/V0.4.0
[0.3.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.3.0
[0.1.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.1.0
