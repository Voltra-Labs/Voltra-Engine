# Architecture

Crate boundaries, API quirks, and the decisions behind them.

## Principles

1. **One responsibility per crate.** If a subsystem can be described without
   mentioning another subsystem, it is its own crate.
2. **Dependencies point one way.** Lower layers never know about higher ones.
   `fanalor-render` must never learn what a window or an entity is.
3. **Depend on the abstraction wgpu already gives you.** `fanalor-render` takes a
   `wgpu::SurfaceTarget`, not a `winit::Window`. That single choice is what keeps
   the render layer testable and headless-capable.
4. **Grow crates on demand.** A new crate is created when code exists to fill it,
   never in advance. Empty scaffolding rots.

## Layers

```
  ┌──────────────┐  ┌──────────────┐  binaries — each wires its own front end
  │fanalor-editor│  │fanalor-player│
  └──────────────┘  └──────────────┘
                  │
        ┌─────────▼────────┐  platform: event loop, window, input, time
        │   fanalor-core   │
        │   (owns winit)   │
        └──────────────────┘
                  │
        ┌─────────▼────────┐  components and the geometry they become
        │   fanalor-scene  │
        └──────────────────┘
                  │
         ┌────────┴────────┐
         │                 │
  ┌──────▼─────┐   ┌───────▼───────┐  identity, texture and clip caches
  │fanalor-ecs │   │fanalor-assets │
  │ (no deps)  │   └───────────────┘
  └────────────┘       │       │
       ┌───────────────┘       └───────────┐
┌──────▼────────┐                  ┌───────▼──────┐  owns cpal + symphonia
│fanalor-render │  owns wgpu       │fanalor-audio │
└───────────────┘                  └──────────────┘
```

`fanalor-scene` is the only crate that knows about both entities and vertices.
Keeping that knowledge in one place is what lets `fanalor-ecs` stay free of
rendering and `fanalor-render` stay free of entities.

`fanalor-assets` points into `fanalor-render` because the thing it caches *is* a
GPU texture — caching decoded bytes and re-uploading per sprite would cache the
cheap half. It reaches `Device` and `Queue` through `fanalor_render::wgpu` and
declares no `wgpu` of its own, so the one-crate-per-backend rule holds.

The diagram draws one path per crate, not the full dependency lattice: it omits
`fanalor-scene`'s own direct reach into `fanalor-render` for `Vertex` and `Mesh`,
the same way it already omitted `fanalor-editor`'s direct reach into
`fanalor-scene`. `fanalor-core` and `fanalor-editor` are two more edges it leaves
out on purpose — both depend on `fanalor-assets` directly, not only through
`fanalor-scene`, because both own a `Textures` cache: `App` builds one and holds
it for the frame loop, and the inspector panel takes a `&mut Textures` to
resolve a path the moment someone edits it. Drawing every real edge would bury
the one this section exists to explain. `fanalor-testkit` does not appear at
all: it is a dev-only crate, `publish = false` and never anything but a
`[dev-dependencies]` entry, so it carries no edge a shipped binary's dependency
graph — which this diagram is — would ever need to show.

`fanalor-assets` points into `fanalor-audio` for the same reason it points into
`fanalor-render`: what it caches is a decoded `Clip`, and the crate that knows
how to make one is the crate that owns the decoder. `Clips` needs no device —
decoding is arithmetic over a file — which is what keeps its tests headless on
a machine with no sound card.

**Rule:** exactly one crate may depend on `winit` (`fanalor-core`), exactly one
on `wgpu` (`fanalor-render`), exactly one on `cpal` and `symphonia`
(`fanalor-audio`), and exactly one on `tungstenite` (`fanalor-net`, which
opens every socket a game plays over; the editor bridge's loopback socket
is a tool's, not a game's). Everything else consumes them through re-exports, so a
version bump is a one-line change.

### Current crates

| Crate | Owns | Key types |
| --- | --- | --- |
| `fanalor-ecs` | Entity handles and component storage. No dependencies at all | `World`, `Entity`, `SparseSet` |
| `fanalor-jobs` | The worker pool and scoped jobs that borrow from their caller. Standard library only | `JobPool`, `Scope` |
| `fanalor-profile` | Where a frame's time goes: named scopes and counters, recorded per thread, summarised as a tree. Standard library only | `scope`, `count`, `end_frame`, `Summary`, `Recorder` |
| `fanalor-gltf` | glTF 2.0 bytes into engine-neutral model data: checked accessors, caps, URIs judged, refusals with reasons, MikkTSpace tangents. No file system, no GPU. Owns `gltf` and `bevy_mikktspace` | `parse`, `Model`, `Limits`, `GltfError` |
| `fanalor-assets` | Asset identity, the texture, atlas, clip, mesh and model caches, loading from the asset root | `Handle`, `Assets`, `AssetPath`, `Textures`, `Atlases`, `Clips`, `Meshes`, `Models` |
| `fanalor-audio` | The mixer, decoding, and the output device | `Audio`, `Mixer`, `Voice`, `Clip`, `PlayParams`, `VoiceId`, `decode`, `spatial` |
| `fanalor-render` | GPU device, swapchain, frame recording, the egui backend | `GpuContext`, `Renderer`, `RenderTarget`, `EguiBackend` |
| `fanalor-scene` | Scene components and their geometry | `AudioSource`, `AudioListener`, `Transform`, `Sprite`, `SpriteBatch`, `pick::sprite_at`, `SceneFile`, `ComponentRegistry`, `SceneId`, `RigidBody`, `Collider`, `PhysicsMaterial`, `CollisionLayers`, `Sensor`, `Name`, `Parent`, `WorldTransforms` |
| `fanalor-physics2d` | Simulation over those components: integration, contact detection, the solver that resolves them, and the questions a game asks of them — now or as they were | `PhysicsWorld2D`, `PhysicsClock`, `candidate_pairs`, `Contact2D`, `Overlaps`, `step`, `SolverParams`, `ImpulseCache`, `Touching`, `CollisionEvent2D`, `query::ray`, `QueryFilter`, `RayHit2D`, `PoseHistory2D`, `Rewound2D` |
| `fanalor-physics3d` | The 3D simulation over `parry3d` geometry — the only crate naming `parry3d`: shapes from `Collider3D`, a sweep-and-prune broad phase, parry's manifolds, TGS Soft with two-tangent friction; stepped after 2D | `PhysicsWorld3D`, `SolverParams`, `Contact3D`, `step::step`, `broad::sweep`, `narrow::Narrow`, `cache::ImpulseCache` |
| `fanalor-nav` | Navigation grids baked from the scene's colliders, A* paths through them | `NavGrid`, `NavSettings`, `Path` |
| `fanalor-net` | Every socket: datagram transports (UDP, WebSocket native and in the browser, in-memory, conditioned) and the connections over them. Owns `tungstenite` | `Transport`, `Address`, `UdpTransport`, `WebSocketServer`, `WebSocketClient`, `BrowserWebSocket`, `MemoryNetwork`, `Conditioned`, `MultiTransport`, `Endpoint`, `NetConfig`, `ChannelKind`, `ChannelId`, `PeerId`, `NetEvent`, `DisconnectReason`, `Message` |
| `fanalor-bridge` | The editor bridge: commands to a running editor and their answers, JSON lines over a loopback socket. No MCP, no async runtime | `BridgeServer`, `BridgeClient`, `Command`, `Pending` |
| `fanalor-mcp` | The MCP server binary: a project's scenes, assets and runs — and a running editor, through the bridge — for an AI client, over stdio | `FanalorMcp`, `Project`, `tools::*` |
| `fanalor-core` | Event loop, OS window, input, frame timing, the egui seam, the game's network session and its replication | `App`, `UiFrame`, `EguiLayer`, `Input`, `Clock`, `Net` |
| `fanalor-editor` | Editor binary and its panels | `main`, `Editor` |
| `fanalor-player` | Player binary: a scene, a window, no editor | `main`, `args::Args`, `scene::load` |
| `fanalor-replication` | The server's world sent to its clients: snapshots and deltas within a per-client budget, interpolation of remote entities, prediction of the owned one, the view time lag compensation rewinds to | `ReplicationServer`, `ReplicationClient`, `ReplicationConfig`, `Timeline`, `Prediction`, `NetOwner`, `LagCompensation`, `ViewTime` |
| `fanalor-server` | A dedicated server: a scene headless at a fixed tick, hosted over UDP and WebSockets; a library a game's own server binary is built on | `Server`, `ServerOptions`, `Pacer` |
| `fanalor-bench` | The hot paths timed headless, written as JSON, and the comparer that fails a run past each benchmark's threshold; run through `cargo xtask bench`. Never shipped | `harness::measure`, `compare::compare`, `suite`, `report`, `noise` |
| `fanalor-testkit` | Headless GPU scaffolding for tests. `publish = false`, and only ever a `[dev-dependencies]` entry | `headless_device`, `read_texture`, `read_buffer`, `scratch_root`, `write_png` |

### Planned crates

Added only when there is code to put in them. None is planned now: the
last two, `fanalor-gltf` (stage 143) and `fanalor-physics3d` (stage 148),
are built.

## Frame flow

```
winit event loop  (fanalor-core::App)
  │
  ├─ Resumed          → create Window, build Renderer, EguiLayer, RenderTarget
  ├─ Resized(size)    → Renderer::resize → GpuContext reconfigures surface
  └─ RedrawRequested
       │
       ├─ App::update                 game tick → the steps owed, each one
       │                              preceded by the game's fixed tick
       ├─ RenderTarget::resize        to whatever the viewport panel asked for
       ├─ SpriteBatch::from_world     world → vertices → Mesh
       ├─ Renderer::render_scene      draws into the target, not the window
       ├─ EguiLayer::prepare          lays the UI out, uploads its geometry
       └─ Renderer::present_with      acquire → clear → EguiLayer::render → present
                                      then request_redraw → continuous loop
```

`GpuContext::acquire` returns `Option` on purpose: surface loss, resize races
and minimised windows are *normal*, not errors. `Outdated` and `Lost`
reconfigure and skip the frame; `Timeout` and `Occluded` skip silently.

Without a UI callback the middle collapses to `Renderer::render_mesh`, which
draws the world straight to the window. That is the path a shipped game takes.

### The viewport is one frame behind

The scene has to be drawn before egui can sample it, but a panel only learns how
much room it has *while* egui is laying out. So `UiFrame::request_viewport_size`
takes effect on the next frame. Dragging a splitter shows the previous size for
one frame, which is not visible; the alternative is two egui passes per frame.

## 3D: a parallel subsystem (stage 132+)

**Designed, being built.** This section is the shape 0.5 builds, stage by
stage, from `docs/superpowers/specs/0.5-3d.md`. **Built so far**: stage 132 —
the paired names ("Naming") and format version 2 ("The migration"), see
*2D types are named for their dimension, and scene files are version 2*
under Decisions; stage 133 — `Transform3D` ("Conventions of the 3D world"),
the hierarchy in both dimensions and `Placement` (the prefab part of
"Animation, prefabs and replication over both transforms"), see
*`Transform3D` and the hierarchy in two dimensions* under Decisions;
stage 134 — 3D values in keyframes, interpolation, prediction and
interest (the rest of that part but the wire form), see *A 3D transform
is keyed, drawn between snapshots and placed for interest* under
Decisions; stage 135 — the depth pass, `Camera3D`, meshes, culling and
unlit instanced drawing (the first part of "The 3D pass" and the camera
lines of "Conventions of the 3D world"), see *A 3D camera draws meshes
through a reversed-Z depth pass* under Decisions; stage 136 — one frame of
both worlds, HDR, MSAA and the tone curves, 3D into render textures ("One
frame, both worlds" and the MSAA line of "The 3D pass"), see *2D and 3D
cameras draw one frame by priority* under Decisions; stage 137 — standard
surface materials, one directional light and the ambient ("Materials",
the alpha and draw-order lines of "The 3D pass", the directional light,
`Environment3D`'s ambient and the light units' stored value of "Lights,
shadows and the environment"), see *A mesh draws through a standard
surface material, lit by one sun and an ambient* under Decisions; stage
138 — custom surface materials (the "Custom" and "Every pass runs the
material" lines of "Materials"), see *A surface material may write its own
`surface()`, composed around the engine's vertex stage and lighting* under
Decisions; stage 145 — the editor's 3D view, its camera, grid, preview
sun and sky and the cascade debug view (the first three bullets of "The
editor in 3D"), see *The editor's 3D view is a pivot, a turn and a
distance, drawn through no entity* under Decisions; stage 146 — picking,
the marquee, the drop and the outline in the 3D view (the "Picking"
bullet of "The editor in 3D", and the ID pass of "Materials"), see *The
3D view picks through an ID pass, read back a frame later, and boxes on
the CPU* under Decisions; stage 148 — the first part of "Physics:
`parry3d` geometry, our dynamics" (bodies, colliders, the step and the
solver; the parenting rules but compounds), see *3D bodies step through
parry's manifolds and our TGS Soft* under Decisions. Everything else below is still a plan. Each stage that lands writes
its detail as a Decisions entry of its own and edits this section to say what
is built; until then, every sentence here about 3D is a plan. It replaces
the direction recorded in "When 3D arrives: one world, two render paths",
which it keeps and makes concrete. Stage numbers below are the spec's.

### The rule: shared above the geometry, separate where it differs

3D is a second subsystem beside 2D in the **same engine and the same
`World`**, Godot-shaped: two transforms, two cameras, two physics engines,
two render paths, and one of everything else.

| Shared by 2D and 3D | Separate, one per dimension |
| --- | --- |
| `fanalor-ecs`, the `World`, `SceneId`, `Name`, `Parent` | `Transform2D` / `Transform3D`, and the composed `WorldTransforms2D` / `WorldTransforms3D` |
| Assets, handles, hot reload, the asset root and the web funnel | `Camera2D` / `Camera3D` |
| Scenes, prefabs, variants, overrides, the component registry | `fanalor-physics2d` / `fanalor-physics3d`, with `RigidBody2D`/`3D`, `Collider2D`/`3D`, `CharacterBody2D`/`3D`, `Joint2D`/`3D` |
| The editor shell: dock, hierarchy, inspector, undo, play mode, console, asset browser, bridge, MCP | The viewport's scene view: a 2D view and a 3D view, chosen per scene |
| Audio: `AudioSource`, `AudioListener`, buses, the mixer | The spatialiser's maths: a pan in the plane, a pan around a listener's head |
| Input, actions, gamepads, touch, mouse look | The 2D painter's-order pass / the 3D depth-tested pass |
| Networking and replication: snapshots, deltas, interpolation, prediction, interest, lag compensation, the lobby | The wire form of each transform; the rewound shapes of each physics |
| UI and the HUD (screen space, already neither) | 2D lights and shadows / 3D lights and shadow maps |
| Keyframes, the animator, the timeline; fixed-step pose interpolation | The properties each transform offers to a clip |
| `PhysicsMaterial`, `CollisionLayers`, `Sensor`, `Replicated`, `NetOwner`, `LagCompensated`, `SpriteAnimation` — marks and numbers with no geometry in them | `Sprite2D` / `Sprite3D` |

**2D is never "3D with z = 0".** The 2D pass keeps no depth buffer,
`Vertex2D::position` stays `[f32; 2]`, `Transform2D` stays `Vec2` + angle,
`sort_order` stays a 2D-only concept. 3D sorts by depth and has no
`sort_order`; 2D sorts by key and has no depth. A system both dimensions
use is made generic over the two by a trait or a two-variant enum — never by
widening the 2D type until it can hold the 3D one.

**One frame can hold both**: by default the 3D world is drawn first, then
the 2D world layers over it, then the UI/HUD once over everything ("One
frame, both worlds", below).

**Nothing locks a project to a dimension.** A scene holds whichever
components it holds and the editor's viewport shows the view that scene
asks for. The only project-level choice is which view a *new* scene opens
in (`editor.ron`'s `default_view`, below) — a convenience `cargo xtask
new-game --3d` sets, like every other default it changes.

### What the established engines do, and what we take

| Engine | What it does | What Fanalor takes |
| --- | --- | --- |
| **Godot 4** | `Node2D` and `Node3D` are separate trees; the `RenderingServer` has a canvas API and a scene API with their own renderers; `PhysicsServer2D` and `PhysicsServer3D` are separate, and since 4.6 new projects default to Jolt rather than Godot's own 3D physics. `Sprite3D` puts a 2D picture in a 3D world; a `SubViewport` renders a world into a `ViewportTexture` any material can show. The Mobile and Compatibility renderers light each mesh with at most 8 omni + 8 spot lights; Forward+ clusters. Light energy is unitless by default; "physical light units" is a project setting. Physics interpolation (4.3) is a project setting | The split itself and its paired names; `Sprite3D` with Godot's billboard modes; render-to-texture as a camera into a texture, which stage 84 already built Godot's way; the per-object light list as the first lighting model, because it is what runs on WebGL2; unitless energy by default with physical units as a project opt-in; physics interpolation as a project setting; and the evidence from 4.6 that 3D collision geometry is the wrong place to be original |
| **Unity** | 2D and 3D project templates differ only in defaults; `Physics` and `Physics2D` are separate engines with separate components (`Rigidbody`/`Rigidbody2D`, `Collider`/`Collider2D`), and child colliders join their parent rigidbody as a compound; `Rigidbody.interpolation`; URP has a 2D Renderer and a Universal (3D) Renderer; cameras stack, a base then overlays; the editor picks by rendering object IDs | Templates as defaults only; paired component names a user can guess; compound bodies from child colliders; overlays over a base for one screen; picking by an ID pass |
| **Bevy** | One `World`, one `Transform` (always 3D); a `Camera2d` runs the `Core2d` render graph and a `Camera3d` runs `Core3d`; a reversed-Z infinite perspective; glTF sub-assets named by label (`model.glb#Mesh0/Primitive0`); `Mesh2d` / `Mesh3d` components; `bevy_mikktspace` for tangents | Per-camera choice of pipeline (a camera's dimension picks its pass); reversed-Z with an infinite far plane; `#label` sub-asset paths; `bevy_mikktspace`. **Not** the shared transform: our storage is one sparse set per component, so a 2D entity pays nothing for a 3D transform it does not have — the reason recorded in "When 3D arrives" stands |
| **Avian** (Bevy's ECS-native physics) | Collision geometry from `parry`, its own solver, bodies stored in place in the ECS — written to avoid `bevy_rapier`'s second world; child colliders form compounds | The shape of `fanalor-physics3d` (below) |
| **Unreal** | The Replication Graph's spatial node is a **2D** grid (`GridSpatialization2D`) for 3D worlds; Paper2D sprites are quads in the 3D world; auto-exposure from scene luminance | Interest management for 3D over the ground plane with the existing grid; sprites in 3D as quads of the 3D pass; eye adaptation as an exposure mode |
| **Filament / glTF 2.0** | Metallic-roughness PBR: GGX, height-correlated Smith, Schlick Fresnel, Lambert diffuse; photometric lights with an EV100 camera exposure; the glTF material is exactly these inputs | The standard material: what a glTF file says is what we draw; the photometric model behind both light-unit views |

### Conventions of the 3D world

**Built (stage 133)** for the transform: `Transform3D`, its Euler view and
the inspector's hint; **(stage 135)** for the camera and the projection:
`Camera3D` looks down −Z through `View3D`, reversed as written below.

- **Y up, right-handed, forward is −Z, one unit is a metre.** glTF's
  convention, and Godot's and Bevy's; a glTF file needs no axis conversion.
  2D is Y up too, so "up" means the same thing in both.
- **`Transform3D` is `translation: Vec3`, `rotation: Quat`, `scale: Vec3`**,
  composed scale → rotate → translate (as 2D). A file stores the quaternion
  — exact, no gimbal lock, no order ambiguity. The inspector shows Euler
  angles in degrees, in Godot's YXZ order, and keeps an editor-side hint
  per entity so a field typed as 180° stays 180° instead of jumping to its
  equivalent (Unity's `m_LocalEulerAnglesHint`, kept in the editor rather
  than the file).
- A camera, a spot light and a directional light look down their entity's
  **−Z**; a billboard faces **+Z** toward the camera.
- **Projection**: `glam::camera::rh::proj::directx::*` (Z in `[0, 1]`, Y up:
  wgpu's NDC). The infinite reversed perspective is
  `perspective_infinite_reverse`; a finite reversed one is `perspective(fov,
  aspect, far, near)` and a reversed orthographic one `orthographic(…, far,
  near)` — glam has no named variants, and asserts only that both are
  positive. Default `near` is **0.1 m** (Bevy's; Unity uses 0.3, Godot
  0.05).

### Naming

1. **A name carries a dimension when the other dimension has, or in the same
   release gets, a component of the same role.** Both twins are suffixed:
   `Transform2D`/`Transform3D`, `Camera2D`/`Camera3D`, `Sprite2D`/`Sprite3D`,
   `RigidBody2D`/`RigidBody3D`, `Collider2D`/`Collider3D`,
   `CharacterBody2D`/`CharacterBody3D`, `Joint2D`/`Joint3D`,
   `PointLight2D`/`PointLight3D`. Godot's rule, which is also why its users
   can guess our names.
2. **A 2D component with no twin keeps its name** (`Tilemap`, `Parallax`,
   `ParticleEmitter`, `Text`). When its twin lands, both are renamed
   through the migration table stage 132 builds — one more entry, not a
   new mechanism. **A new 3D component always carries `3D`**, twin or not
   (`MeshInstance3D`, `Environment3D`, `Skin3D`, Godot's names): an
   unsuffixed name has meant 2D for four releases.
3. **Shared components have no suffix**: `AudioSource`, `AudioListener`,
   `PhysicsMaterial`, `CollisionLayers`, `Sensor`, `Replicated`,
   `LagCompensated`, `SpriteAnimation` (it drives a frame index on
   whichever sprite the entity has), every `Ui*`.
4. **No 2D concept is named after an axis it is not.** `sort_order` stays;
   nothing in 2D is called `z`, `depth` or `z_index`. 3D has no
   `sort_order` — depth decides.
5. **Render-level twins follow the scene's**: the view maths in
   `fanalor-render` is `View2D` / `View3D` (the scene's `Camera2D` is the
   component; `fanalor-render`'s old `Camera2D` becomes `View2D`, with **no**
   deprecated alias — it would collide with `fanalor_scene::Camera2D` in a
   glob import), vertex types are `Vertex2D` / `Vertex3D`.
6. **Functions follow their types**: the hierarchy's `world_matrix`,
   `world_transform`, `set_world_transform` and `parent_matrix` become
   `…_2d` in stage 132, so their `…_3d` twins are guessable.
7. **Crates are suffixed when their twin exists**: `fanalor-physics` becomes
   `fanalor-physics2d` in the stage that creates `fanalor-physics3d`.
   Game-facing types of a dimension crate carry the suffix too
   (`PhysicsWorld2D`, `RayHit3D`), so one file can import both without
   aliasing.
8. **Clip properties are named by what they write.** Transform properties
   per dimension (`Translation2D`, `Rotation3D`, …). The sprite properties
   (`SpriteColor`, `SpriteFrame`) key whichever sprite the entity has, as
   `SpriteAnimation` does. The 2D light properties become
   `PointLight2DColor`/`Intensity`/`Radius`; 3D lights get `Light3DColor`,
   `Light3DEnergy`, `Light3DRange` (any 3D light kind, so a torch can
   flicker) and meshes `MeshColor`.
9. **A registered name is written once**: every registered type has a
   `NAME` const (as `Replicated::NAME` already is) and no code spells the
   string — so a rename is one line, and stage 132's is the last big one.

| Today (0.4) | 0.5 | Migration |
| --- | --- | --- |
| `Transform` | `Transform2D` | scene key renamed; `#[deprecated]` Rust alias for 0.5 only |
| `Camera` (scene) | `Camera2D` | scene key renamed; alias |
| `Camera2D` (render) | `View2D` | Rust only, no alias |
| `Vertex`, `Mesh` (render) | `Vertex2D`, `Mesh2D` | Rust only; alias |
| `Sprite` | `Sprite2D` | scene key renamed; alias |
| `RigidBody`, `Collider` | `RigidBody2D`, `Collider2D` | scene keys renamed; aliases |
| `WorldTransforms`, `world_matrix`, `world_transform`, `set_world_transform`, `parent_matrix` | `WorldTransforms2D`, `…_2d` | Rust only; aliases |
| `Property::{Translation, Rotation, Scale}` | `Translation2D`, `Rotation2D`, `Scale2D` | `#[serde(alias)]` on the variants |
| `Property::{LightColor, LightIntensity, LightRadius}` | `PointLight2DColor`, `…Intensity`, `…Radius` | `#[serde(alias)]` |
| `fanalor-physics` | `fanalor-physics2d` (stage 148) | crate rename, move-only commit |

### The migration: format version 2

**Built (stage 132).** Stage 132 bumps the scene format (`format::VERSION`) from 1 to 2. Version 2
is version 1 with the components renamed; nothing else changes.

- **The loader migrates, the writer writes the current version.** A
  `format/migrate.rs` table maps each older version to the renames that
  reach the next; a v1 file is renamed in memory — record keys **and every
  place a component name is a value**: `PrefabPart::overridden`, a
  variant's overrides — then read as v2. Old files keep loading in every
  later release; a file newer than the build is refused, as today.
- **Nothing is rewritten behind the author's back.** Opening a v1 scene in
  the editor loads it and says once in the Console that the next save
  writes version 2; it does not mark the scene dirty. `cargo xtask migrate
  [folder] [--check]` rewrites every scene, prefab and clip under a folder
  through the engine's own loader and writer, so the output is
  byte-identical to an editor save; `--check` lists what is out of date and
  fails, which CI runs over `assets/` and `games/`.
- **Rust callers** get `#[deprecated]` type aliases (`pub type Transform =
  Transform2D;`) for 0.5 only, so an out-of-tree game compiles with
  warnings and is told the new name; the tree itself uses none of them
  (clippy `-D warnings`).
- A v1 fixture is kept under `crates/fanalor-scene/tests/fixtures/` so "old
  files still load" is pinned rather than remembered.

### Where settings live

- **`default.render.ron`** at the asset root, beside `default.input.ron`,
  `default.layers.ron` and `default.buses.ron`, read by the engine by the
  same convention and edited as text in Project Settings: `msaa`, the
  shadow map's `shadow_resolution` (stage 140; cascades and distance are
  the light's own, `Shadows3D`), image-based-light cube size,
  `light_units: Simple | Physical`, `physics_interpolation`. Missing means
  defaults. The options screen exposes the player-facing ones (MSAA,
  shadow quality), saved through the saves storage as rebound controls
  are.
- **`editor.ron`** beside a game's `build.ron`: the editor's project-level
  defaults — `(version: 1, default_view: D3)`, `D2 | D3`, for a scene with
  no remembered view and no 3D content (stage 145). Not in `build.ron`,
  whose `Manifest` is what a *build* is told. The view each scene was last
  shown in is per-user editor state, not committed:
  `.fanalor/editor-state.ron` beside `build.ron`, git-ignored.

### Crate boundaries

No new crate per dimension where the boundary is not real. The rule stays
"a crate per responsibility", and "draws 3D" is not a responsibility apart
from "draws": the 3D pass needs the device, the targets, the render graph,
the texture pool, bloom and the material compiler the 2D pass already owns,
and `wgpu` may only be named by `fanalor-render`. Likewise 3D components must
be in `fanalor-scene` for the reason 2D physics components are: the registry
that makes a scene file complete lives there.

| Crate | Gains in 0.5 | Stages |
| --- | --- | --- |
| `fanalor-scene` | `Transform3D`, `WorldTransforms3D`, `Placement`, `Camera3D`, `MeshInstance3D`, `Sprite3D`, `DirectionalLight3D`, `PointLight3D`, `SpotLight3D`, `Environment3D`, `RigidBody3D`, `Collider3D`, `CharacterBody3D`, `Joint3D`, `CameraFollow3D`, `Skin3D`, `UiFollow`; the draw list a 3D view turns the world into (`draw3d/`, the twin of `batch/`); model instancing (`model/`) | 133–157 |
| `fanalor-render` | `render3d/`: `View3D`, `Vertex3D`, `Mesh3D` (GPU buffers), the depth pass, the PBR shader and its composer, lights, shadow maps, environment and image-based light, exposure, the ID pass for picking, 3D skinning. No 2D file moves | 135–155 |
| `fanalor-assets` | `Meshes` (built-in primitives and glTF meshes under handles), `Models` (resolving a glTF's buffers and images through the asset funnel), surface materials in the existing `Materials`, environment maps | 135–144 |
| **`fanalor-gltf`** (new) | Parses `.gltf`/`.glb` bytes it is handed into engine-neutral data — meshes as arrays, materials as numbers and image references, the node tree, skins, animation channels. No file system, no GPU, no ECS. **Only crate that names `gltf` and `bevy_mikktspace`** | 143 |
| **`fanalor-physics3d`** (new) | Bodies, colliders, the solver, sleeping, events, queries, CCD, characters, joints, rewind — over `parry3d` geometry. **Only crate that names `parry3d`** | 148–156 |
| `fanalor-physics` → **`fanalor-physics2d`** | Renamed when its twin is created; its code does not change | 148 |
| `fanalor-audio` | `spatial3d.rs`: the pan around a listener's head, the same attenuation curve | 158 |
| `fanalor-replication` | Interest over either dimension and `InterestPoint` (134); the `Transform3D` wire form (156); prediction over either transform (134) | 134, 156 |
| `fanalor-editor` | The 3D view (`view3d/`), its camera, ID-pass picking, 3D gizmos | 145–147 |
| `fanalor-core` | Both physics worlds in the fixed tick; fixed-step pose interpolation; raw mouse motion, cursor grab and pointer lock; 3D shots in the frame; audio and replication wiring | 136, 148–151, 156, 158 |
| `xtask` | `migrate`, `new-game --3d` | 132, 159 |

Rejected: **`fanalor-render3d` / `fanalor-scene3d` crates**. The first would
have to name `wgpu` (breaking the one-crate rule) or reach every 2D-pass
resource through a public API built for one caller; the second would split
the registry and reintroduce the "a caller forgets a `register` and a save
silently drops data" failure the physics decision already refused.

```
  fanalor-editor   fanalor-player   fanalor-server   games/*
         └──────────────┬───────────────┘
                 fanalor-core (winit)
        ┌──────────────┼────────────────────┐
fanalor-physics2d  fanalor-physics3d (parry3d)  fanalor-replication
        └──────────────┼────────────────────┘
                 fanalor-scene ── components of both dimensions, draw lists
           ┌───────────┴───────────┐
       fanalor-ecs            fanalor-assets ── fanalor-gltf (gltf, bevy_mikktspace)
                         ┌──────────┴──────────┐
                  fanalor-render (wgpu)   fanalor-audio (cpal, symphonia)
```

### One frame, both worlds

**Built (stage 136)**, as below, with three differences recorded in *2D
and 3D cameras draw one frame by priority*: a `Camera2D` has no `clear`
yet, so a 2D camera over a 3D one is always an overlay; a glow over an
overlay's transparent pixels is left out; and two cameras of different
dimensions into one render texture replace rather than overlay each
other. Exposure is `Camera3D::exposure` since stage 142, `post.exposure` a
multiplier on top.

```
texture shots (CameraTarget), a producer before every shot that samples it
screen shots, by priority; at equal priority 3D before 2D:
  a 3D shot   depth (Depth32Float), MSAA, HDR Rgba16Float
              → bloom → exposure → tonemap → grade → picture (sRGB)
  a 2D shot   painter's order, light map, grade → picture (sRGB)
  either clears transparent when an earlier shot of the other dimension
  overlaps its viewport: it is an overlay
composite: pictures in that order, premultiplied alpha over, into the output
HUD (UiRect …) once, over everything
```

- **Priority is the order**, as stage 84 made it; the only new key is a
  tie-break, 3D before 2D at equal priority. With every camera at the
  default priority 0, the 3D world is the backdrop and 2D draws over it —
  and a game that wants a 3D character preview over a 2D menu gives that
  camera a higher priority. A hard "all 3D first" rule would make that
  impossible.
- **Overlay or framing.** A shot whose viewport an earlier shot of the
  *other* dimension overlaps (in any part) is an overlay — Unity's overlay
  camera, Godot's canvas over its world — and clears transparent. Stage
  84's pruning stays **per dimension**: a 2D screen camera wholly under a
  later full-screen 2D camera is still left out (several framings of one
  world, the highest wins), and the same holds 3D under 3D. A 3D shot is
  never pruned by a 2D one or the reverse. `clear: Color` forces a camera
  opaque.
- **Texture shots** are ordered producer before consumer: a shot whose
  world shows a render texture draws after the shot that fills it (2D on
  a 3D surface, a 3D minimap in a 2D HUD). A cycle draws the consumer with
  last frame's picture and is warned once.
- **An overlay is graded straight, not premultiplied.** Sprites blend with
  `ALPHA_BLENDING`, so a 2D layer drawn into a transparent target comes
  out premultiplied, and the grade (contrast about mid grey, saturation)
  on premultiplied colour would halo every soft edge. The overlay path
  unpremultiplies, grades, and premultiplies again; pinned at an alpha-0.5
  edge.
- **HDR is 3D's.** The 3D target is `Rgba16Float`, linear; exposure and
  the tonemap (AgX by default; `None`/`Reinhard`/`Aces`) run in the 3D
  shot's post pass, before the existing grade, and write the same sRGB
  picture a 2D shot writes. After that a 3D picture and a 2D one are the
  same kind of thing, which is what lets the composite, the editor viewport
  and render textures stay as they are. A 3D overlay's background is
  transparent and its alpha passes through the tonemap.
- **Colour space** follows the rules under "egui for the editor UI": the
  picture is an sRGB target, blending happens in linear inside it, and
  egui samples it through the raw view. The tonemap pass is pinned by a
  headless readback like `headless_post.rs`: one conversion each way.
- **The editor** draws its scene view in the view's dimension only (the 2D
  view shows 2D entities, the 3D view 3D ones, Godot's two tabs); the game
  preview and play mode draw the full composite.

### The 3D pass

**Built (stage 135)**: the depth target, the precision split, instancing
with the layout pinned, CPU culling and the built-in meshes, drawn unlit
by a lone 3D camera — see *A 3D camera draws meshes through a reversed-Z
depth pass*; **stage 136** the HDR target, MSAA and the frame shared with
2D — see *2D and 3D cameras draw one frame by priority*; **stage 137**
materials, alpha modes, the draw order and alpha to coverage — see *A mesh
draws through a standard surface material*. The light list is still the
plan below.

- **Depth**: `Depth32Float`, **reversed-Z** (`CompareFunction::GreaterEqual`,
  cleared to 0), an infinite far plane by default (`far: None`), Bevy's
  choice. wgpu 30's `DepthStencilState` takes `depth_write_enabled:
  Option<bool>` and `depth_compare: Option<CompareFunction>` (vendored
  source; see the API notes).
- **The precision gain is native and WebGPU only.** On the GL backend
  (WebGL2 included) wgpu-hal always sets naga's `ADJUST_COORDINATE_SPACE`,
  which writes `gl_Position.z = z * 2 - w` and has no clip control, so the
  depth is remapped to GL's `[-1, 1]` and reversed-Z's even spread is lost:
  the error grows as about ULP(1)·d²/near (some 3 mm at 50 m, some 30 cm
  at 500 m with the 0.1 m near plane). Reversed-Z is still *correct*
  there — the comparison is unchanged — only less precise. Recorded in the
  API notes and `docs/WEB.md`; far scenes on WebGL2 raise `near`.
- **Forward, one pass**: opaque and alpha-mask draws front to back, grouped
  by pipeline → material → mesh; alpha-blended draws after, back to front
  by view depth, depth-tested and not written. No depth prepass until a
  measured scene's overdraw asks for one.
- **Instanced**: every `MeshInstance3D` sharing a mesh and a material in a
  run is one draw. Per instance: the model matrix as an affine `3×vec4`,
  its normal matrix `3×vec4`, a tint `vec4`, and the draw's light list as
  8 `u8` indices packed in one `Uint32x2`. **The vertex-attribute budget**
  (WebGL2: 16 attributes, 255-byte stride, 15 inter-stage variables) is
  `Vertex3D` 4 + instance 8 + skin 2 = **14**, leaving 2. A skinned mesh
  binds its own joint palette, so skinned meshes do not share an instanced
  draw.
- **MSAA 4×** on the 3D target by default (`default.render.ron`; 1 turns it
  off), resolved before the post chain; alpha-mask materials use alpha to
  coverage when MSAA is on. The 2D pass is unchanged.
- **Culling** on the CPU: each instance's world bounds against the view
  frustum, over `fanalor-jobs` when the list is long — the batch's model.
- **Meshes** are `Mesh3D` GPU buffers under `fanalor-assets` handles:
  built-in primitives (`builtin:cube`, `sphere`, `plane`, `capsule`,
  `cylinder`), glTF primitives (`models/crate.glb#Mesh0/Primitive0`). A
  missing mesh draws a magenta cube and is warned once — the asset rule
  "a bad name draws magenta".

### Materials

**Built (stage 137)** for the standard block, the format's `domain`, the
pipeline bank's alpha, sides and winding, and the main pass — see *A mesh
draws through a standard surface material, lit by one sun and an
ambient*. **Built (stage 138)** for custom surfaces — the composer, the
bank's shader revision and vertex layout, the four custom textures, and
the depth-only cut-out entry the shadow and ID passes will bind — see *A
surface material may write its own `surface()`, composed around the
engine's vertex stage and lighting*. The shadow and ID passes themselves
are 140's and 146's (both built).

**One `.material.ron` format with a `domain`**, as Godot has one shader
language with `shader_type canvas_item` and `shader_type spatial`. `domain:
Sprite` is stage 83's material, and the default (every existing file
loads); `domain: Surface` is a 3D material.

- **Standard** (`standard: (...)`): glTF 2.0's metallic-roughness inputs —
  base colour and texture, metallic, roughness, their texture (G roughness,
  B metallic), normal map and scale, occlusion and strength, emissive
  colour, texture and strength, `alpha: Opaque | Mask(cutoff) | Blend`,
  `double_sided`, `unlit` (`KHR_materials_unlit`), and `uv_transform`
  (offset, scale, rotation: `KHR_texture_transform`). Lit by Filament's
  BRDF. A glTF material maps onto it one to one, so an imported model looks
  as its author's tool showed it.
- **Custom** (`shader: "materials/x.wgsl"`): the file defines `fn
  surface(in: SurfaceInput) -> Surface`, returning the standard's inputs
  (base colour, metallic, roughness, normal, emissive, occlusion, alpha);
  the engine composes the vertex stage, the lighting and the uniforms
  around it, exactly as stage 83 composes a sprite material. It may start
  from `standard_surface(in)` — the file's `standard` block evaluated — and
  change what it wants (Bevy's `ExtendedMaterial`, Godot's spatial shader
  writing `ALBEDO`). `lighting: Unlit` skips the lighting. Uniforms by
  stage 83's rules, plus up to four named textures. Checked with naga when
  the material loads; a broken one draws the standard material and shows
  its error in the inspector.
- **Every pass runs the material.** `MaterialBank` compiles a pipeline per
  (revision, alpha mode, double-sided, vertex layout — plain or skinned —,
  pass — main, shadow, ID —, target format, MSAA). A masked material's
  shadow and ID variants run `surface()` for its alpha, so a cut-out leaf
  casts and picks as it is drawn.
- **Fragment textures** stay inside WebGL2's 16: five standard, four custom,
  the shadow array, the specular cube and the BRDF table = 12.
- Rejected: a separate `.material3d.ron` (two asset kinds a user must tell
  apart in the browser, two loaders), a shader graph (as in stage 83), and
  materials writing the vertex stage (skinning and instancing are the
  engine's; it can come later as its own stage).

### Lights, shadows and the environment

**Built (stage 137)**: one `DirectionalLight3D` (`color`, `energy`) a
view, `Environment3D`'s `ambient`, and `energy` stored as below — see *A
mesh draws through a standard surface material, lit by one sun and an
ambient*. **Built (stage 139)**: the three lights with layers, the
forward per-object list, the background's colour and gradient sky, the
ambient energy and the fog — see *A view's lights are one array; each
instance is lit by the eight that matter most to it*. **Built (stage
140)**: one directional light's shadows, cascaded — see *One sun a view
casts shadows, through cascades fitted to spheres and snapped to
texels*. **Built (stage 141)**: the HDR panorama sky and image-based
light — see *A sky lights by nine harmonics and a cube prefiltered per
roughness, made when its panorama loads*. **Built (stage 142)**: the
light units and the exposure, as below — see *Light is authored in simple
or physical units, and a 3D camera is exposed by EV100, fixed or adapted
on the GPU*, which also decides a sky's units. The rest is the plan.

- **`DirectionalLight3D`, `PointLight3D`, `SpotLight3D`**: colour,
  `energy`, range, a spot's inner and outer cone angles, layers.
- **Light units: one stored value, two authoring views.** A light stores
  `energy`. The engine's lighting is Filament's photometric model, and
  `energy` is the light's photometric quantity divided by one constant,
  **K = 1.2 · 2¹⁵ ≈ 39 322**, the scene-referred value an EV100 15 exposure
  maps to 1.0: a directional light's illuminance is `energy · K` lux, a
  point or spot light's intensity `energy · K` candela (lumens `4π` times
  that for a point, `π` times for a spot, Filament's decoupled spot), a
  sky's or an emissive surface's luminance `energy · K` nits.
  - **`light_units: Simple`** (the default, `default.render.ron`): the
    inspector edits `energy`, Godot's unitless default — 1.0 is a usable
    light — and exposure is fixed at EV100 15, so there is nothing to tune.
  - **`light_units: Physical`** (Godot 4's "physical light units"): the
    inspector shows and accepts lux, lumens or candela, and nits,
    converting through K, and `Camera3D::exposure` becomes active.
  - **Switching never rewrites a light or a material.** The file holds the
    same number either way, and Physical's default exposure is EV100 15,
    so a scene looks identical the moment it is switched; it changes only
    when the author changes the exposure. The glTF importer converts
    `KHR_lights_punctual`'s candela and lux through K.
- **Exposure** (`Camera3D::exposure`, read in Physical): `Manual { ev100 }`
  or `Auto { min_ev100, max_ev100, compensation, speed_up, speed_down }` —
  the scene's log-average luminance, centre-weighted, by a fragment
  downsample chain to 1×1 (the bloom chain's machinery; WebGL2 has no
  compute), adapted over time on the GPU in a pair of 1×1 targets, read by
  the tonemap without a CPU readback. Auto is in because the scenes that
  need physical units — indoors to daylight — are the ones a fixed exposure
  cannot serve. A histogram with percentile clipping (Unreal, Bevy) needs
  compute and is **Not yet**.
- **Forward with a per-object light list.** The frame's lights go into one
  uniform array (up to 4 directional and 128 point/spot at ≤ 64 bytes each,
  with the cascades and the SH ambient inside one 16 KiB block — WebGL2's
  limit); each instance is given its 8 most important point/spot lights by
  the CPU, Godot's Mobile/Compatibility model. Chosen because WebGL2 has no
  storage buffers (`max_storage_buffers_per_shader_stage: 0`), which a
  clustered light grid needs. Clustered forward is **Not yet**: when a
  measured scene needs more than 8 lights on one mesh, it is added for
  WebGPU/native with this as the WebGL2 path; the light array's layout is
  the one a cluster lookup would index.
- **Shadows: one directional light, cascaded** (1–4 cascades, default 3,
  2048² each in a `Depth32Float` array), split by Unity's and Godot's
  practical blend of logarithmic and uniform, stabilised by fitting each
  cascade to a bounding sphere and snapping it to texels so it does not
  shimmer as the camera moves, filtered by a comparison sampler with PCF,
  biased by slope and normal offset. Casters behind the near plane are
  clamped in the vertex stage ("pancaking") rather than through
  `unclipped_depth`, which needs `DEPTH_CLIP_CONTROL`, absent on WebGL2.
  Spot and point shadows are **Not yet**.
- **`Environment3D`** (on the camera or one world entity, Godot's
  `WorldEnvironment`): background (colour, a gradient sky, or an HDR
  panorama), ambient light (a colour or taken from the sky), distance and
  height fog. With a panorama it also lights: a diffuse irradiance as nine
  spherical-harmonic coefficients (CPU, from a downsampled copy) and a
  prefiltered specular cube with a split-sum BRDF table (GPU, fragment
  passes from a separate source texture into a separate target cube —
  WebGL2 has no compute, and GL cannot sample a texture it draws into),
  made once per load and on hot reload. A panorama larger than the
  adapter's `max_texture_dimension_2d` (2048 guaranteed on WebGL2) is
  downsampled first. Without image-based light, metals render black, which
  is the first thing a user would see on an imported model.

### Models: glTF

**Built (stage 143)** for parsing and assets — the crate, the refusals,
`Models` and the sub-asset paths, meshes into `Meshes`, materials as
surface materials, images through `Textures`, hot reload — see *A glTF
file is parsed from bytes, refused whole or stored as parts under
sub-asset paths*. **Built (stage 144)** for the scene half — the node
tree as a prefab, instances following re-imports, import settings, the
browser's thumbnail and Instantiate — see *A model is a prefab its file
generates, its records named by node paths*. Skins and animations are
154–155's.

- **`fanalor-gltf` parses bytes, `fanalor-assets` fetches them.** `gltf` with
  `default-features = false` and `utils`, `names`, `KHR_lights_punctual`,
  `KHR_materials_unlit`, `KHR_texture_transform`,
  `KHR_materials_emissive_strength` — its default `import` feature reads
  the file system, decodes images with its own `image` and base64 0.13, and
  would bypass the asset root, the web funnel and `Textures`. Documents are
  read with `Gltf::from_slice`; buffers and images are resolved by
  `fanalor-assets` through the one asset funnel; `data:` URIs are decoded in
  house (the workspace `base64`).
- **A model's meshes become `Mesh3D`s, its materials surface materials,
  its images textures** (PNG and JPEG — the workspace `image` gains
  `jpeg`), its node tree entities with `Transform3D` and `MeshInstance3D`,
  its skins `Skin3D`, its animations clips over those entities. Tangents
  missing from a file are generated with `bevy_mikktspace` (no runtime
  dependencies, no `unsafe`; the `mikktspace` crate forces a second, stale
  maths crate and is c2rust output with `unsafe`).
- **What it cannot draw it says.** A file whose `extensionsRequired` names
  an extension we do not read (Draco, meshopt, KTX2/BasisU, WebP) is
  refused with that name. `COLOR_0`, `TEXCOORD_1` and morph targets have
  no place in `Vertex3D`; they are warned once and ignored.
- **A model in a scene is a prefab instance of the file** — Unity's model
  prefab, Godot's imported scene. Dropping it in makes an instance that
  follows the file on re-import, keeping what the instance overrides
  (stage 64's machinery, unchanged). The model's records get ids derived
  from each **node's path** (names from the root, an index only where
  siblings share a name), so a re-export that keeps the tree keeps every
  override; the entities of an instance are `SceneId::derived` from the
  instance root and the record, which are UUID v7 carrying the root's
  timestamp, so they sort among their instance as every derived id does.
- **Import settings beside the file**: `crate.glb.import.ron` (scale,
  colliders to generate — convex hulls or a static mesh —, material
  overrides by name), Godot's `.import` files. Missing means defaults.
  Saving them re-imports the model and re-syncs every instance, as a
  prefab's save does.
- **Untrusted input.** A buffer URI may name only a file under the asset
  root (no `..`, no scheme other than `data:`), counts and indices are
  checked against their buffers before use, and sizes are capped; a model
  that fails a check is refused with the reason, never partly spawned.

### Physics: `parry3d` geometry, our dynamics

The decision that most needed weighing. Three options:

1. **In-house, as 2D.** Consistent with "writing those in-house is the
   point". But in 3D the narrow phase — GJK/EPA, convex–convex manifolds,
   triangle-mesh contacts with their internal-edge problems, the BVH under
   them — is most of the work and most of the bugs, and it is the part a
   game author cannot see past: a crate that falls through a mesh's seam is
   a broken engine. Godot is the evidence: it wrote its own 3D physics and,
   in 4.6, made Jolt the default for new projects.
2. **`rapier3d`.** High quality and current (0.36). But it is a complete
   engine with its own sets of bodies, colliders, joints and islands —
   the second world the 2D physics decision refused, which must be
   synchronised with ours every step. Its knobs would also differ from
   2D's, so the same scene concept would behave differently by dimension.
3. **`parry3d` for geometry, the dynamics ours** — Avian's shape. Parry is
   a library of shapes and questions about them: contact manifolds with
   feature ids (what warm starting matches on), ray and shape casts, time
   of impact, a BVH. It has no world and no bodies. `fanalor-physics3d`
   owns everything that is engine: bodies stored in place in the `World`,
   integration, the broad phase, the solver (stage 11b's TGS Soft — sub-step,
   relax, restitution — with the same `SolverParams` names), warm starting,
   sleeping islands, events through the same channel, sensors, layers,
   CCD, the character controller, joints, rewind.

**Chosen: 3.** It keeps the part that is the engine's own design in-house
and adopts the part that is numerical geometry, which is where this repo
already draws the line: `rustybuzz` shapes text and `fontdue` rasterises
it, the runs, fallback and layout are ours. The 2D and 3D solvers share a
design and a vocabulary, so tuning learned in one carries to the other.

**Bodies, children and compounds** — decided here, because glTF models
(143–144) and the sample's characters, crates and doors depend on it.
Today `hierarchy::can_parent` refuses a physics entity as a child *and* as
a parent (`HierarchyError::PhysicsBody`, through `takes_part_in_physics`).
In 3D that would forbid a character with its model under it, a crate made
of several nodes, and every import-generated collider. So, for 3D:

- **A `RigidBody3D` (or `CharacterBody3D`) is a root.** It may not be
  parented; the solver reads and writes its `Transform3D` as world space,
  as 2D does.
- **Non-physics children of a body follow it** through the hierarchy: a
  model, a skeleton, a light, a camera arm.
- **A `Collider3D` on a body's descendant** (with no other body between)
  **joins that body's compound shape**, its pose relative to the body
  composed from the hierarchy at gather — Unity's, Godot's and Avian's
  rule. Mass and inertia are summed over the compound.
- **A `Collider3D` with no body above it is static**, its world pose
  composed from the hierarchy: a level model's generated mesh colliders
  stay under the level's root. Moving a static collider's ancestor
  teleports it, as moving a static body does.
- `takes_part_in_physics` learns the 3D components and `can_parent`
  enforces these rules per dimension; a file that breaks them is warned
  about on load and left alone, as today.
- **2D gains the free half**: a 2D body may have non-physics children too
  (they follow; the solver does not care). 2D compound colliders are **Not
  yet** — they touch the 2D solver's gather, which this release does not
  reopen.

**Versions and the gate.**

- `parry3d` 0.31 depends on `glamx` 0.3, which needs `glam ^0.33.7`. The
  workspace's `glam = "0.33.3"` is a caret requirement, so the lock simply
  resolves to the newest 0.33: one `glam`, and parry's `Vector` *is*
  `Vec3`. The cost: the workspace's glam is now tied to parry's (glam 0.34
  is out; we move when parry does). parry's `enhanced-determinism` stays
  off — it turns on glam's `scalar-math` for the whole workspace.
- **Revisit** if stage 148's benchmark gate fails after tuning (in release,
  on the CI runner, 60 Hz with default `SolverParams`): a ten-box stack
  must keep its top box within 1 cm and 1° of where it settled after 10 s,
  and a 1000-body pile must step in under 4 ms median. Then `rapier3d`
  becomes the fallback *behind the same components* (`RigidBody3D`,
  `Collider3D` live in `fanalor-scene` and do not change), the user decides,
  and this entry records why. **Measured at stage 148: both pass**
  on the development machine; CI's `physics3d-gate` job times it on the
  runner, and that number is pending — see *3D bodies step through
  parry's manifolds and our TGS Soft*.
- The two physics worlds never interact. Both step in core's fixed tick,
  2D then 3D, each only when it has bodies.

### Fixed-step pose interpolation, both dimensions

Bodies move in core's fixed tick and are drawn at their last tick's pose,
so at a display rate that is not a multiple of the tick a followed body
judders — in 2D today, and worse under a third-person 3D camera.
`physics_interpolation` (`default.render.ron`, off by default, on in the
`--3d` template) draws every body, character and `InterpolatedPose`-marked
entity at its pose blended between the last two ticks by the frame's
leftover fraction — Godot 4.3's physics interpolation, Unity's
`Rigidbody.interpolation`. The blend is a draw-time override fed into
`WorldTransforms2D`/`3D`, never a write to the component, so game code,
physics and the network read the true pose; children follow because they
compose from the blended root. `reset_interpolation(entity)` (Godot's
`reset_physics_interpolation`) makes a teleport not slide. Camera rigs
read the drawn pose.

### Mouse look

A 3D game needs it and `Input` cannot yet give it: `Input::mouse_delta` is
made from cursor positions, so it stops at the screen edge, `Binding` has no
mouse-motion variant, and nothing grabs or hides the cursor. So
`fanalor-core` gains (stage 151, before characters and camera rigs):
`DeviceEvent::MouseMotion` deltas as a raw motion; a mouse-axis binding
(`MouseMotion { axis, scale }`) the action map can bind look actions to,
beside the right stick; cursor grab (`Locked`, falling back to `Confined`
where a platform has no lock) and visibility through `fanalor-core`, the
only crate that names `winit`; web pointer lock, which the browser grants
only during a user gesture — asked for at the end of a frame that saw one,
as fullscreen is. The grab is released on focus loss and, in the editor's
play mode, on Esc, so a playing game can never trap the editor's cursor.

### The editor in 3D

**Built** (stage 145): the switch, navigation, the grid and the preview
sun and sky — the first three bullets — see *The editor's 3D view is a
pivot, a turn and a distance, drawn through no entity* under Decisions.
**Built** (stage 146): picking, the marquee, the drop and the selection
outline — the "Picking" bullet — see *The 3D view picks through an ID
pass, read back a frame later, and boxes on the CPU*.
**Built** (stage 147): the gizmos, the overlays and the camera inset —
see *The 3D gizmo is the 2D one's screen-space handles, laid out in
points and dragged in world space*. A surface material's live preview
is not built.

- **One editor; the scene view switches.** A toolbar toggle chooses 2D or
  3D; a scene opens in the view it was last shown in, else in 3D when it
  holds any `Transform3D`, else in `editor.ron`'s `default_view` (Godot
  switches its main tab by the scene's root the same way).
- **Navigation**: right mouse held flies (WASD/QE, the wheel changes speed,
  Shift is faster — Unity and Unreal); middle mouse orbits a pivot,
  Shift + middle pans, the wheel dollies toward the pivot (Godot; Alt + left
  orbits as in Unity); `F` frames the selection, as in 2D; numpad 1/3/7 and
  a clickable axis widget give front/right/top, numpad 5 toggles
  orthographic (Blender and Godot). A grid on the ground plane fades with
  distance.
- **A preview sun and sky** light a scene that has no light or
  environment of its own, in the editor only and never saved (Godot 4's
  preview environment), so a model dropped into a new scene is seen lit;
  a toolbar toggle turns them off.
- **Gizmos are hit-tested in screen space**, the 2D decision carried over:
  arrows, plane squares and rings are projected and tested against the
  pixels they are drawn at, with the same grab margin, at a constant screen
  size; an axis seen end-on fades and cannot be grabbed (Unity). Local and
  global space, pivot or centre of the selection, grid and angle snapping
  through stage 85's `snap.rs`. One `Gizmo` still serves the three tools.
- **Picking is an ID pass**: the 3D view's draw list drawn once more into
  an `Rgba32Uint` target holding the id and the depth's bits (stage 146:
  WebGL2 copies no depth texture and reads integers back only as four
  channels), and the pixels under the cursor read
  back — the entity, and with the depth the world point under it (a drop
  lands on the surface). Unity picks the same way. The 2D decision's
  principle — *one definition used twice*, so a click selects what is
  visible — now means the draw list and not a CPU copy of it: skinned
  meshes, alpha-masked leaves and billboards pick by what they show.
  Marquee selection tests world bounds against the marquee's sub-frustum
  on the CPU. Icons (lights, cameras, sound sources) are screen-space
  handles tested before the ID pass, like gizmo handles.
- **A selected `Camera3D` shows its picture** in an inset of the view
  (Unity's camera preview); a surface material's inspector shows a live
  lit preview of it.

### Animation, prefabs and replication over both transforms

Generic from the stages `Transform3D` appears in (133–134), not
retrofitted:

- **Prefabs** (**built, stage 133**): an instance's placement is its root's transform, whichever
  it is: `Placement`, `From` both transforms. Every place that today names
  the root `Transform` takes it — `prefab::spawn`, `sync`, `compare`
  (a root's transform is never an override), `apply` (the file's own root
  transform is kept), `fragment` (a prefab made from a selection is zeroed
  at its root), `variant`, and the replication client's prefab spawn.
  Missing one would let a moved 3D instance root record an override, and
  Apply write a world placement into the prefab.
- **Keyframes** (**built, stage 134**): `Value` gains `Vec3` and `Quat`;
  `Property` gains `Translation3D`, `Rotation3D`, `Scale3D`. A rotation
  mixes the short way
  (`slerp`, the 2D angle rule in its 3D form) in crossfades, blend trees
  and layers; additive layers compose rotations by multiplication.
- **Interpolation** (**built, stage 134**): `Interpolate for Transform3D`
  (lerp, slerp, lerp) — the trait stage 115 made for exactly this.
  Prediction's error metric is `Placement::distance`, over either
  transform.
- **Interest** (**built, stage 134**): the server's `Place` takes either
  transform. A 2D entity is placed at its (x, y); a 3D entity in the same
  grid at its
  **(x, z)** — the ground plane, Unreal's 2D spatialisation for 3D worlds —
  with the final relevance test a 3D distance, so a tall level costs
  nothing extra and a flying entity is still out of range. A game's
  interest points are `InterestPoint::{D2(Vec2), D3(Vec3)}`; a point sees
  only entities of its own dimension. Until 134 a 3D entity would have no
  place and be relevant to everyone, so this lands with the transform, not
  with the wire form.
- **Wire form (156)**: `Transform3D`'s is its translation as three `f32`s,
  its rotation as the **smallest three** (Gaffer on Games' snapshot
  compression: drop the largest component, send its index in 2 bits and
  the others in 15 bits each — 6 bytes, **at most 1.5 × 10⁻⁴ rad**
  (0.0085°) of error, measured worst case 1.48 × 10⁻⁴ over 2.5 M
  quaternions), canonicalised so one rotation is one byte string and an
  unchanged entity is unchanged in the delta, and its scale as one `f32`
  when uniform. 16 bits a component (7 bytes, under 10⁻⁴) was not worth a
  byte for a drawn pose. Bounded, bit-packed positions are **Not yet**.
- **Lag compensation (156)** for 3D is `fanalor-physics3d`'s pose ring over
  `Collider3D` shapes, queried by ray or shape at the client's view time,
  with stage 128's `max_rewind` bound unchanged.

### 2.5D bridges

- **`Sprite3D`**: a texture or an atlas frame as a quad in the 3D pass,
  `pixel_size` world units per texel (Godot's default 0.01), `billboard:
  None | Full | YAxis`, alpha mask or blend, shaded or unlit, casting
  shadows when masked. `SpriteAnimation` drives its frame as it drives a
  `Sprite2D`'s. Sorted by depth with the other transparent draws; it has no
  `sort_order`.
- **A 2D scene on a 3D surface** is stage 84's render texture: a
  `Camera2D` with a `CameraTarget` draws into `x.rendertexture.ron`, and a
  surface material names that file as a texture. A 3D camera can draw into
  one too (a security monitor, a minimap shown by the HUD). A camera never
  draws a surface showing its own texture (stage 84's rule, applied to
  materials). Pointer input on a 3D surface's UI is **Not yet**.
- **The HUD over a 3D entity**: `Camera3D::world_to_viewport` and a
  `UiFollow` component that places a `UiRect` over an entity's projected
  position — a name tag, a health bar — working for either dimension.

### 3D audio

`AudioSource` and `AudioListener` stay one component each. A source is
spatialised against the listener of its own dimension: a 2D source by
today's pan in the plane, a 3D source by `fanalor_audio::spatial3d` —
distance attenuation by the same curve, an equal-power pan from the source's
direction in the listener's frame (its world `Transform3D`: right is +X,
forward −Z). With no listener of its dimension a source plays unpositioned,
as today with none at all. Head-related filtering and Doppler are **Not
yet** (Godot and Unity both ship plain panning as the default).

### WebGL2 is the floor

Every 3D stage runs on WebGPU and on WebGL2 in the web test harness, so the
design keeps to `downlevel_webgl2_defaults`: no storage buffers, no
compute, 16 KiB uniform blocks, 16 vertex attributes, a 255-byte vertex
stride, 15 inter-stage variables, no `DEPTH_CLIP_CONTROL`, 2048² textures
guaranteed, and no reversed-Z precision gain. Where WebGPU or native could
do better (clustered lights, compute prefiltering, histogram exposure), the
WebGL2-capable path is built first and the better one is a Not-yet.
`docs/WEB.md` lists what differs. The wasm build's size is measured when
`gltf` and `parry3d` arrive and recorded there.

### Not in 0.5

Global illumination (baked or real-time), lightmaps, reflection probes;
SSAO, SSR, TAA, depth of field, motion blur; spot and point shadows;
clustered lighting; histogram auto-exposure; terrain rendering and editing;
LOD and occlusion culling; decals; 3D particles; morph targets; 3D inverse
kinematics and ragdoll tooling; 3D navigation meshes (`fanalor-nav` stays a
2D grid); vehicles; a 3D text label; order-independent transparency;
pointer input into a UI shown on a 3D surface; HRTF and Doppler; 2D
compound colliders; a shader graph. Each is a later stage with its own
spec, not scaffolding in this one.

### Rejected

- **3D as a parameter of 2D** (a `z` on `Transform`, a depth buffer on the
  sprite pass, `Vec3` vertices): every 2D entity would pay for a dimension
  it does not use, and painter's order and depth testing are different
  mechanisms, not settings of one.
- **One 3D `Transform` for both**, Unity's and Bevy's: decided against in
  "When 3D arrives", for the per-entity cost our storage avoids. The price
  is that a shared system is generic over two types; 133–134 pay it once.
- **A project mode** (a 2D project, a 3D project): a 3D game with a 2D HUD
  and a 2D game with a 3D background are both normal.
- **Two `World`s**, Godot's two trees: we have an ECS, which already
  separates by component.
- **"All 3D shots before all 2D shots"** as a hard order: it forbids a 3D
  picture over a 2D one. A tie-break at equal priority gives the same
  default and keeps that possible.
- **Physical light units as a different stored value** (Godot's
  `light_intensity_lumens` beside `light_energy`): switching would change
  every scene's look or need a rewrite. One stored value, two views.

## Decisions

### No ECS crate (`hecs`, `bevy_ecs`, …)

Deliberate. Writing our own is the point of the project. The trap is that a
Bevy-style archetype ECS in Rust needs `UnsafeCell`, `TypeId` erasure and manual
aliasing proofs in every query — a subproject, not a module.

**Therefore the first ECS is the simple one**, and it is what `fanalor-ecs` now
contains: generational `Entity` handles plus one sparse set per component type,
zero `unsafe`. Insert, remove and lookup are O(1) and each component type
iterates contiguously. The weak spot is multi-component queries, which walk one
set and look the rest up per entity.

Archetypes come later, driven by profiler output, not by aesthetics.

Two invariants the tests pin down, both of which fail silently if broken:

- **Generations must be checked on every access.** An index is recycled after a
  despawn, so a stale handle would otherwise read and write whichever entity
  took the slot.
- **`World::despawn` must clear the storages before bumping the generation.**
  Bump first and every storage sees a stale handle, refuses to remove anything,
  and leaks one component per dead entity forever.

### `glam` instead of a `fanalor-math` crate

The no-frameworks rule targets engine architecture — ECS, scene graph, render
graph — not leaf libraries. `glam` is a leaf: SIMD vectors and matrices with no
opinion about how a game is structured, so depending on it costs no design
freedom. Hand-written matrix maths would teach nothing and is prime territory
for silent sign and transpose errors.

It is used directly in `fanalor-render` and re-exported from there. A
`fanalor-math` facade wrapping it would be a crate with no code in it.

### `egui` for the editor UI, with our own wgpu backend

The no-frameworks rule targets engine architecture. A UI toolkit is not that:
egui has no opinion about entities, render graphs or asset loading, and writing
one would be a project on its own for no lesson this repo is trying to teach.

`egui-wgpu` — the official backend — is pinned to `wgpu = "29.0"`, so pulling it
in would give the build two incompatible copies of wgpu, whose `Device` types
are different types. The backend is therefore ours, in
`fanalor-render::egui_backend`, and it is only ~400 lines because egui hands a
backend nothing harder than a vertex buffer, an index buffer and texture deltas.

`fanalor-render` depends on `epaint`, not `egui`: the render layer deals in
triangles and knows nothing about widgets or layout. `egui` itself is a
`fanalor-core` dependency, alongside `egui-winit`.

Two things a hand-written egui backend gets wrong silently, both pinned by
tests in `tests/headless_egui.rs`:

- **egui's textures are gamma-encoded, and its blending happens in that space.**
  They upload as `Rgba8Unorm`, never `Rgba8UnormSrgb`, and the shader converts
  at the end. Letting the sampler convert as well darkens everything.
- **The same applies to the viewport image.** The scene target is sRGB so its
  own blending is right, so egui samples it through `RenderTarget::raw_view`, a
  second view in the non-sRGB format. `view()` there costs a visible darkening
  that no validation layer reports.

### The editor owns the editor camera

`fanalor-core` used to read `WASD`, the wheel and `R` in `App::update` and fly
`Renderer::camera` with them. That made the platform layer decide what a pan
gesture is, and handed editor bindings to any game taking the no-UI path.

Checked against the engines that have already answered this:

- Unity's scene camera is `Editor/Mono/SceneView/SceneView.cs`, in the
  `UnityEditor` assembly; `SceneView` extends `EditorWindow`.
- Unreal navigates through `FEditorViewportClient`, an editor-module type.
- Godot handles 2D navigation in `CanvasItemEditor`, an editor plugin, not in
  `Camera2D`.
- Bevy ships no controller in `bevy_render`.

Unanimous: **the render layer exposes a camera, the tool decides how it moves.**
Navigation therefore lives in `fanalor-editor::camera2d::ViewportCamera2D`, and
`App::update` touches no camera at all.

Two consequences worth stating:

- **Scroll and keyboard scoping to the viewport are both ours, not egui's.**
  `ViewportCamera2D` reads `InputState::smooth_scroll_delta` only when
  `response.hover_pos()` is `Some`, so a scroll over the hierarchy never
  reaches it regardless of what egui does with the delta elsewhere. A
  `ScrollArea` does additionally zero `smooth_scroll_delta` once it has
  actually scrolled — gated on `scrolling_up || scrolling_down`, so a list
  that fits entirely, or one already at its end, leaves the delta untouched —
  but that is a courtesy to *other* consumers of the delta, not the reason
  `ViewportCamera2D` gets this right; using the raw delta instead of the
  smoothed one is what let the old code get it wrong, by zooming the scene
  on a scroll over the hierarchy. Keys get no such courtesy at all: `keys_down`
  is populated from the raw `Event::Key` regardless of focus, and
  `count_and_consume_key` only strips matched events out of `self.events`,
  never out of `keys_down`, so `i.key_down(Key::W)` reads true with a text
  field focused. `ViewportCamera2D::navigate` therefore gates keys on two
  things of its own: `response.hovered()` scopes them to the viewport, and
  `Context::egui_wants_keyboard_input` backs off again while a widget holds
  focus.
- **Zoom is clamped, in the layer that divides by it.** `Camera2D::zoom` is
  private behind `set_zoom`, which clamps to `MIN_ZOOM`..=`MAX_ZOOM` and refuses
  `NaN`. Godot does the same (`CLAMP` in `EditorZoomWidget::set_zoom`); so does
  every editor that has shipped a zoom control. Steps are multiplicative for the
  same reason theirs are — a notch should feel the same at any magnification.

`viewport_to_world` / `world_to_viewport` sit on `Camera2D` rather than in the
editor because the projection lives there. Picking, gizmos and a grid overlay
will all want them.

### wgpu over raw Vulkan or OpenGL

wgpu gives Vulkan/DX12/Metal/GL/WebGPU from one
codebase, enforces resource lifetimes through `Drop`, and validates at API level
— which removes the whole class of "forgot to delete the GPU object" bugs.

### Draw order is a sort key on the sprite, not a Z

This is a 2D engine with no depth buffer — `depth_stencil: None` in every
pipeline — so what covers what is decided entirely by the order geometry reaches
the GPU. That order used to be `World::query2`'s, which is sparse-set storage
order, and a sparse set fills the hole left by a removal with its last element.
Despawning one entity could therefore reorder two unrelated overlapping sprites.
Alpha blending is order-dependent, so that was a rendering bug before it was a
picking bug.

`Sprite::sort_order` is an `i32`, and `SpriteBatch::from_world` sorts on
`(sort_order, entity.index())` before emitting vertices.

- **An integer, not a float.** Unity's `sortingOrder` and Godot's `z_index` are
  both integers. Ties are then exact rather than dependent on a float's
  representation.
- **`entity.index()` breaks ties, and that half matters most.** Without it,
  everything sharing the default `sort_order` of 0 — which is the common case —
  falls straight back to storage order, and the fix would fix nothing.
- **Named `sort_order`, not `z_index`.** Godot's name describes an axis it has
  no relation to. `Sprite::sort_order`'s own doc comment already reserves the
  point: when a real Z eventually exists, the name has to still be free.

Picking uses the same ordering, in `fanalor_scene::pick::sprite_at`. One
definition used twice: if they diverged, a click would select something other
than the sprite whose pixels are visible.

The hit test carries the point into the sprite's local space and compares
against the unit quad, rather than building an oriented bounding box. Rotation
and non-uniform scale then need no separate code path. A transform whose
determinant falls below a named `MIN_DETERMINANT` (`1e-12`) is rejected before
the inversion — deliberately not `f32::EPSILON`, which is a *relative*
precision figure, the gap between `1.0` and the next representable float, and
would as an absolute floor reject a sprite that is small but perfectly
invertible and legitimate. `1e-12` is instead the determinant of a uniform
scale of one millionth of a world unit, far below one pixel even at the
camera's closest zoom, so the guard is about intent rather than about
`Mat3::inverse` breaking down: a singular matrix returns NaN rather than
panicking, and every comparison against NaN is false, but `inverse_or_zero`
would be worse — a zero matrix sends every point to the origin, which is inside
the quad, so a collapsed sprite would be pickable everywhere.

Rejected: **pixel-accurate hit-testing**, which is what `bevy_sprite`'s picking
backend does. It can, because each of its sprites carries its own texture and
therefore its own alpha. Sprites here carry an optional texture too as of
stage 12b, but `pick::sprite_at` does not read it — picking is still the same
quad test against every sprite's local space, textured or not, until
pixel-perfect hit-testing is built on top of that per-sprite alpha.

### When 3D arrives: one world, two render paths

**Made concrete by "3D: a parallel subsystem (stage 132+)"** and the entry
after this one. Everything below still holds, with one change: today's
`Transform` is renamed `Transform2D` (stage 132) so the pair is symmetric.
The text is kept as the record of why.

**Nothing in this entry is built.** The engine is 2D today and CLAUDE.md forbids
building 3D scaffolding early. This records the *shape* 3D will take, so that
decisions made now — a scene file format above all — are not made accidentally
against it. It is a direction, not a design; 3D gets its own spec when there is
code for it.

#### What the established engines actually do

| Engine | Scene model | Render path | Transform | Physics |
| --- | --- | --- | --- | --- |
| **Godot** | Two trees: `CanvasItem` and `Node3D` | Two paths, separate by design | `Transform2D` and `Transform3D` | Two engines |
| **Unity** | One `GameObject` graph | 2D is an orthographic camera over the 3D path | One, always 3D | Box2D and PhysX |
| **Bevy** | One `World` | Two render subgraphs, `Core2d` and `Core3d`, one per camera | One, always 3D | Third-party, per-dimension |
| **Unreal** | 3D only | 3D only — Paper2D sprites are quads in the world | One, 3D | One |

Two things are unanimous and one is not.

**Unanimous: the render path splits, and so does physics.** Not one path with a
flag — separate paths. Bevy's `Core3d` runs a depth prepass and `Core2d` does
not; Godot's canvas renderer and its 3D renderer share only low-level GPU
resources. Nobody parameterises one into the other, because the differences are
not parameters: depth testing versus painter's order, frustum versus rectangle,
per-pixel sorting versus a sort key.

**Not unanimous: whether the scene model splits.** Godot duplicates it. Unity and
Bevy share it and pay for 2D objects carrying a 3D transform they never use.

#### What Fanalor will do

**One `World`, following Unity and Bevy.** Godot splits its *scene tree*; we do
not have one, we have an ECS. Copying that split would mean two `World`s, and
with it the duplication Godot lives with — two cameras, two physics, two of
everything above the renderer. `fanalor-ecs` will never learn that 3D exists.

**Separate render paths, following Godot.** The camera component selects the
path: a 2D camera gets no depth buffer and draws in `sort_order`; a 3D camera
gets a depth buffer and a frustum. `fanalor-render` grows a second path, not a
branch inside the first.

**`Transform` and `Transform3D` as separate components in that one world.** This
is the one place we deviate from both favourites, and the deviation is earned by
the storage we chose. Unity and Bevy cannot do this: their transform is a single
type on a single component slot, so a 2D sprite pays for a `Vec3` and a rotation
quaternion it never reads. Our ECS is one sparse set per component type, so an
entity holds whichever transform it needs and a query costs nothing for the other.
Godot reaches the same outcome through separate node types; we reach it through
separate components, which is the ECS-native form of the same idea.

**Consequences for code written today**, all of which CLAUDE.md already requires:

- `Vertex::position` stays `[f32; 2]`. 3D gets its own vertex type rather than a
  widened one, so a sprite never carries a dead Z.
- The 2D path never gains a depth buffer, before or after 3D exists.
- `Sprite::sort_order` stays 2D. 3D sorts by depth; these are different
  mechanisms, not one mechanism with a parameter.
- **A scene file records which of the two an entity is**, and records a 2D
  transform as two floats rather than three. This is the decision this entry
  exists to protect: a file format is the one thing that cannot be refactored
  freely later, because files written in the old shape already exist.

#### Rejected

- **Two worlds, Godot-style.** Buys clean separation at the cost of duplicating
  every subsystem above the renderer. Godot accepts that trade because its scene
  tree is the engine's central abstraction; ours is the ECS, and an ECS already
  separates by component.
- **One 3D transform for everything, Unity- and Bevy-style.** Simpler, and it is
  what both of our reference engines do — but it taxes every 2D sprite forever
  for a dimension the engine may not use for years, and our component storage
  makes the tax avoidable. Revisit if sharing systems between 2D and 3D turns out
  to matter more than the per-entity cost.
- **3D only, Unreal-style, with 2D as quads in a 3D world.** Coherent, and it is
  why Unreal has no 2D/3D split to maintain. Rejected because 2D is what this
  engine is for right now, and paying 3D's costs to get it would be backwards.

### 3D is a parallel subsystem in the one world; names come in pairs

Stage 132+, decided with the user before 0.5 began; the design is the
top-level section "3D: a parallel subsystem (stage 132+)".

- **Shape**: Godot's — separate transforms, cameras, physics engines and
  render passes per dimension; one ECS, asset system, scene and prefab
  format, editor, audio, input, networking, hot reload and UI. Unity's
  templates-as-defaults and paired component names; Bevy's per-camera
  pipeline choice and reversed-Z; Avian's parry-plus-own-solver physics;
  Unreal's ground-plane interest grid.
- **Priorities**, in the user's order: comfort for the game developer,
  then code that is easy to keep developing. Breaking changes that buy
  either are accepted: `Transform` → `Transform2D` (and its siblings) with
  a format version bump, a loader migration and `cargo xtask migrate`.
- **Frame**: shots by priority, 3D before 2D at equal priority; a shot
  over one of the other dimension is a transparent overlay, graded
  unpremultiplied; then the HUD once.
- **Generic from the start**: prefabs (every root-transform user),
  keyframes, interpolation, prediction and interest take either transform
  in the stages `Transform3D` lands in (133–134).
- **Physics 3D**: `parry3d` for collision geometry, the dynamics written
  here on the 2D solver's design; a body is a root whose non-physics
  children follow and whose descendant colliders form its compound;
  `rapier3d` is the recorded fallback behind the same components if the
  stage-148 benchmark gate fails. Fixed-step pose interpolation, opt-in,
  for both dimensions.
- **Lighting**: forward with a per-object list of 8 lights (WebGL2 has no
  storage buffers for clusters); one cascaded directional shadow;
  standard metallic-roughness materials, unlit, and custom WGSL surface
  functions in the same `.material.ron` format as sprite materials.
  Light units: one stored `energy`, shown as unitless (default) or as
  lux/lumens/candela with a camera exposure, manual or automatic.
- **Input**: raw mouse motion, a mouse-axis binding, cursor grab and web
  pointer lock, for mouse look.
- **Not yet**: the "Not in 0.5" list in that section.

### Scenes are RON, and unknown components survive

**Serialization cannot live in `fanalor-ecs`.** That crate stores components as
`HashMap<TypeId, Box<dyn ErasedStorage>>`, and `ErasedStorage` exposes only
`remove_entity` and a downcast — there is no way to enumerate which types a
`World` holds, or to serialize a storage without already knowing `T` at compile
time. `fanalor-ecs` also has zero dependencies on purpose; adding `serde` there
would end that. The list of persistable types has to live somewhere that both
knows concrete types and is allowed to depend on `serde`, which is
`fanalor-scene::format::ComponentRegistry`. `register::<T>("Name")` closes over
`T`, and saving walks the registry rather than the storages.

**The registry is keyed by a chosen name, not a Rust path.** `register::<Sprite>
("Sprite")` writes `"Sprite"` to the file, not `fanalor_scene::sprite::Sprite`.
Renaming or moving the type in code then does not silently orphan every scene
that already references it — the name on disk and the name in code are two
things, deliberately, and only one of them is allowed to be free to change.

**`SceneId` is UUID v7.** A v7 carries a timestamp in its high bits, so sorting
by id sorts by creation order. `to_scene_file` writes entities in `SceneId`
order, which is what makes a save both deterministic — the same world always
serializes to the same bytes — and append-friendly in a diff, since a newly
created entity's id sorts after every existing one instead of landing in the
middle of the file. A v4 id would force a choice between those two properties;
v7 buys both from the same field.

**Unknown components are preserved and written back**, not dropped. On load, a
component name the registry does not recognise is kept unparsed in
`UnknownComponents`, a `BTreeMap<String, Box<ron::value::RawValue>>` on that
entity, and `log::warn!` names it once; on save, those raw values are merged
back into the entity's map alongside whatever this build did understand.
Checked, not guessed at:

- **Unity** drops a component's data the moment it saves a scene containing one
  whose script cannot be resolved — the well-known "Missing (Mono Script)"
  failure mode. Rejected: it is the one behaviour here that destroys work,
  silently, the instant an editor with an older or incomplete plugin set
  touches a file someone else built.
- **Godot** keeps a node's serialized properties even when its script is
  missing. Adopted: a build that does not know `Physics` can still open a
  scene, move a sprite, and save without deleting the `Physics` line it cannot
  read.

`RawValue` rather than `ron::Value` is what makes the preserved side exact
rather than approximate: `Value` has no struct variant, so a component would
round-trip through it as a brace-and-quoted-key map with its fields resorted
alphabetically, and its deserializer rejects enums outright. `RawValue` is
`#[repr(transparent)]` over the original RON text, so an unknown component's
field order, syntax and any enum it contains survive untouched, not merely its
data.

**A known component that fails to deserialize is an error, not a preserved
unknown.** The two look similar — both are "a component in the file this call
cannot turn into a live value" — but they mean opposite things. Unknown means
"not mine, do not touch"; a registered name whose data does not fit the type
means "mine, and broken", and preserving that as if it were foreign would
silently keep broken data alive across every future save instead of surfacing
it once. `from_scene_file` therefore rolls back every entity a failing load
spawned rather than committing a partial world.

**`Scene ▸ Open` loads before it despawns** (`scene_file::open`). The obvious implementation clears
the world and then loads, but a typo'd path, a corrupt file or an unsupported
version then leaves the user with an empty scene and nothing to show for it —
and `from_scene_file`'s own rollback cannot help, because the despawning
happened outside the call it protects. The menu instead captures the entities
already in the world, loads — which only ever adds — and despawns the captured
set once loading has reported success. A failed open is a no-op: the scene is
exactly what it was. This is the all-or-nothing guarantee above, extended past
the function boundary it would otherwise stop at.

**What is "in the scene" is decided by identity, not appearance.** `Save`,
`Open`, `Clear` and the hierarchy list all query `SceneId`. They used to
disagree — two of them queried `Sprite` instead — and only agreed in practice
because every spawner happens to insert both components together. The first
entity to break that pairing, such as one loaded from a file with no
`"Sprite"` component, would have been visible to some of the four and
invisible to the rest: listed but not cleared, say, or cleared but not saved.
One question asked four times needs one answer. The useful corollary is the
other direction: an entity with a `Sprite` and no `SceneId` is deliberately
transient — not listed, not cleared, not saved — so opting out of persistence
is the absence of a component, not an exclusion list someone has to keep in
sync.

**Not a guarantee this design makes: byte-identical output against an
arbitrary input file.** Formatting is the serializer's choice, so a
hand-written file with different indentation, spacing or key order never
round-trips to itself — there is nothing to compare it against but its own
opinion. What is guaranteed, and is what `saving_is_idempotent_through_a_load`
pins down, is narrower and exact: **save, load, save produces identical
bytes.** A file this build already wrote is a fixed point.

### A scene save replaces the file or leaves it alone

**`fanalor_scene::format::save` used to end in `std::fs::write`, which
truncates the destination and then writes into it.** Between those two steps
the file on disk is shorter than both the old scene and the new one, so a
crash, a process kill, a full disk or an I/O error inside that window leaves
a truncated scene file with the previous version gone. This is the only
place in the workspace that writes user data, so it was the only place that
could lose any of it.

**A save now has exactly two outcomes.** `Ok(())` means the file holds the
complete new scene; `Err(_)` means the file is byte-for-byte what it was
before the call, or still absent if it was absent before. There is no third
state — a reader opening the file concurrently sees one whole version or the
other, never a partial one.

The mechanism is the standard one: write the new bytes to a temporary file,
flush them to the physical disk, then rename the temporary over the
destination. Three details are what make that guarantee actually hold:

**The temporary is a sibling of the destination, not in the system temp
directory.** `rename` is atomic only within a single volume; across volumes
it degrades to a copy, which reopens the exact window this change exists to
close.

**`sync_all` runs before the rename, not after.** Skip it and the rename can
reach the disk before the bytes do, and a power loss then leaves the file
renamed and empty — the original destroyed, the replacement never written.

**The temporary name is unique per write**, `<file_name>.<uuid-v7>.tmp`,
reusing the `uuid` dependency the crate already has. Two editor instances
open on the same project then never share a temporary and so cannot
truncate each other's half-written file.

Godot already solves this the same way: it writes a `.tmp` file beside the
destination and renames it over. We take that pattern and depart on one
point — Godot's temporary name is fixed, ours is not. A fixed name
self-cleans, but it means two concurrent writers share one temporary and can
corrupt each other, which is this same bug one level down; Godot lives with
it and has the matching report
([godotengine/godot#956](https://github.com/godotengine/godot/issues/956)).

**`std::fs::rename` does replace an existing destination on Windows.**
Windows 10 1607 and later use `FileRenameInfoEx` with
`FILE_RENAME_FLAG_POSIX_SEMANTICS`, falling back to `MoveFileEx` with
`MOVEFILE_REPLACE_EXISTING`
([rust-lang/rust#131072](https://github.com/rust-lang/rust/pull/131072)).

#### Rejected

- **An in-place write plus a `.bak` copy of the previous version.** Turns one
  truncation window into two — the destination still has a moment where it
  is truncated, and now so does the backup. Scene files already live in git,
  which is a better backup than a sibling file ever would be.
- **The `tempfile` crate.** `NamedTempFile::persist` does the same thing and
  is well tested, but it is about sixty lines against `std`, pulls in
  `fastrand` plus `rustix`/`windows-sys` transitively, and picks the
  temporary's own name. That last point stops being cosmetic in stage 12,
  when a hot-reload watcher starts watching `assets/`: the name of the file
  that appears and vanishes on every save needs to be ours to choose.
- **A fixed temporary name.** The Godot point above, rejected for the same
  reason it costs Godot: it self-cleans, but it lets two concurrent writers
  corrupt each other.

**Known gap, not papered over:** the directory entry itself is not fsynced,
because Windows has no portable equivalent of an `fsync` on a directory
handle. After a power loss the rename may not have reached the disk even
though the bytes did. The consequence is losing that one save, never the
previous file.

### An asset is named by its path, and a bad name draws magenta

**A path is the identity, in an enum.** Bevy chose `AssetPath` as canonical
deliberately and deferred UUIDs — *"everyone uses filesystems... to manage
their asset source files"*
([bevyengine/bevy#8624](https://github.com/bevyengine/bevy/pull/8624)). The
enum shape is what keeps a `Uuid` variant addable later without changing the
scene format's `VERSION`, which matters because a file format is the one
thing that cannot be refactored freely — files in the old shape already
exist.

**`AssetPath` is a security boundary, not a newtype for tidiness.** A scene
file is external input; a raw string in one could name a file anywhere on
the machine, and merely opening the scene would read it. The check lives in
the constructor and `Deserialize` routes through it by hand, because a
derived impl would skip it on the only path that matters.

**The handle is an index and a generation, not a refcount.** Same shape as
`fanalor_ecs::Entity`, so the engine has one idea of a handle. Bevy and Godot
refcount and get eviction for it; here an `Arc` in `Sprite` would cost its
`Copy`, which `batch.rs` and `pick.rs` rely on in per-frame loops, and no
measured memory problem is asking for eviction. `Assets::remove` exists so
the generation is real and testable; when to call it is the part still
deferred.

**A failure draws a magenta checker and the scene still opens.** Same value
the format already states twice — an unknown component is preserved, a
failed Open changes nothing. A path is user data, not a build invariant, so
a moved PNG must not make a scene unopenable. The 1×1 white texture already
in the tree was rejected as the placeholder: it is indistinguishable from a
sprite with no texture, which hides the failure everywhere but the log.

**Loading is synchronous, and that is not a shortcut to undo.** There is no
task system, and building one for this would be the subproject rather than
the module. The placeholder is exactly what an async load must return while
bytes are in flight, so the call site does not change shape when async
arrives.

#### Rejected

- **Refcounted strong/weak handles.** Solves eviction properly in Bevy and
  Godot. Rejected while `Sprite` stays `Copy` and nothing measured asks for
  eviction — see above.
- **A UUID sidecar per asset** (Unity's `.meta`, Godot 4.4's `uid://`).
  Survives a rename, but costs a sidecar and an import step this engine has
  no editor to manage. Failure mode when the sidecar is lost: a silently
  dead reference.
- **Failing the scene load on a missing texture.** Would contradict Open's
  rollback — a moved PNG must not make a scene unopenable.

### Sprites carry a path and a handle, and batch by contiguous runs

**`Sprite` stores both `texture: Option<AssetPath>` and a `#[serde(skip)]`
`texture_handle: Option<Handle<Texture>>`.** The path is the identity a `.ron`
file understands; the handle is a session-local index `Textures::load` fills
in, and nothing on disk ever sees it. `Sprite` loses `Copy` this way —
`AssetPath` holds a `String` — but `batch.rs` and `pick.rs` already take
references, and Bevy and Godot do not treat their sprite component as cheap
`Copy` either.

**Resolving a path into a handle happens outside `from_world`, in the
app/editor wiring that owns `Textures`** — on scene Open, on an inspector path
commit, and whenever code calls `Sprite::set_texture`. `from_world` never
touches the disk, matching Bevy's `AssetServer` and Godot's `ResourceLoader`:
both resolve off the draw loop. Loading inside `from_world` would stall every
frame on a broken path until the miss got cached, and would couple scene
geometry to GPU device lifetime, which nothing else in `fanalor-scene` does.

**`from_world` still sorts by `(sort_order, entity.index())` first, unchanged,
and only then splits the sorted mesh into contiguous same-handle runs.** Unity
and Godot both batch this way — adjacent sprites merge only if they already
share a texture after sort order is decided, never before. Sorting by texture
first would break painter's order, which alpha blending depends on.
Interleaved textures (`A, A, B, A`) become three draws; two sprites naming the
same PNG still share one handle and one GPU texture no matter what sits
between them in sort order — 12a's promise, unaffected by how many draws that
costs.

**No texture and a failed load stay visually distinct**, same values 12a
already chose for the failure case: `None` draws the existing 1×1 white times
the sprite's colour; a path that fails to load draws the magenta-and-black
checker. White-times-colour is what a coloured sprite with no PNG has always
drawn, so keeping it is not a new behaviour — a second, indistinguishable
"missing texture" look would only hide the failure from the render, not the
log.

**The scene format grows a field, not a version.** `texture: Option<AssetPath>`
is `#[serde(default)]`, so a scene written before this stage deserializes with
`texture: None` and opens as untextured white quads. A missing optional field
with a default is not a breaking format change, so `VERSION` does not move.

**Bind groups for loaded textures are cached on `Textures` at load time,
built against the render pipeline's bind group layout, not rebuilt per frame
or per draw call.** `Textures` already owns the `Device` a bind group needs;
recreating one every frame would be GPU work with no matching change on
screen. `Renderer` keeps its own white bind group as the sentinel for a
`None` range — the one bind group not cached on `Textures`, because it
belongs to no texture.

**`fanalor-render` still does not depend on `fanalor-assets`.** It receives
index ranges and bind groups from the caller and draws each range with the
matching group; it has no idea a range came from resolving a path. The
dependency direction is `fanalor-scene → fanalor-assets → fanalor-render`; the
layers diagram in `## Layers` was corrected in the same stage that added this
paragraph, which had drawn that chain as a stray arrow into `fanalor-render`
rather than the edge it actually is.

#### Rejected

- **Sorting by texture first, `sort_order` only within a texture group.**
  Maximizes batching, but breaks painter's order the moment two
  differently-textured, overlapping, alpha-blended sprites need a specific
  draw order. Unity and Godot both reject this for the same reason; Godot's
  overlap-aware reordering is an opt-in optimisation on top of sorted order,
  not a replacement for it, and is out of scope here.
- **Loading textures inside `SpriteBatch::from_world`.** Keeps the call site
  simple at the cost of disk I/O on the draw loop and a GPU device the
  geometry layer has no other reason to reach. Matches neither `AssetServer`
  nor `ResourceLoader`, both of which resolve before the frame that draws
  the result.

### The asset root is resolved, never assumed

**The directory `AssetPath`s are joined onto comes from
`fanalor_assets::default_root()`, or from `App::with_asset_root`.** The
resolution order is `FANALOR_ASSET_ROOT`, then the nearest `assets` directory at
or above `CARGO_MANIFEST_DIR`, then the nearest one at or above the
executable's directory, then `<cwd>/assets`.

No engine resolves assets against the process working directory, and this one
should not either: the working directory is set by whatever shell or launcher
started the process, and it silently changes what every path in every scene
file means. Bevy resolves `BEVY_ASSET_ROOT`, then `CARGO_MANIFEST_DIR`, then
the executable's parent. Unreal hangs every path off the executable's base
directory. Unity's `Application.dataPath` is `<project>/Assets` in the editor
and `<exe>_Data` in a player build. Godot's `res://` is the project directory
in the editor and the PCK beside the executable once exported.

The walk *upwards* is the one place this differs from Bevy: `cargo run -p
fanalor-editor` sets `CARGO_MANIFEST_DIR` to `crates/fanalor-editor`, not the
workspace root, so joining `assets` onto it directly would resolve to a
directory that does not exist. The walk is bounded at six levels, because an
unbounded one started in a temp directory would adopt any `assets` sitting near
the drive root.

#### Rejected

- **`<cwd>/assets`, which is what stage 12b shipped.** Works only when the
  process is started from the workspace root, which no shipped binary is.
- **The executable's directory alone.** Correct for a shipped game, wrong
  during development, where the binary is under `target/debug` and the assets
  are not.

### Sprite indices are `u32`

**`Mesh::indexed` takes `&[u32]` and binds `IndexFormat::Uint32`.** A sprite
batch is not one object's geometry: it holds every sprite in the world in one
buffer, split into per-texture ranges, so it cannot be "split before it gets
large" the way a mesh with its own draw call can. At 16 384 sprites a `u16`
base index wraps and the next sprite silently draws over the first, with no
validation error anywhere. Bevy binds its sprite index buffer as `Uint32` for
the same reason. The cost is two extra bytes per index.

### Headless test scaffolding lives in `fanalor-testkit`

**Adapter acquisition, texture readback, scratch directories and PNG writing
are one dev-only crate, not one copy per crate's `tests/` tree.** Each
integration test is its own binary and each crate its own tree, so the
alternative is the same 120 lines copied per crate — it was already at two
copies with a third due. `fanalor-testkit` is `publish = false` and appears only
under `[dev-dependencies]`, so it is not part of the shipped dependency graph.

**A scratch folder goes with its test (stage 130).** `scratch_root()` answers
a `Scratch` guard that dereferences to its `Path` and removes the folder when
dropped — they had piled up under the temp dir until a workspace's test runs
filled the disk. Every folder sits under `fanalor-scratch/<pid>-<nanos>/`, and
each test process holds a lock on its own `.lock` there for its life (a
`File::try_lock` in a static, released by the system at exit); the first
scratch folder a process makes sweeps the folders of processes whose lock it
can take — but for one under a minute old (by the time in its name), whose
process may have made it and not yet locked it. That catches what no guard can: a test binary killed mid-run, and a
helper that hands its folder to a store outliving it (`Scratch::keep`). Set
`FANALOR_KEEP_SCRATCH` (any value) to keep a failed test's folder — the guard
then leaves it and says where on stderr — and to sweep nothing. The editor's,
player's, server's and xtask's test helpers use `Scratch::new(prefix)`; the
game crates have no dev-dependencies, so their two folders clean up by hand
on the same terms. Not covered: `target/hot-reload-scratch` (the hot reload
test's own build of the engine, kept between runs on purpose — several GB in
debug) and what `cargo xtask guide` writes in the tree (`games/my-game`,
`target/guide-*`, as a reader following the guide would have them).

### Hot reload swaps contents under a stable handle

**`Textures::reload` replaces the texture in the slot its handle already names
and replaces that handle's bind group with it.** The handle does not change, so
`Sprite`, `SpriteBatch`, the scene format and the renderer never learn that
anything happened — which is the only reason a reload can be a per-frame
operation rather than a walk of the world.

Replacing the bind group is not optional. It holds the *old* `TextureView`, so
swapping the texture alone changes nothing the GPU can see.

A reload that fails keeps the previous pixels and warns once. An image editor's
save leaves the file truncated for a few milliseconds and the debounce window
does not always cover it; degrading to the magenta checker on every save would
teach the reader to ignore the one colour that means "this path is broken".
Unreal and Unity both keep an imported asset when its source becomes unreadable.

A path that failed at load therefore gets **its own** slot holding the
placeholder's pixels rather than the shared placeholder handle. A `Sprite`
stores the handle it was given and nothing re-resolves it, so a shared handle
would make a broken path permanently broken: repairing one would mean
overwriting the texture every other broken path draws. Its own slot costs 256
bytes.

#### Rejected

- **Issuing a new handle and repointing the world.** Correct, and it makes the
  scene dirty for a change nobody made to it, plus a full world walk per save.
- **Degrading to the placeholder on a failed reload.** Flashes magenta on
  routine saves, which spends the signal that means a real broken path.

### The asset watcher is opt-in and filters by extension

**`App::with_hot_reload()` starts one recursive `notify` watch on the asset
root, debounced at 200 ms.** The editor opts in; a shipped game does not. All
four of Unity, Unreal, Godot and Bevy ship this switchable and none leaves it on
in a build.

Events are filtered by **file extension**, not by event kind. Which `EventKind`
an overwrite produces varies by platform and by the writing program, and
matching on them is what makes a watcher miss changes
([bevy#10576](https://github.com/bevyengine/bevy/issues/10576)). The extension
filter also makes the scene format's atomic save invisible for free — neither
`demo.ron.tmp` nor `demo.ron` is a texture — rather than as a rule about our own
temporary files.

Both the root and each event path are canonicalized before the prefix is
stripped, and an event that still will not relativize is logged at `debug` and
dropped. On Windows a canonical path carries the `\\?\` extended-length prefix
that a root built from `CARGO_MANIFEST_DIR` does not, and an `expect` on that
mismatch is exactly what crashed Bevy's watcher on Windows
([bevy#18342](https://github.com/bevyengine/bevy/issues/18342)). The editor's
own log shows the two forms meeting: `asset root: D:\...\assets`, then
`watching \\?\D:\...\assets`.

`AssetWatcher` produces `AssetPath`s and nothing else — no textures, no handles,
no device. There is no subscriber registry: there is one consumer, `App`, and
the shape of a second is not known.

#### Rejected

- **Godot's rescan on window focus.** No new dependency, and less machinery. It
  works there because Godot keeps a `.import` database with timestamps; here the
  equivalent means walking the tree and `stat`ing every file, which is a
  filesystem index — a bigger thing than the watcher it avoids.
- **A cargo feature, as Bevy does it.** Keeps the dependency out of a release
  binary, at the price of `#[cfg]` through `Textures` and the frame loop. Code
  behind a disabled `cfg` is not compiled, which is the shape that let Bevy's
  Windows regression through.
- **Depending on `notify` directly as well as on the debouncer.** Two entries
  can drift to incompatible versions; the debouncer re-exports the one it was
  built against.

### A line is a quad the shader widens

**WebGPU has no line width, so `fanalor_render::lines` uploads each segment as a
quad carrying both endpoints, and `shaders/lines.wgsl` gives it its thickness
after projection.** Verified against the vendored source rather than recalled:
`PrimitiveState` in `wgpu-types-30.0.0/src/render.rs:385` has `topology`,
`strip_index_format`, `front_face`, `cull_mode`, `unclipped_depth`,
`polygon_mode` and `conservative`, and nothing else. `PolygonMode::Line` is
wireframe fill behind an optional feature, not a width.

Widening *after* projection is what makes the width a number of **pixels**. A
gizmo has to be the same size on screen at every zoom, and doing the conversion
at each call site means every caller recomputes pixels-per-world-unit and one of
them gets it wrong. Bevy reached the same shape by adopting `bevy_polyline` into
`bevy_gizmos`.

`ViewportBinding` carries the pixel size the shader converts with, at group 1 —
the slot the sprite pipeline gives its texture — so group 0 is the camera in
every pipeline this engine has.

`pass::draw_lines` is the engine's only pass that **loads** rather than clears.
Every other pass is the single thing drawn into its target that frame; an
overlay is by definition the second. With no mesh it records nothing at all, not
even a pass: unlike the others there is no clear to be the point of recording
one.

`Mesh::new` and `Mesh::indexed` became generic over the vertex type at the same
time. A `Mesh` is buffers and a count; what the bytes mean belongs to whichever
`VertexBufferLayout` the pipeline was built with, and `Vertex` and `LineVertex`
are two such meanings.

#### Rejected

- **`PrimitiveTopology::LineList`.** One pixel, always — invisible on a
  high-DPI display and impossible to hit-test generously.
- **Expanding on the CPU.** Fine for a gizmo's six segments, and it spreads
  screen-space arithmetic across every caller. The grid would repeat it and the
  collision overlay would repeat it again.
- **`egui::Painter`.** No GPU code at all, and the overlay would live in the UI
  layer: unreachable for a game, in a different coordinate system from the scene
  it annotates, and useless to anything that has to be drawn under the same
  camera.

### The gizmo is a persistent tool, and it hit-tests in screen space

**`Tool` is editor state, and the gizmo on screen says what a drag will do.**
Unity's model; Godot 2D's too. Blender binds the transform to a gesture instead
— `G`/`R`/`S` start a modal transform the mouse drives until a click confirms —
which is faster once learned, invisible until someone tells you the letter, and
needs modal input capture `Input` does not have: swallowing every key while
active, surviving a lost window focus, unwinding on `Esc`. It layers onto a
working gizmo later; the reverse does not.

**Handles are tested against the pixels they were drawn at**, with a grab margin
wider than the line, because a two-pixel line is a two-pixel picture and not a
two-pixel target. Testing in world space gives a target that scales with the
zoom while the picture does not, which is a standing Unreal bug report. The
centre square is tested before the arms: both arms begin inside it, so testing
it last would make the smallest target in the gizmo the unreachable one.

**A drag stores the grab point and the original translation, both in world
units,** and each frame sets `start + (cursor − grab)`. Setting the translation
to the cursor teleports the sprite's origin under the pointer the moment the
grab is anywhere but dead centre — which is every grab, since the handles are
drawn away from the origin. World units rather than screen so that resizing the
viewport or zooming mid-drag does not move the sprite. The drag holds its
`Entity`, so a release outside the viewport still ends it and a despawn mid-drag
ends it rather than panicking.

The arm layout is a pure function taking a camera, a viewport and an origin,
separated from the drawing for one reason: the property that matters is that an
arm is 60 px long at zoom 0.1 and at zoom 25, and that is a statement about
numbers. Verified through egui and a GPU it would have been verified at one
zoom, by eye.

### Three tools, one gizmo, and the camera gave up its bare keys

**`W`/`E`/`R` select move, rotate and scale.** Unity, Unreal and Godot 2D all
bind those three letters, and a shared binding is worth more than any local
improvement: it is the one thing a user of another editor already knows before
reading anything. That cost the scene camera its bare `WASD` pan and its `R`
reset — `WASD` now pans only while the right mouse button is held, which is what
Unity and Unreal do with it, and the camera goes home on `F`, which is the frame
key in both. Rebinding the camera was the cheaper side: it is one editor's
navigation, against a manipulator binding shared across the industry.

**One `Gizmo` serves all three tools.** A press picks the handle the active tool
draws, and the `Drag` carries the tool with it, so the difference between the
tools is which arithmetic runs on the anchors — not which object owns the
pointer. Three gizmo types would mean three copies of the grab, the release, the
despawned-mid-drag path and the undo claim. The drag holding its own tool is
also what makes a tool key pressed mid-drag arm the *next* grab instead of
turning a move already under way into a rotation, and what keeps the history
entry named after the verb it actually performed.

**Translate draws on the world axes, scale on the entity's own.** Unity's
Global/Local switch, with the half of it that is not a choice: a scale is
applied in the entity's frame, so an arm drawn along a world axis on a turned
entity would grow a different axis than the one it points at. The hit test
therefore takes arm *directions* rather than assuming axis alignment, and the
scale drag maps both anchors through `Mat2::from_angle(-rotation)` before
dividing.

**Rotation accumulates; scale is a ratio.** A rotate that measured the angle
between grab and cursor would snap back the short way round the moment a drag
passed half a turn, so the drag keeps a running total and folds only the
per-frame difference into `[−π, π)` — what Blender and Unity track. A scale
divides the current distance from the origin by the distance at the grab, so
dragging a handle to twice its distance doubles the entity whatever size it was,
and repeated drags compose. Both guard the degenerate case the geometry allows:
a cursor on the pivot has no angle, and a grab on the origin has no distance to
divide by. A scale component is kept clear of exact zero, because zero is a
one-way door — every later factor multiplies it and stays zero — while negative
stays reachable, since a mirrored sprite is a legitimate thing to author.

### Physics is in-house, and its components live in `fanalor-scene`

**Written here rather than adopted from Rapier2D.** The reason is the ECS, not
the maths. `bevy_rapier` *"has to maintain a separate physics world and
synchronize a ton of data with Bevy each frame"* — that sentence is `avian`'s
stated reason for existing. With a hand-written ECS the same wrapper has to be
written first and then maintained, so adopting Rapier reproduces exactly the
problem `avian` was written to remove. A body is a `RigidBody` component in the
one `World`, integration reads and writes it in place, and there is no second
world to synchronise.

**`RigidBody` and `Collider` are `fanalor-scene` components; `fanalor-physics2d`
owns no component at all.** This is forced rather than preferred.
`ComponentRegistry::with_defaults` lives in `fanalor-scene`, and it is what makes
a scene file round-trip. Putting the components in `fanalor-physics2d` gives two
options and both are worse:

- `fanalor-scene` registers them, so `fanalor-scene → fanalor-physics2d`. Integration
  needs `Transform`, so `fanalor-physics2d → fanalor-scene`. A cycle.
- Or the registry stops being complete on its own and every caller has to
  remember a second `register` call. Forgetting one does not fail — it silently
  drops the component from that save, and a format that loses data when a caller
  forgets a line is not a format.

So the split is the one the repo already has: `fanalor-scene` is components and
the geometry they turn into, and the crate that *acts* on them is separate.
`fanalor-physics2d` owns `PhysicsWorld`, `PhysicsClock`, `Contact`, the solver and
its tuning, and nothing a scene file contains. Nothing depends on it but
`fanalor-core` and `fanalor-editor`, so the cycle cannot reappear.

`step` **returns** its contacts rather than storing them in a resource, and
`PhysicsWorld` holds the last step's list for whoever asks — today the debug
overlay. A `Contacts` resource would be the same data behind a concept
`fanalor-ecs` does not have, invented for one reader.

#### Rejected

- **Rapier2D or `avian`.** Above. `avian` additionally is `bevy_ecs`, which is
  the crate this project exists to not depend on.
- **Components in `fanalor-physics2d`.** The cycle, or a registry that silently
  loses data.
- **A `Contacts` resource.** No reader; `fanalor-ecs` has no resource concept and
  inventing one for a single unbuilt caller is the shortcut the hard rules
  forbid.

### A fixed step, semi-implicit integration and inverse mass

**Physics runs on a fixed step with an accumulator, never on the render delta.**
Integrating with a variable delta makes behaviour depend on the frame rate — the
same scene settles differently at 60 and 144 Hz, and one long stall makes it
explode. Unity's `FixedUpdate`, Unreal's substepping, Godot's `_physics_process`
and Box2D's own advice are all the same accumulator.

**The accumulator is capped at 8 steps and the excess is dropped, not carried.**
The spiral of death is the whole reason a cap exists: a frame slow enough to owe
many steps gets slower by running them and then owes more. Carrying the debt
only defers the spiral by one frame, so past the cap simulated time runs slow —
which every engine chooses, because the alternative is a hang.

**Semi-implicit (symplectic) Euler: velocity first, then position from the *new*
velocity.** Explicit Euler injects energy, and a stack of boxes climbs on its
own. The difference is the order of two lines and it is pinned by a test, since
after one step from rest the two differ by exactly `g·dt²` and nothing else
distinguishes them.

**`RigidBody` stores `inverse_mass`, not mass**, as Box2D does. Every formula
divides by mass, and "cannot be pushed" is then `0.0` rather than a branch
repeated at each of them. A mass of zero or less therefore reads as *infinitely
massive*, not infinitely light: `1.0 / 0.0` is `inf`, and an infinite inverse
mass sends a body out of the world on its first contact.

**`BodyType::Static` is the default, not `Dynamic`.** A `RigidBody` added by a
click in the inspector must not make the sprite fall off the screen before
anyone has typed a mass. Unity, Godot and Box2D all default to the inert body.

Everything a scene file can say is clamped where it is read, because a scene
file is external input: negative mass, a non-positive fixed step, a damping of
10 000 (which would turn `v *= 1 − damping·dt` from a brake into a catapult), a
negative scale on a collider (which would give an AABB whose min exceeds its max
and silently collide with nothing), and a zero-length vector about to be
normalised — `glam`'s `normalize` of a zero vector is `NaN`, not an error, and a
`NaN` normal spreads into every velocity a solver touches.

#### Rejected

- **Integrating on the render delta.** Frame-rate-dependent behaviour, and a
  stall that explodes the scene.
- **Carrying the capped debt.** Defers the spiral rather than breaking it.
- **Explicit Euler.** Two lines cheaper, and it adds energy for free.
- **Storing mass.** A divide and a zero-check at every use site.

### The broad phase was O(n²), and detection shipped before resolution

*Superseded for the broad phase by "The broad phase is sweep-and-prune" below.*

**`candidate_pairs` compares every pair, rejecting on world-space AABBs.** For
the tens of bodies a scene holds today this beats a spatial hash, which pays for
bucketing before it saves anything. **Replace it past roughly 200 bodies** — n²
is then 20 000 pair tests per step at 60 Hz. Sweep-and-prune on the x axis is the
replacement, because a 2D world is wide. The signature does not change when that
happens, which is what it is for.

Pairs are emitted once and never mirrored, by starting the inner loop at `i + 1`:
`(a, b)` and `(b, a)` are the same contact, and emitting both would double every
impulse the solver applies. The same bound is what stops a body pairing with
itself.

**Stage 11b-1 detected contacts without resolving them, deliberately.**
Detection is *visible*: `fanalor-physics2d`'s debug draw puts collider outlines and
contact normals through stage 11a's line pipeline, so a wrong normal is a line
pointing the wrong way rather than a number nobody reads. The solver was then
built against contacts someone had already looked at — it is the next section,
and 11b-1's "a body sinks through the floor" no longer holds.

#### Rejected

- **A spatial hash or a BVH now.** Bucketing costs more than it saves at tens of
  bodies, and the replacement threshold is written down instead.
- **Oriented boxes and polygons.** Deferred to 11b-3, which landed the oriented
  half: `Collider::Box` turns with its transform and `world_aabb` bounds the
  rotated shape, so the broad phase still rejects on an axis-aligned box while
  the narrow phase sees the real one. General convex polygons are still open.
- **Ellipses.** A circle under a non-uniform scale takes its larger axis. A true
  ellipse is a different shape, not a parameter of this one, and the larger axis
  keeps the collider covering the sprite rather than cutting into it.

### The solver is TGS Soft: sub-step, relax, then restitution

**The contact solver is TGS Soft ("Soft Step"), the algorithm Box2D v3 uses.**
Erin Catto compared eight solvers in
[Solver2D](https://box2d.org/posts/2024/02/solver2d/) and took this one; XPBD,
the obvious alternative, lost on friction and on precision far from the origin.
It is a velocity solver with sub-stepping, soft constraints and a relaxation
pass, and every part of `step`'s order is load-bearing:

1. **Collide once**, from the positions the step starts at. The normal is then
   held constant and each contact's separation is tracked from `delta_position`,
   so the narrow phase runs once per step rather than once per sub-step.
2. **Prepare and warm start.** Masses, mixed surface, spring and base separation
   are computed once; the accumulated impulses are seeded from last step and
   applied to the velocities before anything else runs.
3. **Sub-step** four times: integrate velocities, solve the contacts with the
   soft bias pushing overlap apart, integrate positions. TGS spends its budget
   on short steps rather than on iterations over one long one — four sub-steps
   beat four passes, because gravity and position both advance between them.
4. **Relax**: solve once more with the bias off and positions frozen. The bias
   is added energy, and this pass is what takes it back out; without it a stack
   creeps upward.

**Friction runs in every pass**, after the normals and against the impulse they
have just accumulated, which is what `b2SolveContact` does. 11b-2 confined it to
the relax pass on the argument that the bias inflates the `μ·λ_n` limit, and
11b-3's slope tests showed the price: warm starting applies last step's friction
impulse up the slope at the start of the step, the sub-steps cancel it against
gravity, and with nothing resisting in between a box on a rough ramp crept
*uphill* at a steady 2 cm/s. A friction impulse that is a little too large in a
biased sub-step is corrected by the relax pass that follows; a friction impulse
that is absent for four sub-steps out of five is not.
5. **Restitution**, from the approach speed captured *before* the solve, then
   record the impulses for the next step.

The details that are not free to change: the accumulated impulse is clamped, not
the increment — clamping the increment is a classic jitter source, because a
later pass can then no longer undo an earlier overshoot. `max_push_speed` caps
how fast overlap is pushed out, so a body spawned inside a wall walks out instead
of being launched. Contact frequency is capped at `0.125/h` — a spring faster
than its sample rate is noise, not stiffness — and a contact against something
immovable is solved at twice the frequency, since all the correction has to come
from the one body that can move. A contact that separated *within* the step is
solved speculatively at `separation/h`: exactly the velocity that closes the gap
and no more.

The coefficient formulas are `b2MakeSoft` verbatim, in `solver/softness.rs`, and
the defaults are `b2DefaultWorldDef`'s: 4 sub-steps, 30 Hz, damping ratio 10.
30 Hz is not arbitrary — four sub-steps of a 60 Hz step is `h = 1/240`, and
`0.125/h` is 30 exactly, so the default sits on the Nyquist cap.

#### Rejected

- **XPBD.** Loses on friction and on precision away from the origin; Solver2D
  measured it.
- **Sequential impulses with Baumgarte.** What 11b-1 would have grown into. The
  magic bias fraction has no physical meaning, must be retuned per step rate,
  and pumps energy that nothing removes. Soft constraints are the same code with
  coefficients a human can reason about.
- **Position projection (pushing bodies apart after the solve).** Corrects the
  symptom, does not conserve momentum, and jitters when several contacts fight.
- **More iterations instead of sub-steps.** Solver2D's point exactly: iterations
  converge on a stale gravity and a stale position.
- **Friction in the relax pass only.** 11b-2's reading of Box2D, and wrong: it
  leaves the sub-steps with no tangential resistance at all, and a warm-started
  box walks up a rough slope.

### Warm starting, and the pair is what persists

**Contact impulses survive between steps, and `PhysicsWorld` owns them.** Warm
starting — seeding a contact with the impulse it needed last step — is the
single largest quality difference in the solver. Without it every step
rediscovers the force holding a stack up from zero, the lower boxes give way
before the solve converges, and the stack sinks and jitters. This is pinned by
`warm_starting_switched_off_settles_worse`, which is also why the switch is a
parameter rather than an assumption.

That is what forced `PhysicsWorld` into existence: 11b-1 got away with a free
`step` function because nothing survived a step. Something has to remember, and
this is the crate's owner for everything of that kind — the fixed clock and its
debt, the tuning, the impulses, and later sleeping islands, joints and events.

**The persistent unit is the pair, keyed `(a, b)` as the broad phase emits it.**
Box2D v3 keeps impulses on the manifold points of a persistent contact owned by
the world, matched across steps by feature ID; Godot keeps a `GodotBodyPair2D`
and inherits a previous contact's impulses within `contact_recycle_radius`;
Avian keys by the contact-graph edge's `ContactId`. All three agree on the
shape — the world owns it, the pair is the unit, an entry dies when the pair
stops being reported. What separates them is how a *point* is matched across
steps, and that became a real question the moment 11b-3 gave a manifold two
points: **the key is `(a, b, id)`, the pair plus the point's feature id.**
Box2D's answer rather than Godot's recycle radius, because our narrow phase can
name the two corners a clipped point came from exactly, and a radius is a guess
at the same question that also mismatches under fast motion.

Eviction is structural rather than a sweep: `ImpulseCache` holds two maps,
`current` is read and `next` is written, and `commit` swaps them. A pair that
separated, a body that was despawned and a scene that was reloaded all disappear
by the same rule — none of them recorded anything this step — so there is no
eviction path that can be forgotten. `Entity` carries a generation, so a
recycled index cannot inherit a dead entity's impulses either.

#### Rejected

- **A pure `step` function with the impulses in the ECS.** A `ContactImpulses`
  component belongs to no single entity; a pair is an edge, not a node.
- **One map with a "touched this step" flag.** Same effect, plus a sweep that
  has to run even on the frame that owed no step, and a bug the first time
  someone returns early.
- **Clearing the cache each step.** That is warm starting switched off, and a
  test shows what it costs.
- **Keying by entity index.** A recycled index would inherit a dead body's
  impulses and push the new one out of the scene.
- **Keying the pair alone, once manifolds carried two points.** The two points
  would share one entry, so a box resting on a floor would warm-start both
  corners from whichever was written last.
- **Godot's recycle radius.** A distance threshold that has to be tuned, and
  that matches the wrong point when a body moves far in one step. Feature ids
  are exact and cost a `u16`.

### `PhysicsMaterial` is a component, mixed at the contact

**Friction and restitution live in their own component, not on `Collider` or
`RigidBody`.** `Collider` is an enum, so two fields there would be repeated in
every variant and in every shape a later stage adds. `RigidBody` would leave
static geometry — a collider with no body, which the solver already handles —
with no surface at all, and a floor with no friction is the one surface that
matters most. Unity's `PhysicsMaterial2D` makes the same separation; ours is a
component rather than an asset reference, because that is what this ECS composes
with and an asset indirection buys nothing until materials are shared and
edited.

**A contact mixes `sqrt(fa·fb)` and `max(ra, rb)`**, as Box2D does: the
geometric mean lets one slippery surface make the pair slippery, the maximum
lets one bouncy surface make the pair bounce. Averaging both would make ice on
rubber behave like neither. A missing component reads as the default surface —
friction `0.6`, restitution `0.0` — so an entity nobody has given a material
still rubs. Both values are clamped where they are mixed, since a scene file is
external input: a negative friction reverses the friction impulse, and a
restitution above one adds energy to every bounce until the body leaves the
world.

Restitution is applied in its own pass, from the approach speed captured before
the solve, and only above `restitution_threshold` (1 m/s). Below it a resting
body would bounce forever on its own numerical noise. A contact whose
`max_normal_impulse` stayed at zero never pushed, so it has nothing to bounce.

#### Rejected

- **Fields on `Collider`.** Duplicated per enum variant, and again per shape.
- **Fields on `RigidBody`.** Static geometry would have no surface.
- **A material asset with a handle.** Indirection with no sharing to justify it
  yet; the component can gain one without moving the fields.
- **Averaging friction.** Ice on rubber behaves like neither surface.

### A contact is a manifold, and box–box is SAT with a flip bias

**A `Contact` carries up to two points, and the reason is a box that will not
stop rocking.** A box resting flat on a floor touches it along a whole face.
Given the single deepest point, the solver corrects one corner, the box tips,
the next step reports the other corner, and it oscillates forever without ever
being wrong at any one step. Two points is the smallest number that lets a
single contact apply a torque of zero. Box2D, Godot, Unity and Avian all carry a
manifold for exactly this; none of them stops at one point.

Two is also the maximum in 2D — a convex face pair clips to at most two points —
so the storage is `[ManifoldPoint; 2]` with a count, not a `Vec`. `Contact::new`
is the only constructor and truncates, so the count cannot disagree with the
array. The narrow phase returns an entity-free `Manifold`; `Contact` is that
plus the pair, which keeps the pair functions testable without a `World`.

**Box–box is Box2D v3's `b2CollidePolygons`**: the separating axis over both
boxes' face normals, a reference face, then the incident face clipped against
the reference face's two side planes. It is written against a four-vertex list
from `Collider::corners` rather than half extents, so the convex polygon of a
later stage is a different caller and not a different algorithm.

Two details are load-bearing. **The reference face only flips when B's axis beats
A's by `FLIP_BIAS = 5e-4`** — Box2D's `0.1 · linear_slop`. Two axes that separate
equally would otherwise swap between steps on a resting box, and since the point
ids are built from the face indices, every swap discards every accumulated
impulse. And **`id = (reference_index << 8) | incident_index`, built after the
flip**, so the same physical pair of corners keeps its id whichever box was
reference — which is what makes the id usable as the warm-start key above.

Separation replaced penetration at this boundary: the solver wants a signed
number that is negative while overlapping, and the sign flip now happens once,
in the narrow phase, rather than at each of the solver's uses.

#### Rejected

- **One point per contact, with the rocking accepted.** It is the visible bug of
  the whole stage; every engine surveyed carries a manifold.
- **A `Vec<ManifoldPoint>`.** An allocation per contact per step for a length
  that is at most two.
- **GJK/EPA.** The general answer for arbitrary convex shapes, and it returns
  one point — a manifold still has to be built afterwards. SAT over face normals
  gives the reference face directly, which is what the clipping needs.
- **Keeping penetration and negating in the solver.** The same flip written in
  three places, and one of them will be missed.

### Rotation: inertia is derived at gather, not stored

**`SolverBody::inverse_inertia` is computed in `gather` from the body's mass and
its collider** — `I = m(hx² + hy²)/3` for a box, `I = m·r²/2` for a disc (and
since 75a a capsule's and a polygon's, `solver/inertia.rs`), all in
world units so a scaled collider resists exactly as much as it looks like it
should. It is not a component field. Inertia is a function of two values a user
edits in the inspector, and a stored copy would need an invalidation this ECS
has no mechanism for: dragging a collider's size would leave the body spinning
like the shape it used to be. An engine whose API funnels shape changes through
a setter can cache it and recompute there; this ECS has no setter to hook, so
the derived value is computed where it is used. It costs four multiplies per
body per step and cannot go stale.

`lock_rotation` is how a body opts out, named after the same switch in every
engine that has one — Unity's `freezeRotation`, Godot's `lock_rotation`, Box2D's
`fixedRotation`. A platformer character must not topple, and its shape says
nothing about that, so it cannot be inferred.

Zero means infinitely resistant to torque, matching what zero `inverse_mass`
already meant: static, kinematic, `lock_rotation`, mass zero, no collider, and a
degenerate zero-extent collider all land there. That last one is a guard, not a
formality — `3·inv_mass/0` is infinity, and an infinite inverse inertia spins a
body out of the world on its first contact.

Angular velocity is capped per sub-step at `max_rotation = 0.25·π`. The step
collides once and holds the normal for the whole step, so a body that turns more
than a quarter turn inside one sub-step is being solved against a normal that no
longer describes its surface. Angular damping is applied as Box2D applies linear
damping, `1/(1 + h·damping)`, which cannot go negative however large the damping
is; the naive `(1 − h·damping)` reverses the spin past `1/h` and is a catapult.

#### Rejected

- **`RigidBody::inertia` as a serialised field.** Stale the moment the collider
  is resized, and a scene file could contradict its own shape.
- **A separate `MassProperties` component kept up to date by a system.** It
  needs change detection this ECS does not have.
- **Per-shape inertia on `Collider`.** Inertia depends on mass, which lives on
  the body; the collider would have to reach across.
- **`(1 − h·damping)`.** Negative past `1/h`, and it launches the body.

### Anchors, split masses, and friction on anchors that do not move

**Every contact point holds two anchors** — the point relative to each body's
centre — and they do three jobs: the torque arm, the point velocity, and the
separation tracking. The effective mass gains the rotational terms,
`k = mA + mB + iA·rnA² + iB·rnB²` with `rn = cross(r, n)`, and the normal and the
tangent now differ because the arms differ, so 11b-2's single `effective_mass`
became `normal_mass` and `tangent_mass`. A contact straight through both centres
has `rn = 0` and reduces to `1/(mA + mB)` exactly, which is pinned by a test:
rotation must not change the head-on case. A zero `k` yields a mass of zero
rather than an infinity, as Box2D does.

**The sub-steps rotate the anchors, but friction does not.** Tracking separation
through a sub-step means asking where the anchor is *now*, so the solve rotates
it by the body's accumulated `delta_rotation`. The friction Jacobian instead uses
the anchors as they were when the step began. This is Box2D's split and the
reason is drift: a friction anchor that moves with the body measures a tangential
velocity that includes its own rotation, and static friction turns into a slow
creep. Friction is clamped per point against that point's own normal impulse —
sharing one clamp across the manifold would let a lightly loaded corner borrow
grip from a heavily loaded one.

#### Rejected

- **A single anchor at the contact centroid.** That is one point again, with the
  rocking back.
- **Rotating the friction anchors too.** Symmetric and wrong: it is the drift
  above, and it shows up as a resting box sliding without a force on it.
- **One friction clamp for the whole manifold.** Coulomb's limit is per contact
  point; sharing it lets an unloaded corner grip.
- **Recomputing the anchors from the transform each sub-step.** The ECS is not
  written until scatter, so there is nothing newer to read — `delta_rotation` is
  the newer value.

### Play mode restores a snapshot, and core gets a switch rather than a mode

The editor has an edit state and a play state. Play snapshots the scene, Stop
puts the snapshot back, and everything done in between is discarded. Before it,
`fanalor-editor` called `App::with_physics()` unconditionally and a box placed
with the gizmo started falling while it was being placed.

**The snapshot is a `SceneFile`**, taken with `to_scene_file` when Play is
pressed and restored with `from_scene_file` by Stop. That reuses a format which
is already the definition of what a scene is, is already tested both ways, and
already preserves components this build does not know. The captured set is
exactly the entities carrying a `SceneId`, which is the same rule `save` and
`Scene ▸ Clear` use, so an entity with no identity is transient in both
directions: never captured, never despawned.

A snapshot that cannot be taken refuses the transition. `to_scene_file` returns
a `Result`, and the failure is real — a component whose `Serialize` fails.
Entering play with no way back is the one outcome the mode exists to prevent.

Stop's order is load-bearing: simulation off, cancel the gizmo drag, despawn,
restore, reset physics, re-resolve textures, re-resolve the selection. The
selection is matched by `SceneId` and never by `Entity`, because every handle is
stale after a despawn-and-respawn. Textures are re-resolved because
`Sprite::texture_handle` is `#[serde(skip)]` — a handle addresses a slot in this
session's `Textures` and does not survive a round trip.

The transitions reach the running app through a `PlayHost` trait rather than
through `UiFrame` directly. It keeps the state machine testable — a `UiFrame`
cannot exist without a `wgpu::Device` — and it names exactly what play may
touch, which is narrower than what a panel can reach.

**Core gets a boolean, not a mode.** `App` grew `set_simulating`,
`is_simulating` and `request_steps`, and `with_physics()` became the initial
value of that switch rather than a build-time choice. `PlayState` stays in the
editor: play, pause and stop are an editor's vocabulary and a shipped game has
one mode, so putting the enum in the platform layer would make every game binary
carry it forever. What core needs to know is whether this frame steps.

One frame of latency is structural: a UI callback runs after `App::update`, so a
Play pressed this frame first steps on the next. At 60 Hz it is invisible, and
the alternative — the UI reaching back into the frame that already ran — is
worse.

Rejected:

- **Duplicating the `World` (Unreal's PIE).** The most faithful answer: play
  simulates a copy and the editor's world cannot be lost at all. It needs a
  type-erased clone in `fanalor-ecs` — every component type registering a clone
  fn — and a second world for the renderer and every panel to be told about.
  Revisit if snapshot cost ever shows up in a frame; the scenes here are tens of
  entities.
- **Snapshotting to a temporary file.** Puts disk errors and a temp path into
  the one button that must not fail, to save an in-memory `SceneFile` that
  already exists.
- **A read-only inspector during play.** Less code, and it removes the reason to
  have play mode in an editor rather than in a separate binary. Unity and Unreal
  PIE both allow the edits and discard them; dragging a body while gravity acts
  on it is how a scene gets tuned.
- **Godot's separate game process.** The right answer once a runtime binary
  exists to launch, and it survives a crash in game code. There is no runtime
  binary, and a crash here is a crash of one process either way.
- **Unreal's "keep simulation changes".** Needs a per-entity diff and a UI to
  resolve it. A stage of its own; `play.rs` splits into `play.rs` + `play/` when
  it arrives.
- **Stop as an undo entry.** There is no undo stack, and pretending Stop is one
  sets an expectation the next stage would have to break.
- **Re-snapshotting on Pause.** Makes Pause destructive and Stop unpredictable:
  the paused mid-air scene would silently become the thing Stop restores.

### A fixed step is expressible on its own, and a reset clears the debt

`PhysicsWorld::step_once` runs exactly one fixed step with no accumulator and no
cap, and `advance` is written in terms of it, so there is one place in the crate
where a step happens. The editor's Step button needs the single step; `advance`
would run zero, because a paused frame owes nothing.

`PhysicsWorld::reset` also calls `PhysicsClock::reset`. The clock's accumulator
can hold up to one step of banked time, and leaving it behind meant the next
Play would open by running a step of the *previous* session's owed time against
the restored scene. The step length and the cap are configuration, not state,
and stay.

Requests reach the simulation through `App`'s switch rather than by the editor
calling `PhysicsWorld` itself: `App::update` runs before the UI callback and
`PhysicsWorld` is `App`'s, so a panel can only ask. Steps are additive and
consumed exactly once; the reset is a flag consumed at the top of the next
`step_physics`, before any step, which is the ordering Stop requires.

### Undo holds serialized records of the entities an action touched

An entry is a `Vec<EntityChange>`, each an `Option<EntityRecord>` on both sides,
addressed by `SceneId`. That is Unity's `Undo.RecordObject` and Unreal's
`FTransaction::FObjectRecord` rather than Godot's typed `add_do_property` /
`add_undo_property`: `ComponentRegistry` already converts any registered
component without the caller naming its type, so typed inverses would be a
variant per component and a case per call site for nothing. `Option` on both
sides makes spawn, delete, modify and clear one type with no per-action code —
`None` on a side means the entity did not exist there.

Rejected: a `SceneFile` per step, the shape play mode uses. Correct and already
written, but memory is O(scene × depth) and every undo despawns and respawns the
whole scene, invalidating every `Entity` handle on each keystroke.

`apply_record` makes the entity **equal** to its record rather than "at least":
a registered component the record does not carry is removed, and
`UnknownComponents` goes with it. Anything less makes undoing the addition of a
component a partial undo that reports success.

### The `before` side is captured at the top of the frame

Unreal opens an `FScopedTransaction` before the mutation because retained-mode UI
can. An immediate-mode `DragValue` has already written its new value by the time
it reports `dragged()`, and egui only reports a drag past its threshold, so a
scope opened there is several pixels late.

`History` instead watches the selection from the top of the frame, and a panel
`claim`s the open edit by name each frame the interaction is live; the entry
closes on the first frame no claim arrives. That is what makes a gizmo drag one
`Ctrl+Z` instead of one per frame. Actions the watcher cannot see — spawn,
delete, `Clear` — open and close their own entry with `begin` / `commit`, and a
spawn hands its id to `commit_including` because it has none to name at `begin`
time.

The claim rule has one hole worth knowing: a widget that edits through a popup
is neither dragged nor focused while the value moves, so the colour button
claims on the popup being open instead. Any future popup-driven field needs the
same treatment.

`watch` is also what "a new frame" means, and it clears the recorded flag an
undo sets. Relying on `end_frame` to consume that flag left an undo taken
outside a watched frame swallowing the next frame's real edit.

### A capture that fails clears the history

`record_scene_id` can fail on a component whose `Serialize` fails. Dropping just
that entry would leave a stack that lies: the next undo would restore a state
from before the unrecorded action and silently discard it. Clearing is visible
and recoverable; a history that misrepresents itself is not. `Scene ▸ Open`
clears for the same reason — every id in the stack belongs to the scene that was
just closed, which is Unity's answer.

Undo is gated on `PlayState::Editing` rather than allowed and undone on Stop:
while playing, the world is the simulation's, and the snapshot Stop restores is
the authored scene the entries are addressed against. Every apply also cancels
the gizmo drag, resets physics and re-resolves sprite textures — a `Drag` holds
an `Entity`, the contact cache is keyed by one, and `Sprite::texture_handle` is
`#[serde(skip)]`.

### The hierarchy is a link on the child, stored by identity

`Parent` lives on the child and names its parent by `SceneId`; there is no
`Children` list. Bevy carries both and spends real API surface keeping them
agreeing through every spawn, despawn and reparent — one direction cannot
disagree with itself, and the list a panel wants is one pass (`children_of`).
The cost is that finding a parent's children is O(entities) rather than O(1),
which is a panel-per-frame cost over a scene that fits in a hierarchy list.

Stored as an id, resolved to an `Entity`: exactly the shape `Sprite` already
uses for a texture (`texture: AssetPath` plus a skipped `texture_handle`), and
for the same reason — an `Entity` is an index and a generation, both recycled by
the allocator, so writing one to a file would make the file mean something
different every run. `resolve_parents` runs after every load, undo and play
restore, in one pass over an id map rather than a linear `entity_with_id` per
link. A link naming an id that is not there stays unresolved and is **kept**:
the child draws as a root, and the next save writes the id back rather than
quietly deleting a relationship a build with more of the scene could resolve.

The scene file stays a flat list in id order — Unity's shape (a transform with
a parent pointer), not Godot's (a node tree that *is* the scene). Moving an
entity in the tree is then a one-line diff, and the loader never has to order
its spawns; the price is that a child may be written before its parent, which
is why resolution is a pass after the load rather than per record.

Rules live in `set_parent` because a rule enforced at the only write is a rule:
no self-parent, no cycle, and no parent without a `SceneId` (a link that cannot
be saved is worse than a refused drag). Every walk up or down the tree — the
panel's recursion included — terminates on a cycle anyway, because a hand-edited
file can name one and the editor has to open that file rather than hang on it.

### A transform is local, and the composed one is computed per frame

`Transform` means "relative to my parent". Two shapes of consumer need the
composed matrix, and they get different tools: `world_matrix` walks one chain
for a single lookup (a gizmo, an inspector), and `WorldTransforms::from_world`
composes the whole world in one memoised pass for the callers that walk
everything (the sprite batch, picking). The pass stops each walk at the first
ancestor already composed, so a chain of depth *d* over *n* entities is O(n)
rather than O(n·d).

Rejected: a stored `GlobalTransform` component kept up to date on every write,
which is Bevy's and Unity's answer. It is the right answer when a frame reads
world transforms many times more often than it writes them; ours reads them
twice — draw and pick — and an editor writes one every frame a gizmo is
dragged. A cached component would also need invalidation on reparent, on
despawn and on any direct write to a `Transform`, which is three places to
forget. Revisit when something reads world transforms per contact.

`SpriteBatch::push` and picking's `contains` take a `Mat3` rather than a
`&Transform` for a reason worth stating: a chain of parents can express a shear
(a rotated child under a non-uniformly scaled parent) that three fields cannot,
and passing the matrix keeps the drawn geometry exact. `Transform::from_matrix`
does drop the shear — Unity has the same hole and calls it skew — and is used
only where a value has to land back in the three fields, which is a gizmo drag
on a parented entity.

### Physics and parenting are exclusive, for now

The solver reads and writes `Transform` as a world-space value, in the broad
phase, the narrow phase, the gather and the scatter. A parented body would fall
along its parent's rotated axes and resolve contacts in a frame nothing else
knows about, silently. `set_parent` therefore refuses any entity carrying a
`RigidBody` or a `Collider`, and refuses to parent anything *to* one.

Rejected for now: gathering world transforms in `SolverBodies::gather` and
decomposing back to local at scatter. That is the real answer and it is Unity's
(a child rigidbody simulates in world space), but it touches the whole physics
crate, and the decomposition is lossy exactly where a hierarchy is interesting
— a non-uniformly scaled parent. Doing it badly to avoid saying no would make
the simulation quietly wrong, which is the one failure mode physics must not
have. A file that already pairs the two is warned about on load and left alone:
dropping either component would be an edit to someone's scene made without
asking.

### Deleting a parent deletes its children

Unity, Unreal and Godot all do this, and the alternative is worse than it
sounds: an orphan keeps its local transform, which now means a world transform,
so a deleted parent scatters its children across the scene instead of taking
them with it. `despawn_recursive` returns everything it despawned so the undo
entry can name every id — an undo that revived the parent alone would leave the
children deleted for good.

A *despawn* that is not recursive (a load rollback, `Clear`) still leaves links
dangling, and that is handled the other way: an unresolved link draws as a root
and is kept. The two rules cover the two cases — a deliberate delete takes the
subtree, an accident of bookkeeping never loses data.

### The asset browser is a dock, and a drop is the placement

Unity's Project window, Unreal's Content Browser and Godot's FileSystem dock are
the same panel three times: a listing of the asset root, a thumbnail per entry,
and a drag that ends either on the scene or on a property field. All three dock
it rather than opening it as a picker, and all three instantiate where the
pointer released. Adopted whole — a modal picker cannot be dragged from, and a
sprite that appears at the origin has to be moved for no reason.

Two pieces of theirs are not adopted. There is no folder-tree pane beside the
tiles: it is a second tree next to the hierarchy, and Unreal's path bar reaches
the same directories in one row. And a directory is not scanned recursively into
one flat "all assets" view; the tree on disk is the tree on screen.

The listing lives in `fanalor-assets` (`browse::list`) and the panel in the
editor, on the seam this crate already has — `AssetWatcher` produces paths and
`Textures` consumes them, with `fanalor_core::App` joining the two. `browse`
knows about names, directories and extensions, and nothing about the GPU.

Everything under the root is listed, including files no loader claims. Those are
dimmed and cannot be dragged: hiding them reads as a failed copy, and letting
them be dragged would promise a loader that does not exist. Dotfiles are the one
exception, because `.gitkeep` and `.DS_Store` are bookkeeping.

The listing is re-read on a 1-second throttle rather than per frame or on a
button. Per frame is a syscall storm for a picture that changes a few times an
hour; a button is stale exactly when it matters, which is the moment an artist
alt-tabs back from an image editor. The asset watcher — which is already
running — is not the answer: it filters to the extensions that can become
textures, and this panel also lists directories and everything else.

A texture dropped on the viewport spawns a sprite named after the file, sized to
the texture's aspect with its longest side at the default scale, in one undo
entry, and refused outside `Editing` like every other edit. A texture dropped on
the inspector's texture field assigns it, and beats whatever was half-typed in
the box, because a drop is the more deliberate of the two gestures.

### A thumbnail is registered before the layout, and sampled raw

A panel cannot hand egui a texture while it is being laid out: the layout
callback runs *inside* `EguiLayer::prepare`, which already holds the layer
mutably. So `App` walks `Textures::loaded` before every layout and registers
whatever is new, and `UiFrame::thumbnail` hands the panel a finished
`TextureId`. The cost is that a texture named during a layout is drawable on the
*next* frame — the same lag, for the same reason, as "The viewport is one frame
behind" above. A blank tile for one frame is the whole of it.

Hot reload swaps a texture's contents under a stable handle, which leaves the id
correct and the view stale, addressing a texture that no longer exists. So
`reload_changed_assets` calls `update_view` for the handle whose file changed.

Sprite textures are `Rgba8UnormSrgb`, because the sprite pipeline does not
convert gamma and the sampler must. egui does convert, at the end of its own
shader, so a thumbnail sampled through that same view is converted twice and
every mid-tone darkens — the failure the viewport already had. `Texture`
therefore carries a second, non-sRGB view exactly as `RenderTarget` does, and
`Texture::raw_view` is what egui gets. Pinned by
`a_loaded_texture_keeps_its_colour_as_a_thumbnail` in `tests/headless_egui.rs`.

### A game camera is a component, and the viewport picks which camera it shows

The editor camera is not a scene camera. `ViewportCamera2D` moves the renderer's
`Camera2D` and belongs to the tool ("The editor owns the editor camera" above);
what a *shipped game* sees has to be authored, saved with the scene and present
in a build with no editor in it. Every engine draws this line in the same place:
Unity's `Camera` is a component on a `GameObject`, Godot's `Camera2D` is a node,
Unreal's is an actor, Bevy's is an entity — and none of them is the editor's own
viewport camera.

**`Camera` stores Unity's `orthographicSize`, not `Camera2D`'s zoom.** `size` is
half the world-space height the camera shows, so "this camera sees three units
of world" is a fact about the scene; a zoom factor is a fact about a viewport,
and the two differ by a reciprocal that would sit in a file forever. `size` is
converted at the seam, by `camera::view`, and `Camera2D::set_zoom` clamps
whatever comes out of it — a size dragged to zero produces an infinity that the
existing clamp already answers, so there is one place that decides what a broken
camera does rather than two.

**Which camera wins is `priority`, then the lower entity index.** Unity calls it
`depth` and Bevy calls it `order`; both, plus Godot's `enabled`, exist because a
scene holds several framings and renders through one, and deleting the others to
choose is not a choice anyone should have to make. `active` is the same flag
under Godot's and Bevy's name. The index tiebreak matters more than it looks:
without it the answer depends on query order, and a scene would silently change
which camera it renders through after a reload.

**Position comes from the composed `Transform`, and rotation is read for
nothing.** A camera parented to the thing it follows works before any follow
system exists, which is what `hierarchy::world_matrix` already gives for free. A
*turned* camera is not free: `Camera2D` is a position and a zoom, so rotation
would need a rotated view matrix and, behind it, a rotated `viewport_to_world`
that picking and every gizmo also read. That is a stage, not a field.

**The viewport is one panel with two modes, not two panels.** Unity, Unreal and
Godot all dock a Scene view and a Game view side by side. There is one viewport
here, so `View` switches which camera the frame was drawn with and parks the
editor camera while the game camera has it — pan and zoom survive the round trip,
which is what makes the toggle cheap enough to press. In `Game` the panel does
nothing else: no navigation, no `W`/`E`/`R`, no gizmo, no picking, no asset drop,
because none of those exist in a running game.

**Play does not touch the switch.** The transport already allows a gizmo drag
during play on purpose — it is how a body gets tuned while gravity acts on it —
and a Play that seized the viewport for the game camera would take that away
from whoever had the scene view up. Two docked views make that a non-question
for Unity; with one panel, leaving the choice with the user is the honest form
of the same answer.

**No active camera leaves the last framing on screen and says so in words.**
Unity writes "No cameras rendering" into a black Game view. The words are the
part that matters — they name a cause the author can fix — while blacking the
image out throws away the more useful of the two pictures for no gain.

Rejected:

- **A camera resource on the world rather than a component.** One camera, no
  priority, no serialisation question. It cannot express a scene with a menu
  camera and a gameplay camera, which is the first thing anyone builds, and it
  puts the framing somewhere a scene file does not reach.
- **Making the editor camera a scene entity too** (Godot briefly did something
  like this). It would put an editor-only object into every saved file and into
  every game build, and the previous entry rejected the same coupling from the
  other direction.
- **Per-camera viewport rectangles and render targets** (Unity's `rect`, split
  screen). Real, and it needs a second render target and a pass per camera. The
  frame today draws one scene into one target; this is the stage that follows,
  not a field on the component. (Stage 84 built it.)
- **Drawing every camera's rectangle in the scene view.** A scene with a camera
  per section becomes a screenful of overlapping rectangles. The selected one is
  drawn, which is Unity's answer, and the active one is drawn solid so the
  distinction is legible without opening the inspector.

### The player is a second binary, and the command line is what a build is told

A shipped game is `fanalor-player`, not `fanalor-editor --game`. Unity builds a
Player, Godot exports against a template that has no editor in it, and Unreal
ships without the editor module — all three separate the two *binaries* rather
than branching inside one, because the guarantee wanted here is a compile-time
one: egui, the panels, undo, the gizmos and the asset watcher cannot end up in
a build that does not link them. A flag can be got wrong at runtime; a
dependency edge that does not exist cannot be.

The player is wiring and nothing else — parse, load, `App::run` — because
everything it needs already exists one layer down. That is the test the split
was worth making: if the player had needed engine code the editor already had,
that code was in the wrong crate.

**The scene's camera is applied by `fanalor-core`, not by the player.** The
no-UI draw path frames through `camera::active_view` before it builds the
batch, so the `Camera` component means the same thing in a build as it does in
the editor's game view. Leaving it to the binary would make every game written
against this engine re-implement it, and would leave the editor as the only
thing that ever read a component authored for the opposite case. The editor
keeps its own answer — `View::show_game_camera` — because it has a second
camera to fall back to and a panel to say so in; both now go through one
lookup in `fanalor-scene`, and only the "no active camera" answer differs: the
editor keeps the last framing and writes it into the viewport, the player keeps
the default framing and logs it once, latched, so a sixty-a-second complaint
does not bury the log.

**The scene loads before the window opens.** A build that cannot read its scene
has nothing to be, and a window onto an empty world looks like a working build
of a broken game. Godot says "Cannot load main scene" and stops; the player
logs the error and exits non-zero.

**Physics runs from the first frame and hot reload is off.** There is no
authoring state to protect and no reason to watch files that will not change —
the two switches `App` already had, set the way a game sets them.

**What a build is told arrives as arguments** — `<scene>`, `--asset-root`,
`--title`, `--size` — parsed in `args.rs` rather than read inline in `main`.
Godot's export templates take `--main-pack`, Unreal's shipped binary takes a map
name and `-ResX`/`-ResY`. An unknown flag is refused rather than ignored, and a
second positional argument is refused rather than merged, because additive
scene loading is a real feature and not one this stage decided on. The window
title falls back to the scene file's stem, which is the closest thing to a
project name the player has been handed.

`assets/scenes/sandbox.ron` is what the player is run against: a camera, a
floor and two crates that fall onto it. It is pinned by a test in the player
crate — the sample a `cargo run` in the README points at must keep parsing, and
a scene file is exactly the kind of artefact that rots silently.

Rejected:

- **A `--editor` flag on one binary.** One target to build, and every editor
  dependency in the shipped game forever.
- **A project settings file now** (Godot's `project.godot`, Unity's
  ProjectSettings). It is the right shape for the same information — which
  scene boots, window size, title — and it is a stage of its own, with an
  editor UI to author it and an export step to write it. The command line is
  what that stage will read *into*, so nothing here has to be undone.
- **A `fanalor-runtime` library between `fanalor-core` and the player**, holding
  the wiring "any game" needs. The wiring is sixty lines with one caller; a
  crate for it would be an abstraction invented before its second user.
- **Loading several scenes into one world.** Additive loading is real — Unity
  has it — but it needs an answer for duplicate `SceneId`s and for which scene
  an entity belongs to when one is unloaded. Refusing a second scene now costs
  nothing later.

### The game gets two ticks, and they run before the steps

Stage 19 shipped a binary that could show a scene and not react to a key. The
loop now hands the game its turn through two hooks — `App::with_update`, once
per frame, and `App::with_fixed_update`, once before each physics step — both
taking a `Tick`: the world, the frame's `Input`, the `delta` that applies, and
the last step's contacts.

**Two hooks, because a frame and a step are not the same clock.** Unity splits
`Update` from `FixedUpdate`, Godot `_process` from `_physics_process`, and both
for the reason the split is unavoidable here: a frame owes zero, one or several
fixed steps, so a velocity written per frame is scaled by the frame rate, while
an *edge* — the frame a key went down — is only seen once per frame and would
be read twice, or missed entirely, by a per-step hook. `Tick::input` is in both
and the doc comment says which reads belong where, because the compiler cannot.

**One context type for both.** Unity's callbacks take no arguments and read
`Time.deltaTime` or `Time.fixedDeltaTime` off a global — a tick that can read
the wrong clock. Godot passes the right `delta` in, which is the better shape,
and once `delta` is a field the two hooks want the same four things and a second
type would differ only in its name.

**The tick runs before the steps, not after.** Unity's nominal order is
`FixedUpdate` → `Update` → render, which costs a velocity set from input one
step of latency before anything integrates it. Input here is read at the top of
the frame, so the frame that saw the key is the frame that moves. The fixed tick
runs immediately before its own step, so a force it applies acts during that
step rather than the next one.

**The per-frame tick is gated on the simulation switch; the fixed tick is gated
on a step happening.** Game logic must not run while an editor is authoring —
Unity runs scripts in play mode only, and `[ExecuteInEditMode]` is the opt-in
exception — so `run_update` checks `is_running`. A *requested* step, which is
what the editor's Step button asks for while paused, still runs the fixed tick:
"advance the world by one step" has to mean the whole world, logic included.
The two paths were merged into one loop for exactly this reason; two loops meant
two places to forget the hook.

`PhysicsWorld::owed_steps` exists because of the interleaving: `advance` runs
the whole loop internally, and a caller that must do something *between* steps
cannot use it. Splitting the count out keeps `step_once` the one place in
`fanalor-physics2d` where a step happens, and stops `fanalor-core` from owning a
second clock to work the count out for itself.

**`with_physics` became `with_simulation`.** The switch was never only about
physics — it is whether the world is live — and a game with no rigid bodies had
to ask for physics to get its logic ticking. The runtime names (`set_simulating`,
`is_simulating`) already said this; the builder now agrees with them.

The platformer was the API's first user: walk with `A`/`D`, jump with
`Space` when there is something flat underfoot, and a camera that eases
after the walker. It began as an example of `fanalor-core`, and became the
`games/platformer` crate in stage 76, when a game became a crate the editor
loads.

Rejected:

- **One hook, per frame only.** Simpler, and it makes every game that touches a
  rigid body frame-rate dependent — the bug both other engines split their
  callbacks to prevent.
- **A `Vec` of systems, Bevy-style scheduling.** Ordering, change detection and
  parameter injection are a scheduler, and a scheduler is a subsystem with its
  own stage. Two closures cover a game today and do not have to be undone to
  add one later.
- **Handing the callback `&mut App`.** Every private field of the platform
  layer becomes public surface, and the borrow checker stops the callback from
  touching the renderer mid-frame anyway.
- **Collision events (`on_collision_enter`).** Real, and it needs the solver to
  diff its pairs from step to step and an ordering answer for despawns during a
  callback. `Tick::contacts` answered "am I standing on something" without
  deciding any of that. The stage below decides it.

### A collider carries two masks, a sensor is a mark, events are a stream

Stage 20 gave a game its turn and nothing to react to. Every collider collided
with every other one, the example worked out whether it was standing on
anything by scanning `tick.contacts` by hand, and there was no way to ask the
world a question without a body already touching the answer. Coins, doors,
checkpoints, one-way platforms and a reliable ground check were all blocked on
the same four missing pieces: filtering, sensors, events and queries.

**Two masks per collider, not a global matrix.** Unity has thirty-two *named*
layers and one collision matrix in Project Settings; Godot, Box2D and Rapier
each put a pair of bitmasks on the collider itself. The matrix is a project
settings file, and stage 19 deliberately decided there is no project settings
file — a `CollisionLayers { layers, mask }` serialises next to the collider it
belongs to and needs no global anything. The rule is **symmetric**: a pair
interacts only when each side is on a layer the other looks at. Godot's
one-sided test, where A detects B while B walks straight through A, is the
source of its most reported confusion. The test happens in `candidate_pairs`,
before the bounds test, because it is cheaper and because a pair that can never
interact is not a candidate.

**A sensor is a marker component.** `Sensor` is Unity's `isTrigger` and Box2D's
sensor fixture; Godot's `Area2D` is a separate *node*, which has no equivalent
here because this engine has components, not nodes. It is a marker rather than
a flag on `Collider` for the reason `PhysicsMaterial` is its own component:
`Collider` is an enum, and a flag on it is repeated in every variant and in
every shape added later. `collide` splits its findings into
`Overlaps { contacts, sensors }`, so a sensor never reaches the solver, never
enters the impulse cache and never appears in `PhysicsWorld::contacts`. That
keeps `contacts()` meaning "what the solver resolved", which is what a ground
check reads: nothing can stand on a trigger.

**Events are a diff of what was touching.** `Touching` keeps the last step's
pairs and diffs them: new pairs `Began`, missing pairs `Ended`. There is no
`Stayed` — that is what `contacts()` already is, and one event per resting pair
per step would mean a settled stack generating events forever for standing
still. A despawned entity is not a special case: it stops being a candidate, so
its pairs go missing and end like any other, which is what a pickup that
deletes itself needs. `reset()` clears the set silently, or the editor's Stop
would open the next session by ending every pair of a scene that is no longer
loaded. The set is a `BTreeMap`, so the order is fixed — an event order that
changes between two runs of one scene is a bug nobody can reproduce.

**Each hook is handed every event exactly once.** Contacts are *state* and
events are a *stream*, so they cannot follow the same rule. The fixed tick
reads the last step's, since the step it precedes has not run. The per-frame
tick reads everything since its own last turn, which is why `App` buffers them:
a frame can owe two steps and `PhysicsWorld` only keeps the latest, so a pickup
taken on the first would vanish. The buffer is emptied every frame whether or
not a game installed a hook, so it cannot grow for a session. Unity delivers
its trigger callbacks in the physics loop only and leaves the per-frame case
undefined; defining it costs one `Vec`.

**Queries take `&World` and nothing else.** `query::ray`, `query::point` and
`query::overlap_aabb` are not methods on `PhysicsWorld` because they need none
of its state — which means the editor can ask, a test can ask with no
simulation at all, and a game can ask from either tick. `QueryFilter` carries
*one* mask, not the pair a collider has: a query has no layers of its own to be
looked at, which is the shape of Unity's `LayerMask` argument and Rapier's
`QueryFilter`. Sensors are skipped unless asked for, so a shot does not stop at
a trigger volume. A ray that starts inside a shape hits it at distance zero
with the ray reversed as the normal — silence there is the classic surprise,
where a ground check begun a hair inside the floor reports thin air. Box casts
are the slab test in the box's own frame, so an oriented box is one inverse
rotation away rather than a second code path, and `overlap_aabb` runs the real
narrow phase rather than comparing bounds: the corner of a turned crate is
empty space, and a query that says otherwise is worse than no query.

The editor gains the rows to author both — a `Sensor` checkbox and a toggle per
layer, hung off the *collider* rather than off the filter, because an entity
whose filter cannot be reached until it has one would never get its first — and
the debug overlay draws sensors in their own colour, since a trigger is an
invisible rectangle by design. Drawing the widget writes nothing: only a real
change inserts a component, so selecting a collider does not add a filter that
says nothing to the scene file.

The platformer example is the first user of all of it. Its ground check is now
one short ray per foot, which answers before the first contact exists and keeps
a walker whose middle overhangs a ledge standing on it, and its coins are
static sensors carrying a `Coin` component the *example* defines — nothing
registers that type and nothing in the engine knows it exists, which is what an
in-house ECS is for.

Rejected:

- **Named layers and a collision matrix.** Both need a project settings file
  and a UI to edit it. The masks work today and a name table can be laid over
  them later without changing what is stored.
- **Box2D's `groupIndex`.** A third rule that overrules the other two: nobody
  can predict the result of a filter with three interacting mechanisms.
- **`Area2D` as an entity kind.** Nodes are Godot's model, not this one.
- **A `Stayed` event.** `contacts()` is that state, every step, already.
- **Callbacks on the component (`on_enter: fn`).** A `dyn Fn` inside a
  component that has to serialise into a scene file is not serialisable, and
  the ordering questions — despawning during a callback, reentrancy — are
  exactly what a stream read in the tick avoids.
- **Filtering after the narrow phase.** Correct and wasteful: it pays for the
  bounds test, and for the manifold, of every pair that was never going to
  interact.

### A sheet is a slicing, a sprite is an index into it

A sprite used to be a whole texture, so there were no character sheets, no
tilesets and no animation of any kind. Three things fix that: a rectangle of a
texture, a named set of those rectangles, and a clock that walks through them.

**A frame is texels, not UVs.** Unity, Godot, Bevy and Aseprite's exporter all
store a region in pixels, because pixels are what a sheet is authored in and
what a slicer produces. `0.0625` is nobody's idea of a sixteen-pixel cell. The
conversion happens once, at batch time, against the sheet size the atlas
carries.

**The slicing is an asset; what a sprite shows is an index into it.** Bevy's
`TextureAtlasLayout` made the same split and it is the right one: a slicing is
geometry, so one file serves every sheet cut the same way — four palette swaps
of a character share it instead of copying it four times. Godot's `AtlasTexture`
binds region to texture and needs one resource per frame; Unity's slice table
lives in an importer `.meta` this engine has no equivalent of. `Atlas::texture`
is only an authoring hint, so the editor can assign both in one drag; nothing at
draw time reads it.

`hero.atlas.ron` is versioned like `SceneFile`, and a wrong version is refused
rather than guessed at. It describes a `grid` — cell, columns, rows, margin,
padding — or explicit `frames`, or both, because a sheet that is a grid plus two
odd rectangles is one file. `Atlases` is `Textures`' shape exactly: `load`,
`by_path_handle`, `reload`, `get`, keyed by `Handle<Atlas>`, so the two stores
have one hot-reload story between them. It needs no GPU, which is what keeps
every test of it headless. The watcher filters on the `.atlas.ron` suffix rather
than the `ron` extension, so re-cutting a sheet reloads and a scene save stays
silent.

**One function decides where a sprite's corners are.** `sprite::quad::quad`
returns the extents, the UVs and the texture to bind, and both `SpriteBatch` and
`pick::sprite_at` call it. `Sprite::HALF_EXTENT` as a shared constant was enough
while every sprite was a unit square; once a frame's size and a pixels-per-unit
decide the extents, two call sites computing them separately is a click that
lands somewhere other than the pixels it appears to, with nothing to report it.

Both callers take a `Sheets`: the atlas store, and a `TextureSizes`. A trait
rather than `&Textures` because `Textures` cannot exist without a device, and
this geometry is exactly what has to stay assertable headless — the editor and
the draw path pass `Textures`, a test passes a map. Both stores are optional,
and absent gives the unit quad every scene on disk was authored against.

**A frame that is not there draws the placeholder checker**, which is what a
missing texture already draws. Drawing nothing is a silent failure; clamping to
the last frame hides an authoring mistake in the one place it would be seen.

**The flips are explicit**, as they are in all three of Unity, Godot and Bevy,
even though a negative scale already mirrors: scale is the transform's, shared
with the collider and the gizmo, and turning a character round must not resize
its physics. `pixels_per_unit` is `Option`: `None` keeps the original rule — the
quad is one unit and the transform's scale is its size — so no scene changes
meaning.

**An animation is a list of indices, not a range.** A run cycle that returns to
frame 1 between 0 and 2 is the common case and a range cannot say it.
`SpriteAnimation` advances once per *frame*, not per physics step: what is drawn
is not what is simulated, and a clip on the fixed clock would show two frames at
once whenever a frame owed two steps and none when it owed zero. It is gated on
the same simulation switch the game's tick is, so an editor that is authoring
does not animate the sprite being placed. Looping wraps on the elapsed time
rather than by stepping the index, so a stalled frame lands on the phase it
would have reached anyway and `elapsed` stays bounded; not looping stops on the
last frame and stays, which is what a death animation is. Where a clip had
reached is never serialised — a scene that reopened mid-blink would change its
own diff on every save.

Rejected:

- **A state machine.** Unity's `Animator` graph and Godot's `AnimationTree` are
  a subsystem of their own — transitions, conditions, blending. A game today
  changes clips by writing the component, which is what Bevy's users did for
  years with a timer and an index. (Stage 70 added one, as its own file.)
- **Per-frame durations.** Aseprite exports them; a second rate per frame is a
  timeline, and a timeline wants tracks, keys and an editor for them.
- **`AtlasTexture`-per-region.** One resource per frame of every sheet, and the
  slicing stops being reusable across palette swaps.
- **A negative scale as the flip.** It resizes the collider and moves the
  gizmo, because it is the same number.
- **Clamping an out-of-range frame.** The mistake becomes invisible exactly
  where it would have been seen.

### The mixer is ours; `cpal` is a device and `symphonia` a decoder

Stage 23a. Nothing made a sound; stage 21 had already given a game the moment a
coin is taken.

**What the engines actually do.** Unity ships a native mixer of FMOD descent
and drives the platform under it, with FMOD Studio and Wwise as replacements
rather than as the thing being wrapped. Unreal's Audio Mixer is Epic's, with
XAudio2, CoreAudio and SDL as backends beneath it. Godot writes its mixer and
its buses and talks to WASAPI, ALSA, PulseAudio and CoreAudio. The one engine
that delegates is Bevy, whose `bevy_audio` is a thin layer over `rodio` — and
the ecosystem's answer to it is `bevy_kira_audio`, which people reach for the
moment they want a bus or a tween. Four data points, and the odd one out is the
one that hands the mixer away.

So the layer we own is the mixer, and the layer we take is the same one they
take: a device to hand finished buffers to, and a decoder to turn files into
samples. `cpal` is the first, `symphonia` the second. `kira` and `rodio` were
rejected not for weight but for position — both sit exactly where the mixer
belongs, and every question below would have been answered by their API instead
of by this engine.

The second reason is testability. `Mixer` and `Voice` have no thread, no device
and no clock: they are `&mut [f32]` in, samples out. Every rule in this section
is a unit test that runs on a build machine with no sound card, which is the
property a wrapped mixer cannot give and the one that made the missing-device
question easy to answer.

**The layering.** `fanalor-audio` owns `cpal` and `symphonia`, the way
`fanalor-render` owns `wgpu` and `fanalor-core` owns `winit`. Inside it, `mixer`
and `voice` are pure arithmetic, `decode` is the only file reader, `device` is
the thin `cpal` shell with no tests of its own — what could be tested there is
`cpal` — and `audio` is the seam the engine holds. `fanalor-assets::Clips` is
the cache, beside `Textures` and `Atlases` and shaped like them.

**Nothing shared, nothing locked.** The device callback runs on a thread the OS
will not wait for: a mutex it blocks on is a gap in the speakers. The main
thread posts `Command`s down an `mpsc` channel and the callback drains them
with `try_iter` before rendering, so a sound triggered this frame starts in
this buffer. Clips travel *back* out through a second channel when a voice
ends, so the last `Arc` is dropped by the thread that can afford to free a
megabyte — freeing it inside the callback is the one unbounded piece of work
that would otherwise be there.

**A silent `Audio` is a working `Audio`.** No device is not an error: it logs
once and hands back an `Audio` that accepts every call and issues real
`VoiceId`s. That is the rule the rest of the engine already follows — a missing
texture draws the checker, a missing camera keeps the default framing — and it
is also why `App::default()` needs no sound card and every test above stays
headless. A device that dies mid-run collapses to the same state on the first
failed send.

**The decisions inside the mix.**

- *Panning* is constant power: the gains are `cos` and `sin` of the angle the
  pan describes, so a sound does not swell as it crosses the centre. A centred
  sound is −3 dB in each ear, as it is on every mixing desk.
- *Falloff* is squared linear, reaching exactly zero at the source's `range`.
  Unity and Godot default to an inverse law, which never reaches zero and
  therefore needs a `maxDistance` cut-off bolted on — a step in the curve
  exactly where a sound is quietest and most likely to be crossing it. A curve
  that arrives at zero on its own has no cut-off to hear, and near the listener
  it is within a few decibels of the inverse law. A tilemap of ambient sources
  (stage 25) is what makes this matter.
- *Only x* panning. Both ears are on the same horizontal line and this is a 2D
  engine; height reaches the mix through the distance, which is where it
  belongs. A vertical pan would be a head model for an axis with no interaural
  difference.
- *Voice stealing* takes the oldest at a ceiling of 64. The sound just asked
  for is tied to something that happened on screen; the one half-played is the
  one a listener misses least. Unity's rule, and its default too.
- *Hard clipping* at the end of the buffer, because a host handed a sample out
  of range may wrap it into a crack. Replaced in 23b by a limiter, with the
  clamp kept underneath it — see below.
- *Whole-file decode*, no streaming. Streaming is a second asset kind with its
  own buffering, which is the line Unity draws between `Decompress On Load` and
  `Streaming`; nothing this engine ships is long enough to need the other side
  of it yet.
- *WAV and OGG Vorbis only*, `default-features = false`, exactly as `image` is
  PNG-only. MP3 buys nothing over Vorbis for a game's own assets.

**In the scene.** `AudioSource` carries a path and a `#[serde(skip)]` handle,
like `Sprite`, and `App` resolves every one of them when the loop resumes and
when Open replaces the world. `AudioListener` deliberately has no `priority`
where `Camera` has one: a scene holds several framings and renders through one,
which is real authoring; a scene does not hold several sets of ears. Two active
listeners is a mistake to make deterministic — lowest entity index wins — not a
knob to add. No listener at all plays every source flat with a line in the log,
which is the same call `SceneFraming` makes for a missing camera: a scene that
went silent because nobody added a component would be a worse answer than one
that plays.

`play_on_spawn` is started once, recorded by the same map that tracks which
voice each source is playing on, and the whole thing is gated on the simulation
switch — so an editor's Stop silences everything and its Play starts the
scene's sounds afresh. Sources are moved every frame from the listener; a
one-shot from `Tick::audio` is not, because it is not tied to an entity, which
is exactly what lets a coin be heard after it is despawned.

### Buses are names in code, every gain is a ramp, and a reload needs no message

Stage 23b: what 23a left — groups with a volume, fades, a limiter instead of
the clip, hot reload, and an inspector that can play the sound.

**Where the bus names live.** Unity keeps them in an `AudioMixer` asset, Godot
in `default_bus_layout.tres`, Unreal in `SoundClass` assets. This engine has no
project settings file, and stages 19 and 21 both refused to invent one, so the
table is code: `Buses::default()` is master, music, sfx, ui, and a game hands
`App::with_buses` its own. The scene stores the *name*; the mixer sees a
`BusId` resolved once on the main thread, so a file still means the same bus
after the table changes order and the audio thread never compares a string.

- *An unknown name registers a bus* at unity gain rather than being refused or
  folded into the master. Refusing silences a sound for no visible reason;
  folding plays it but leaves a slider that will never reach it. Registering
  gives a working group under the name it was typed as. Past `MAX_BUSES` (32)
  it falls back to the master — audible, with a warning — so a scene of typos
  cannot grow the table forever.
- *Routing is one level*, Godot's shape: every bus feeds the master. A bus
  graph wants topology validation and a cycle check, and earns them when there
  is an effect to put on an intermediate node.
- *An empty name is the master*, and is not written to the file, so scenes from
  before buses save byte-identical.

**Every gain is a `Ramp`.** A gain written straight into the multiply steps
inside a buffer, and a step is a click — the reason JUCE has `SmoothedValue`
and Web Audio has `linearRampToValueAtTime`. A voice carries three: `left` and
`right` (the pan law's gains, smoothed over `SMOOTHING` = 15 ms because a moving
source is re-panned every frame) and a `fader` for fades, kept separate so the
next frame's position cannot undo a fade. Linear, not exponential: the ramp
that runs most is the 15 ms one, where the curves are indistinguishable. Stops
are de-clicked over the same 15 ms; `fade_out` is the same command with a
longer time, and a fade on a stopping voice cancels the stop.

**Per-bus gain without per-bus buffers.** Each voice is handed a *copy* of its
bus's ramp at the top of the buffer and steps it frame by frame; the mixer then
advances the real one by the buffer's length. Every voice on a bus hears the
same fade at the same frame, a bus with nothing on it still arrives on time,
and nothing is allocated on the audio thread. The master's ramp multiplies the
finished sum, then the limiter runs.

**The limiter** is feed-forward, linked across channels, 1 ms attack and
100 ms release, holding 0.99. No look-ahead: it would cost a buffer of latency
on everything, which this engine spends nowhere else. A transient faster than
the attack therefore still gets through, which is why the clamp stays under it
— and why a `NaN` reaching it becomes silence there.

**`Audio` mirrors the bus volumes** on the main thread, for a settings screen
to read and so `Audio::connect` can hand a device opened late the mix a game
set on the silent `Audio` before the window existed. `App` no longer replaces
its `Audio` at resume; it connects the one it has.

**Hot reload needs no command to the mixer.** 23a expected one, because it
pictured the samples being replaced under a voice. They are not: a `Clip` is an
immutable `Arc`, `Clips::reload` swaps which one the handle names, and a voice
already playing finishes the take it started with. What *does* need doing is
restarting the scene sources playing that clip, so a looping ambience picks up
the edit; `App` stops and forgets them and `play_on_spawn` starts them on the
next frame. A file that will not decode mid-save keeps the old samples, as
textures and atlases do.

**Audition** is a button pair in the inspector, not a checkbox: nothing about
it is saved. It plays through the game's own `Audio` — one stream, through the
buses and the limiter — flat, at the source's volume, on its bus. One at a
time; a second Play stops the first. A clip dropped on the viewport becomes an
entity with an `AudioSource` and no sprite, Unity's answer.

### A prefab is a scene file, and an instance forgets it

Stage 24a. Everything after this stamps out copies — enemies, bullets, tiles,
particles — and should share one mechanism.

**Prior art.** Unity: a prefab asset, instances carrying overrides, variants.
Godot: a scene is a node tree, instancing inherits it, "make local" breaks the
link. Unreal: blueprint classes. All three separate the asset from the
instance, and all three have paid for override propagation.

**The asset is the format that already exists.** A prefab is a `SceneFile` —
one or more roots, the same `.ron`, read through the same `ComponentRegistry`
— so nothing new has to read one and any scene can be instanced. `Prefabs`
lives in `fanalor-scene`, not beside the other stores in `fanalor-assets`,
because parsing one is this crate's format and depends on its components.
Version is checked once at read, not per spawn.

**`prefab::spawn(world, registry, prefab, at)`**, all-or-nothing like a load:

- *Fresh `SceneId` per entity*, so two instances never save under one id.
- *Parent links inside the prefab are remapped and resolved on the spot.* No
  whole-world `resolve_parents` pass: every entity a link can name was made by
  this call, which matters for a bullet spawned every frame into a big level.
- *Links to a parent outside the prefab are cut* and the entity becomes a
  root. A fragment cut from a bigger scene still names its old parent, and
  following it would hang every instance off one entity.
- *Roots are placed by `at`*, composed in front of their own transform; a
  translation-only `at` is an addition, so an authored rotation and scale are
  not put through a matrix decomposition for nothing. Children stay local.
- *Instantiate and forget* — until stage 64, which keeps instances in step
  with their file (below). Since 24b each root carries a
  `PrefabInstance { source }`, and since 64 every entity a `PrefabPart`.

**The tick spawns, the loop resolves.** `Tick::spawn` cannot resolve a sprite's
texture — that needs the GPU, which a tick is deliberately not handed — so it
queues the entities, and `App` resolves textures, slicings and clips *per
entity* right after each tick (and after the steps, for the fixed one). An
entity is complete before anything but the tick that made it sees it. The
prefab store is lazy and needs no window, so headless runs spawn too;
`App::spawn` is the setup-time twin, and `App::with_registry` is how a game's
own components (the platformer's `Coin`) ride in a prefab.

**Hot reload** reaches prefabs through the watcher, which now treats any `.ron`
that is not `*.atlas.ron` as an asset event. Since stage 64 existing instances
take the edit too, but for what they override; the next spawn gets it whole.

### The instance link, and authoring prefabs in the editor

Stage 24b.

**`PrefabInstance { source: AssetPath }` on every instance root.** Unity's
`m_SourcePrefab`, Godot's `instance=ExtResource(...)`. Recorded and inert until
stage 64 read it back (below) — and that stage found every scene saved before
it already saying what each instance came from.
`Prefabs::load` stamps the read path on the `Prefab` (`with_source`), and
`spawn` writes the link on each root, *replacing* any link the root's record
carried: a root is an instance of what it was just spawned from. A child's own
link is kept — that child is a nested instance. A `Prefab` built in memory has
no source and links nothing.

**Nested prefabs are records, not references.** A file holding an instance of
another holds that instance's entities in full, plus its link. A spawn copies
records and never follows a link, so a cycle cannot hang a spawn today. It is
refused anyway, at the one place one can be made — `prefab::write` — because the
propagation stage *will* walk these links. (Stage 126 does: nested instances
are now stored linked and the store follows them; see "An instance follows
its file".) `prefab::reaches` walks the nested
sources (links on records parented inside the file; a root's link says nothing
about content) through the `Prefabs` cache with a visited set, so a diamond is
walked once and a hand-written loop that misses the target ends.

**`prefab::fragment` cuts a root and its descendants out of a world.** On the
root only: the parent link is dropped (it names an entity the prefab does not
hold), its own `PrefabInstance` is dropped (it *is* the prefab now), and its
translation is zeroed while rotation and scale stay — a spawn places roots
around `at`, so a prefab saved where it stood in the level would land that far
from every cursor. Godot's saved branch is likewise local to its own root;
Unity keeps the position and authors reset it by hand. `format::write` is split
out of `save` so the fragment comes out formatted exactly like a scene.

**Editor.** The browser lists any `.ron` that is not a slicing as
`EntryKind::Scene`, draggable like a texture. Dropping one on the viewport
spawns it through the *same* `Prefabs` the game's ticks use (now on `UiFrame`),
so a hot-reloaded prefab drops as it now is; every entity goes in one undo
entry (`spawn::record_all`), and the spawned assets are resolved per entity
(`UiFrame::resolve_assets_of`, sharing `spawning::resolve_entity` with the
loop's queue). **Scene ▸ Create prefab from selection** writes the selection to
the browser's open folder as `<name>.ron` — `<name> N.ron` when taken, never an
overwrite, Unity's rule — then links the selection to it as one undo entry. The
undo removes the link and leaves the file: an undo that deleted assets would be
the only one in the editor that touched the asset folder.

### A tilemap layer is one entity, its chunks live inside it

Stage 25a. The 2D content path, on top of stage 22's atlas.

**Prior art.** Godot 4 split `TileMap` into one `TileMapLayer` node per layer,
with rendering quadrants (16 by default) inside each. Unity: a `Tilemap`
component per layer plus `TilemapRenderer`. bevy_ecs_tilemap: an entity per
tile. Tiled and LDtk: infinite maps stored as chunks.

**One entity per layer, not per chunk or per tile.** The plan sketch said one
entity per chunk; dropped, because painting across a chunk border would then be
an entity spawn, and the hierarchy would list chunks nobody authored. Per tile
makes a 100×100 level ten thousand entities that every query, save and
hierarchy walk carries. A layer ("ground", "foliage in front") is what an author
thinks about, so it is the entity, with its own `Transform`, `sort_order` and
place in the hierarchy.

**Sparse chunks, dense cells.** `Tilemap` holds a `BTreeMap<(i32, i32), Chunk>`,
each a 16×16 boxed array. Cell → chunk is `div_euclid`, so cell `-1` is chunk
`-1`. Painting at negative coordinates or on a far island costs one chunk;
erasing a chunk's last tile drops it, so an erased map saves as nothing. Cell
`(x, y)` covers `x..x+1` × `y..y+1` tiles in the entity's space: its lower-left
corner is on the origin, as in Godot, Unity and Tiled.

**Cells use Tiled's encoding.** `0` is empty, otherwise frame + 1 with flip X/Y
in bits 31/30, so a frame tops out at 2³⁰ − 2 and `set` refuses (logs) anything
above it rather than wrapping. On disk a layer is `chunks: [(at: (x, y),
cells: [...256])]` in key order, so two saves are byte-identical; a chunk of the
wrong length or listed twice is a load error, not a guess.

**The tileset is an atlas; the layer keeps both paths.** Like `Sprite`, a layer
names `texture` and `atlas` and resolves both handles through the same stores,
in the same places (`resolve_world_*`, the per-entity `spawning::resolve_entity`).
A cell is a frame index into the atlas.

**Meshed into the sprite batch.** `SpriteBatch::from_world` collects sprites and
layers into one list sorted by `draw_key(entity, sort_order)` (now taking the
order, not a `Sprite`), so a layer sits behind or in front of sprites by number.
`tilemap::mesh::push` emits one quad per tile through `SpriteBatch::push_quad`,
which `push` now uses as well; a layer binds one sheet, so it is one range. A
frame the atlas lacks draws the placeholder, as a sprite's does. Rebuilt every
frame with the sprites; caching a mesh per chunk, and culling chunks against the
camera, are the next steps when a level makes them show.

**Editor.** An inspector section edits colour, sort order, tile size, the two
paths and the collision flag, and shows the tile count and bounds; **Scene ▸
Spawn tilemap** adds an empty layer at sort order −1. A click selects a layer
where it has a tile — not its bounding box, which would cover the sky over an
L-shaped level — weighed against the sprite under the same point by the same
`draw_key` (`pick::entity_at`).

### A solid layer's tiles become generated static boxes

Stage 25b.

**Solidity is per layer** (`Tilemap::collision`), Unity's `TilemapCollider2D`
shape. Godot marks it per tile in the TileSet's physics layer instead, which
lets one layer mix ground and decoration; a level keeps those on separate
layers anyway, and per-frame solidity in the atlas is a later addition that
this flag does not block.

**Generated entities, not a compound shape.** The physics keys every contact,
cached impulse and event by `Entity` and knows one collider per entity. A
"tilemap collider" addressing parts of an entity would have to teach all of
that; a static box per merged rectangle needs nothing. Each box is an entity
with `Transform`, `RigidBody::new_static()`, `Collider::Box` and a
`TileCollider { layer }` mark, plus copies of the layer's `CollisionLayers`,
`PhysicsMaterial` and `Sensor`. No `SceneId`, so never saved, listed or picked
— derived data, like a mesh. Events name the box; `TileCollider::layer` maps
back. Physics reads a collider's `Transform` as world space, so a box is
placed through the layer's composed matrix: a parented, turned or scaled
layer is solid where it is drawn.

**Merged greedily** (`tilemap::solid_boxes`): runs per row, a run grows upward
while the row above holds the identical run. A solid block is one box
whatever its size — the case that matters for both broad-phase count and the
seam a body catches on between two boxes. Not the minimum cover; linear and
deterministic instead.

**Rebuilt when stale, checked every frame.** `sync_colliders` keeps on each
box what it was built from — the layer's `Revision`, tile size, world matrix
and copied filter — and rebuilds a layer whose inputs differ; boxes whose
layer is gone or no longer solid are despawned. `App::advance` calls it before
the physics steps (editing too, so the overlay shows them) and after each
fixed tick inside the step loop. A rebuild means new entities, so bodies on a
layer painted mid-play lose one step of warm start; reusing entities is not
worth the bookkeeping yet.

**`Revision` compares equal to every other revision.** A fresh number from a
global counter on construction, on deserialize and on every `set`/`clear` that
changes something; clones share it. Its `PartialEq` is always `true` so the
derived `Tilemap` equality still means "same cells". An undo replaces the
component with a deserialized copy, which is a fresh revision, so the boxes
rebuild rather than trust a number that happened to match.

### Painting is a viewport mode while a layer is selected

Stage 25b. Godot's TileMap editor shape: with a paint tool armed and a
`Tilemap` selected, a drag paints instead of grabbing the gizmo and a click
paints instead of selecting. Unity's separate Tile Palette window owns the
scene view the same way while one of its tools is active.

**Keys are Unity's Tile Palette ones** — `B` brush, `U` rectangle, `D` eraser —
for the reason `W`/`E`/`R` are the transform keys. Godot's put the rectangle
on `R`, which is Scale here. Tool keys are ignored while the right button is
held, since that is the WASD fly chord and `D` is in it. `W`/`E`/`R`, or
selecting anything that is not a layer, disarms painting, so the toolbar never
shows a paint tool pressed over a gizmo.

**A stroke paints the segment, not the point.** A fast drag crosses several
cells per frame; the brush and eraser walk every cell from the previous
frame's (Bresenham) so the line has no gaps. A rectangle fills on release, and
refuses — whole, logged — anything over `MAX_FILL` (2²⁰) cells, so a mis-drag
across a zoomed-out view cannot freeze the editor.

**One stroke, one undo entry.** The history watches the selection and a stroke
edits only the selected layer, so it claims the open entry each frame it is
live, the gizmo's mechanism. The stroke carries its own tool, so a key pressed
mid-stroke arms the next one.

**The palette is the tileset's frames, drawn from the sheet thumbnail**, in
the inspector beside the tileset path. Picking a tile arms the brush if
nothing is armed. The brush is editor state, not a scene edit.

Not done, on purpose: a per-chunk mesh cache and camera culling (no level
makes the per-frame rebuild show yet), auto-tiling, animated tiles,
isometric/hex grids, per-tile solidity. (Culling landed in 33, animated
tiles in 38, auto-tiling in 39–40, the mesh cache in 44.)

### Text is quads in the sprite batch, from one glyph atlas per font

(Stage 91 replaced the per-character layout and the atlas per font: see
"Text is shaped by run, and a missing glyph falls back to the next font".)

Stage 26a. A `Text` (content, optional font path, `size` in entity units,
`pixels_per_em` raster resolution, colour, `Align`, `sort_order`) is drawn in
world space by the sprite pipeline: one quad per inked glyph, pushed into the
same `(sort_order, entity)` list as sprites and tilemap layers, so a label sorts
among them like any other drawable. No second pipeline and no screen-space pass
yet — that is 26b.

- **`fontdue` rasterizes; the layout is ours.** `fontdue::layout::Layout`
  applies no kerning and aligns only inside a `max_width` box. Our
  `fanalor_assets::fonts::layout` is pens along `
`-split lines with
  `horizontal_kern_indexed`, plus each line's width; the scene aligns about the
  entity's origin. Origin is the first baseline at the aligned end.
- **`Fonts` is CPU-only except `upload`.** Same shape as `Textures`/`Atlases`:
  load once per path, stable handle, reload in place. `fonts/Ubuntu-Light.ttf`
  (egui's face, UFL beside it) is `DEFAULT_FONT`, loaded at construction and
  registered under its path. A file that will not parse gets its own slot with
  a clone of the default face; with no default either, a faceless slot that
  draws nothing. A reload resets the font's atlas (glyph indices may mean other
  shapes) and keeps its texture handle.
- **One atlas per font, keyed by `(glyph, px)`.** Shelf packing (best fit by
  height), 1 px padding right/below, white RGB with coverage in alpha — alpha
  is linear in `Rgba8UnormSrgb`, so it reaches the blend as rasterized and the
  vertex colour tints white. Starts 256², doubles and repacks (keeping each
  glyph's coverage, no re-raster) up to 4096²; a glyph that cannot fit is
  logged once and remembered with no rect. Pinned by
  `fanalor-scene/tests/headless_text.rs`.
- **Prepare, upload, then batch.** A growth moves every glyph, so UVs are only
  valid after the frame's last insertion. `text::prepare` rasterizes every
  text's misses, `Fonts::upload` replaces dirty atlases through
  `Textures::insert_generated` / `Textures::replace` (stable handle, new texture
  + bind group), and only then does `SpriteBatch::from_world` read them.
  `Sheets` carries `fonts`, so draw and pick ask the same store.
- **Picking is the laid-out box**, ascent to last descent, through the world
  matrix — a click between letters is a click on the label (Unity, Godot).
- Colour alpha is drawn since stage 34, when the vertex became RGBA.

### Screen-space UI is a `UiRect`, drawn in a second pass in pixels

Stage 26b. Display-only — a HUD; input, buttons and focus are later.

- **`UiRect` is Godot's anchors + offsets** (Unity's `RectTransform` without
  the pivot): `anchor_min`/`anchor_max` are fractions of the parent rect,
  `offset_min`/`offset_max` points added to the anchored corners. Equal
  anchors pin a fixed-size box; spread anchors stretch it. `pinned(anchor,
  offset, size)` and `stretched(margin)` are the two shapes everything is
  authored with. Crossing offsets collapse to zero size rather than mirror.
- **Points, y down, origin top-left.** Every UI toolkit authors that way, and
  the world's y-up would make "16 points below the top" negative. Points are
  physical pixels / window scale factor, so a HUD keeps its size on a dense
  display; in the editor that is egui's points, which is what makes the
  viewport pick line up with the draw.
- **Parent = the nearest ancestor with a `UiRect`, else the screen.** Through
  the existing `Parent` link — no second hierarchy. `UiLayout::from_world`
  resolves every rect once per frame (memoised, cycle-safe), so a resize is
  just the next frame.
- **What draws:** an entity with a `UiRect` is screen-only — excluded from the
  world batch and the world pick, its `Transform` ignored. Its `Sprite` fills
  the rect (frame, region, flips kept); its `Text` is laid out in it, first
  baseline one ascent below the top, aligned to the left edge / middle / right
  edge. Both on one entity: sprite under text. Order is `(sort_order, UI
  depth, entity index)`, so a child draws over its panel by default.
- **UI text is rasterized at its on-screen size** (`ui_px` = size × scale,
  `pixels_per_em` ignored) and its origin snapped to a whole pixel, so glyph
  texels map 1:1. `text::prepare` takes the scale for exactly this.
- **Render:** `fanalor_render::screen_projection(w, h)` — not a `Camera2D`,
  whose zoom floor cannot reach pixel units — in a second `CameraBinding`
  (`sharing_layout`, its own buffer: two `write_buffer`s to one buffer before
  a submit keep only the last). `draw_mesh_batches_over` loads instead of
  clearing. `Renderer::render_mesh` / `render_scene` take a `Layer` drawn after
  the world in the same encoder. Pinned by `fanalor-scene/tests/headless_ui.rs`.
- The editor draws the HUD over its viewport (what a build shows) and picks it
  before the world.

### Input actions are a map file, evaluated into `Input` once per frame

Stage 27a. Godot's `InputMap` (named actions, each a list of bindings) with
Unity's rule that edges belong to the action, not the key.

- **`ActionMap`** in `fanalor-core` (it names `winit` types, which only core
  may): `BTreeMap<String, Action { bindings: Vec<Binding> }>`, `Binding =
  Key(KeyCode) | Mouse(MouseButton)` — physical keys, so WASD survives AZERTY.
  RON with a `version`; a `BTreeMap` so a saved map diffs by the line that
  changed. `winit`'s `serde` feature is on for this.
- **Where it comes from:** `assets/default.input.ron` by convention, or
  `App::with_input_map(path)`, or `App::with_actions(map)` from code. No file
  is normal (debug line); a named-but-missing or broken one warns and the game
  runs with no actions. `*.input.ron` is its own kind: not a scene, listed in
  the browser, not draggable. Hot reloaded; a reload replaces runtime
  rebinds, because the file is what the developer is editing.
- **Evaluation:** `Input::update_actions(&map)` at the top of
  `App::advance`, once per frame, so the per-frame and fixed ticks see the
  same actions. Held = any binding down; pressed = not held last frame and
  (held now or a binding went down); released = held last frame and not now,
  or a sub-frame tap. Two keys on one action are one press. An unknown action
  name reads as never-held and warns once (a typo is a missing texture).
  `action_axis(neg, pos)` and `ActionState::strength` (0/1 now) are the
  digital face of what 27b's sticks will feed.
- **Rebinding** is `tick.actions: &mut ActionMap` plus
  `Input::pressed_binding()` (keys before buttons, lowest first —
  deterministic), into `ActionMap::rebind(action, slot, binding)`, which also
  takes the control off every other action. Seen from the next frame.
  `ActionMap::save(path)` writes atomically; where a player's settings live is
  the game's call until a build manifest (stage 29) names a game.
- **One player.** Every device drives the one map. Players/actors are a later
  stage and can be added beside this API rather than through it.
- Raw reads (`is_key_down`, …) stay: an editor shortcut is a key.

### Gamepads are bindings, merged across pads, analog through a dead zone

Stage 27b. `gilrs` 0.11 in `fanalor-core` only, in one file
(`app/gamepads.rs`) that turns its events into `Input`'s mutators —
`on_pad_button`, `on_pad_button_value`, `on_pad_axis`,
`on_pad_disconnected` — so everything else is tested without a pad.

- **Bindings** `Pad(PadButton)` and `PadAxis(PadAxis, Direction)`, in our own
  enums by position (`South` = A / Cross). Not `gilrs`'s: its `LeftTrigger`
  is the bumper and `LeftTrigger2` the trigger, and the file format should not
  follow a backend. Stick Y is positive **up**, as `gilrs` reports it and as
  the world runs. `C`, `Z`, the `Z` axes and the D-pad axes are dropped —
  standard pads report triggers and the D-pad as buttons.
- **One player, any pad.** State is kept per pad (so one pad letting go of a
  button another holds is not a release, and a disconnect drops only that
  pad) and read merged: a button is down if any pad holds it, an axis is the
  pad pushing furthest.
- **Analog.** Every binding has a value `0..1` (keys 0/1, triggers their
  travel, a stick direction how far it is pushed). An action's raw value is
  its bindings' max; it is held above the action's `deadzone` (per action in
  the file, default 0.25, clamped to `0..=0.95`), and `strength` is the travel
  past the dead zone rescaled to `0..1`, so `action_axis` is analog and a walk
  does not jump from nothing to a quarter.
- **Rebinding** sees pads: `pressed_binding` reports pad buttons after keys
  and mouse, then a stick direction crossing 0.5 this frame (resting drift
  never rebinds). As a raw binding a stick direction is "down" past 0.5.
- **Focus.** `gilrs` is not tied to the window, so pad events are ignored
  while it is unfocused and held pad controls are released on focus loss, as
  keys are.
- **Polled** at the top of `App::update`, before the frame's actions are
  derived. `Gilrs::new` failing is logged; the game runs without pads.

### The broad phase is sweep-and-prune, and settled islands sleep

Stage 28, measured before and after with `cargo run --release -p
fanalor-physics2d --example stress` (10 simulated seconds, this machine):

| Scene | Before (O(n²)) | Sweep-and-prune | + sleeping |
| --- | --- | --- | --- |
| level: 2 000 static tiles, 150 crates | 12.3 ms/step | 1.2–1.5 | 1.0–1.2 |
| pyramid: 210 boxes, settled | 1.5–1.7 | 1.0–1.1 | **0.40** (all asleep) |

- **Sweep-and-prune on x** replaces the n² loop behind the same
  `candidate_pairs` signature (`sweep` also returns the bounds-test count,
  which the tests pin — a timing is not a test). Pairs with no dynamic side
  are dropped unless one is a sensor: tile against tile, wall against
  kinematic platform. That also removes static–static contacts from
  `PhysicsWorld::contacts`, which Box2D never makes either. Pairs come out
  sorted by entity index, so the solve order no longer depends on storage
  order.
- **Sleeping is Box2D's island rule.** A dynamic body below
  `SleepParams::{linear,angular}_tolerance` accumulates rest; an island
  (dynamic bodies joined by solid contacts — static and kinematic bodies join
  nothing) sleeps when its least-rested member has rested `time_to_sleep`. A
  moving kinematic body *drives* what it touches, which never sleeps.
- **Defaults: 0.1 u/s, 5°/s, 0.5 s.** Twice Box2D v3's linear tolerance: this
  solver leaves a settled 20-row pyramid at ~6 cm/s of jitter, which never
  sleeps at 5. 0.1 u/s is Unity's default (its 0.005 kinetic-energy-per-mass
  threshold). Crates on the *seam* between two per-tile floor boxes jitter
  above it and stay awake — the ghost-collision limit; real tilemaps merge
  their boxes (25b), so the stress floor is the pessimistic case.
- **Waking**, before the collide, from the body's own state: a velocity
  written by the game, a transform moved from outside, a type change,
  `can_sleep` turned off, or a *partner* (anything it rested against) gone,
  stripped of its collider, or moved. Partner state rather than "is the
  contact still reported": edge-to-edge boxes flicker in and out of contact,
  and waking on that kept a whole level awake. After the collide, a sleeping
  body touching an awake dynamic body or a moving kinematic one wakes, and
  its sleeping neighbours with it (a flood fill, built only when there is a
  seed — the usual settled step builds nothing).
- **What sleeping skips:** integration and the solve (sleeping bodies are
  `freeze`d in `SolverBodies`), and the narrow phase — a pair with nothing
  awake reuses the contact it rested with, as Box2D keeps sleeping contacts.
  Its impulses are carried over (`ImpulseCache::keep`) so a woken stack does
  not jolt. `contacts()` and the events still include sleeping pairs: a
  resting character is still standing on the floor, and falling asleep is not
  an `Ended`.
- **State lives in `PhysicsWorld`**, not on the component — a scene file
  does not say a crate is asleep. `RigidBody::can_sleep` (serde default
  `true`) is the one authored switch; `PhysicsWorld::{is_asleep, wake,
  asleep_count}` and `SolverParams::sleep` (`enabled: false` restores
  always-awake) are the code-side ones. `reset` wakes everything.
- **Measured, then fixed:** the first version spent ~650 µs per settled step
  in bookkeeping against 3 µs of solve. SipHash on entity keys and island
  building every step were most of it; `physics::hash::FastMap` (FxHash's
  mix, in-house) and seed-only flood fills took it out.

### A build is a manifest, and `cargo xtask dist` packages it

Stage 29. The project settings file stages 19 and 21 turned down, admitted
now because it describes *a build*, not an editor (Godot's export preset,
Unity's build settings).

- **`build.ron`** — `version`, `name`, `scene` (an `AssetPath`, relative to
  the asset root), `window`, `assets` (relative to the manifest, never
  absolute, so a build folder can move). Parsed in `fanalor_player::manifest`,
  the player's one library module, because the player and `xtask` both read
  it: one parser, not two. Checked before use: version, a name that survives
  as a file name, a scene that cannot climb out of the root, a window with a
  size.
- **The player** runs the manifest beside its executable when started with
  no scene — a double-click runs the game. `--manifest FILE` names another;
  a scene on the command line without it is a plain run as before. The
  command line wins field by field.
- **`cargo xtask dist`** (`crates/xtask`, the slot ARCHITECTURE held; alias in
  `.cargo/config.toml`) builds the player in release with `windowed`, copies
  it as `<name>.exe`, copies the asset tree loose (no hidden files, no
  `*.tmp`; no pruning — that needs a dependency graph), and writes the
  shipped manifest with `assets: "assets"` into `dist/<name>/`. A bad manifest
  or missing start scene fails *before* the three-minute release build. The
  output folder is only emptied if it is empty or holds a `build.ron` — a
  mistyped `--out` cannot delete someone's documents.
- **`windowed`** (a player feature only `dist` turns on): no console window
  on Windows, and the log goes to `log.txt` beside the executable, so a build
  that fails on a double-click says why somewhere findable. `cargo run -p
  fanalor-player` is unchanged.
- **Scene-only games**, until stage 36 added `game:` for a game's own
  binary. Windows first; Linux and macOS take the same task with no suffix and
  are untested.

### A tick changes scene by asking, and the loop does it at the end of the frame

Stage 30. Unity's `SceneManager.LoadScene` (single and additive) and Godot's
`change_scene_to_file`, as three `Tick` calls: `load_scene(path)` replaces,
`add_scene(path) -> SceneLoad` loads beside, `unload_scene(load)` takes an
additive load away again.

- **Deferred** to the end of `App::advance`, after the ticks, the steps and
  their spawns — Godot defers the same way. Nothing a tick holds is despawned
  under it, and the new scene's first frame is a whole frame. Several
  requests in one frame apply in order.
- **A scene file is read as a prefab is**, through the prefab store, so
  hot reload, caching and fresh ids come for free. `prefab::spawn_scene` is
  `spawn` without placement and without stamping a `PrefabInstance` on the
  roots: a level is not an instance of itself, and the coin prefabs placed in
  it keep their own links.
- **Replace spawns first and despawns after**, so a file that will not load —
  or whose components will not read — leaves the old scene standing, logged.
  What goes is every root, by `World::entities()` (new: a component query
  would miss what a game made in code), except those marked `Persistent` —
  Unity's `DontDestroyOnLoad`, and like it a property of roots: a persistent
  child of a doomed root goes with it. Physics contacts, sleep and pending
  events are reset, since they name a world that is gone.
- **Additive loads are tracked by handle**: the entities each brought, so an
  unload despawns exactly those still alive. A scene change sweeps every
  additive load and its handle; unloading a swept handle does nothing.
- The platformer's flag loads `scenes/platformer-2.ron` with the walker,
  camera and HUD carried over.

### A save is the game's own type in a named slot, in a per-user folder

Stage 31. Unreal's `SaveGameToSlot` shape rather than a world snapshot: a
world holds what the *level* is, and is mostly rebuilt from its scene file;
what a save needs is what the *player* did, which only the game knows. So the
game hands `Saves::save(slot, &T)` any `Serialize` type and reads it back
with `load::<T>(slot) -> Result<Option<T>>`; the engine owns where, how and
whether to trust it.

- **Where**: `%APPDATA%/<game>/saves` (Windows), `~/Library/Application
  Support/<game>/saves` (macOS), `$XDG_DATA_HOME` or `~/.local/share` (other
  Unixes) — Godot's `user://`, resolved from the environment rather than a
  dependency. `FANALOR_SAVE_DIR` overrides everything; relative environment
  paths are ignored, as XDG requires. `<game>` is `App::with_game_name`, the
  window title by default, and the build manifest's name in the player —
  sanitised by the one `saves::dir::safe_file_name` the manifest also uses, so
  a build and its saves agree on what the game is called.
  `App::with_save_dir` is the portable/test escape.
- **Slots** are `<slot>.save.ron`, named `[A-Za-z0-9_-]{1,64}` — which is
  what keeps a slot inside the folder: no separators, no dots, no drive
  letters. `slots()` lists only files that are valid slots.
- **Writes are atomic** (temporary file, then rename). **Reads are bounded**
  (16 MiB, checked before reading): a save is a file the player can edit or a
  full disk can corrupt. A file that will not parse as `T` is an error, not
  `None` — an old-version save is something to tell the player about, not to
  start over from silently. Versioning the type is the game's (a field in
  `T`), since only it knows what changed.
- **Synchronous**, from `tick.saves`: a save is small and a checkpoint wants
  it on disk before anything else can go wrong. The player's other files
  (rebound controls, options) live beside the slots — stage 88.
- The platformer saves its coin count and the walker's position on F5 and
  restores them on F9.

### Parallax is a draw-time displacement, seen from the drawing camera

Stage 32. `Parallax { factor: Vec2 }` on an entity draws it and everything
under it as if the camera had moved only `factor` of how far it did — Godot's
`Parallax2D::scroll_scale`, per axis. `1` is the world, `0` is pinned to the
camera, `0.3` is far hills.

- **In `WorldTransforms::seen_from(world, camera)`**, not in each drawable:
  the composed matrices of a layer are displaced by `camera × (1 − factor)`,
  so sprites, tilemap layers and texts all get it at once, and a world with
  no `Parallax` pays one empty query. The nearest `Parallax` at or above an
  entity applies; they do not multiply.
- **The camera travels in `Sheets`** (`seen_from`), which both the batch and
  every pick already take — the reason `Sheets` is one parameter is that the
  draw and the click must ask the same question. The draw path passes the
  renderer's camera; the editor's pick passes the viewport's. The origin, the
  default, draws every layer where its transform says, so every caller that
  does not care is unchanged.
- **Physics does not see it.** A parallax layer is decoration; a collider
  under one stays at its transform. The gizmo edits the transform, so in the
  editor a dragged layer moves by its own offset from where it is drawn —
  acceptable for decoration, worth revisiting if layers get interactive.
- **Repeating** (stage 37): `Parallax::repeat: Option<Vec2>`, Godot's
  `repeat_size`. Each drawable under the layer is drawn again every period,
  at the offsets that cover the view plus one period of margin either side —
  computed per drawable from its own position, so a layer of several hills
  tiles as one. Per axis (`0` does not repeat on it), capped at
  `MAX_REPEATS` (64) per axis so a tiny period cannot flood the batch, and a
  single copy with no view (picks, tests). The batch asks once whether any
  layer repeats, so a world without one draws exactly as before. Picking sees
  the original only: the copies are the same decoration again. The
  platformer's hills repeat every 30 units, so the range never ends.
- **Under a turned camera** (stage 124) the displacement stays a
  translation; the view's turn applies after it, so every layer turns with
  the world about the camera's centre, and repeats cover the turned view's
  box.

### The batch draws what the camera sees, chunk by chunk for tilemaps

Stage 33, measured with `cargo run --release -p fanalor-scene --example
batch_stress` (a 512 × 64 tilemap and 5 000 sprites, a ~21 × 12 view):

| | Before | Culled | + fast hashing |
| --- | --- | --- | --- |
| batch build | 8.06 ms, 37 768 quads | 2.92 ms, 209 quads | **1.82 ms**, 209 quads |
| of which composing transforms | — | 1.86 ms | 0.82 ms |

- **`Sheets::visible_in(min, max)`** carries the world rectangle the camera
  sees; the draw path sets it from the camera it draws with
  (`Sheets::through(&view)`: `Camera2D::visible_bounds`, the box around
  the turned rect since stage 124). `None`, the default, culls nothing — picks,
  tests and the screen-space UI batch (whose quads are in pixels, not world
  units) are unaffected.
- **Per quad**, in `SpriteBatch::push_quad`, on the corners as drawn: one
  test covers sprites, tiles and glyphs, rotated, scaled, parented or
  parallax-displaced. Edges touching count as seen; a non-finite box is kept
  rather than guessed away.
- **Per chunk** for tilemaps: a 16 × 16 chunk whose transformed bounds are
  out of view is skipped without visiting its cells, which is what makes a
  level's size stop mattering.
- **`fanalor_ecs::hash::FastMap`** — the FxHash mix from stage 28, moved down
  to the ECS so the scene can use it — now keys `WorldTransforms`. SipHash
  over every entity's matrix was most of what was left.
- **Next, if a profile asks:** the 5 000 sprites are still sorted and their
  quads computed before the cull; a spatial index for sprites. (The
  per-chunk tilemap mesh cache landed in 44.)

### Colour alpha reaches the blend, and particles are quads in the batch

Stage 34, in two parts.

**The vertex is RGBA.** It had been RGB since stage 7, and the shader took
alpha from the texture alone, so `Sprite.color[3]` and `Text.color[3]` were
documented as "not drawn". `Vertex::color` is now `[f32; 4]`
(`Float32x4`, stride 32 bytes) and the fragment is `texture * colour`.
Existing scenes all author alpha `1.0`, so nothing on disk changes look;
a translucent sprite now draws translucent. Pinned by
`fanalor-render/tests/headless_alpha.rs` (half-alpha red over black blends
half-way).

**`ParticleEmitter`** — CPU, 2D, drawn by the sprite pipeline (Godot's
`CPUParticles2D` subset a 2D game reaches for first):

- Rate per second (the fractional share carried frame to frame), `burst(n)`,
  `max_particles` (capped at 10 000), lifetime / speed ranges, direction and
  spread in the emitter's space, acceleration, size and colour from start to
  end — fading to alpha 0 is how a particle disappears.
- `world_space` (default): particles keep the world position they were born
  at; otherwise they ride the emitter's matrix.
- `one_shot`: once not emitting, owing no burst and empty, the loop despawns
  the entity — Unity's "Stop Action: Destroy", so per-event emitters (the
  platformer's coin sparks) clean up after themselves.
- Live particles are `#[serde(skip)]` state: a scene says what an emitter is,
  not which sparks were in the air. The state field is public with an opaque
  type only so `ParticleEmitter { rate: 5.0, ..Default::default() }` works
  outside the crate.
- An in-house xorshift64* seeded per entity: deterministic, testable, no
  `rand`. A frame longer than 0.1 s is simulated as 0.1 s, so a stall does not
  fire a second's worth of particles in one place; non-finite numbers emit
  nothing.
- Advanced in `App::advance` after animation, gated on the simulation switch
  like it; sorted with sprites by the emitter's `sort_order` and culled per
  quad like everything else. Inspector section and *Scene ▸ Spawn particles*.

### Buttons take the pointer and the focus, and the tick reads the clicks

Stage 35 — the interaction 26b left out. Godot's `Button` and its default
geometric focus neighbours, on this engine's pieces.

- **`UiButton`** on a `UiRect` element: colours for normal, hovered (or
  focused), pressed and disabled, written into the entity's `Sprite` each
  frame. The label is a `Text` child; a hit on it reaches the nearest
  `UiButton` above it, as Godot's default `mouse_filter` passes a click on.
- **The logic is a pure function** in `fanalor-scene` —
  `UiButtons::update(world, layout, Pointer, Navigation)` (since stage 80
  `UiControls`) — so every rule is
  tested without a window. A click is a press and a release over the same
  button; releasing elsewhere cancels it; a press focuses. Clicks last one
  frame. Disabled and despawned buttons drop out of hover, press and focus.
- **Navigation:** `ui_up/down/left/right` move the focus to the nearest
  usable button ahead (distance plus twice the sideways drift); with no focus
  yet, the top-left-most. `ui_accept` presses the focused one. In
  `default.input.ron`: arrows and D-pad, accept on Enter, keypad Enter and
  pad South — not Space, which a game is likely to want for itself. A map
  without the actions navigates nothing, and does not warn about them.
- **The loop** updates the state after the frame's actions and before the
  tick, from the cursor in points (physical ÷ scale factor) and the left
  button's edges, laid out on the window in points — so `tick.ui.clicked(e)`
  is this frame's. `tick.ui.focus(e)` moves the focus. Only in a window with
  no editor around it: in the editor the HUD is being authored, and clicking
  it selects rather than presses.
- Inspector section, *Scene ▸ Spawn HUD button* (button and label in one undo
  entry), and a "Save" button on the platformer's HUD.

### A build can ship a game's own binary instead of the player

Stage 36 — the limit stage 29 named. `build.ron` gains
`game: Some((package, bin | example))`, and `scene` becomes optional: a game
with code builds its own start.

- **`cargo xtask dist`** builds that target in release (`--package p
  --example e`, or `--bin b`, or the package's own binary) and ships it as
  `<name>.exe`, from `target/release[/examples]`. A scene build still ships
  the player with `windowed`. Cargo names in the manifest are checked as
  `[A-Za-z0-9_-]` so a typo cannot become part of a command line; naming both
  `bin` and `example`, or neither scene nor game, is refused before the build.
- **The format stays compatible**: the manifest is read and written with RON's
  `IMPLICIT_SOME`, so `scene: "a.ron"` is still how a scene is written and an
  absent field is `None`.
- **The player refuses a game build** (no scene, a game binary) with a message
  saying to run the game instead.
- **`fanalor_core::logging::init(to_file)`** is the player's terminal-or-
  `log.txt` logger, moved where every game can call it; the player and the
  platformer both use it. A game opts out of the console itself, with
  `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem =
  "windows")]` — a crate attribute, so it cannot come from the engine. The
  platformer does, and `platformer.build.ron` packages it: verified as a GUI
  (subsystem 2) executable, with the debug build still a console one.

### Animated tiles are keyed by the frame they replace

Stage 38. Tiled's and Godot's model: `Tilemap::animations` maps a frame to a
`TileAnimation { frames, frame_time }`, and every cell naming that frame
shows the animation instead. The cells are untouched, so a level already
painted animates by adding one entry; a layer saved before has no field and
reads as none (`skip_serializing_if` keeps it out of files that do not use it).

- **The clock rides in `Sheets::at_time`**, beside the camera and the view,
  so the mesh samples `Tilemap::shown_frame(frame, time)`. The draw path
  passes `App::elapsed` — seconds since the loop started, accumulated every
  frame whether or not the world simulates, so water moves in the editor
  too, as Godot's does. Wrapped at a day before the `f32` cast, which keeps
  millisecond precision however long the game runs.
- An animation with no frames, or a frame time that is not a positive number,
  draws the cell's own frame; a frame index past the atlas draws the
  placeholder, as any missing frame does.
- Per layer rather than in the atlas file: two layers sharing a sheet may
  animate it differently, and the atlas stays a pure slicing. The inspector
  edits base frame, frames (`4, 5, 6`) and seconds per frame.

### Auto-tiling is a 16-frame terrain per layer, re-picked around each edit

Stage 39. Godot's "Match Sides" terrain mode, the 16-tile set every 2D
tool knows: `Tilemap::terrains` is a list of `Terrain { name, frames: [u32;
16] }`, where `frames[mask]` is the frame for a cell whose same-terrain
neighbours are the sides in `mask` (N = 1, E = 2, S = 4, W = 8; cell `y`
grows up, as the layer does).

- **Membership is read from the frame**, not stored: a cell belongs to the
  first terrain whose frames include its tile's. The cell format does not
  change, a level painted by hand keeps working, and a terrain can be added to
  a layer already painted with its frames. The cost: a frame used both inside
  a terrain and on its own is read as the terrain's.
- **`Tilemap::paint_terrain(cell, Some(t) | None)`** paints or empties the
  cell and re-picks it and its four neighbours — every cell whose
  neighbourhood could have changed. Flips are kept; a terrain says which
  frame, not which way round. Two terrains never join. An index the layer
  does not have writes nothing.
- **Editor**: the inspector lists a layer's terrains — name, the sixteen
  frames in a 4 × 4 grid with each one's sides as a tooltip, *paint* to make
  it the brush — and the brush, rectangle and eraser then paint by terrain
  (`stroke::line_terrain`, `fill_terrain`, under the same fill limit). The
  choice is editor state, ignored on a layer that lacks that index.
- **The 47-tile blob** (stage 40): `Terrain::blob`, exactly 47 frames, makes
  a terrain read the diagonals too (NE = 16, SE = 32, SW = 64, NW = 128). A
  corner counts only when both sides that form it join — the standard
  reduction, which leaves 47 of the 256 masks; the frames are in ascending
  order of the reduced mask (`blob_masks`, computed once), and a test pins
  the count. Painting re-picks the 3 × 3 around a cell, since a diagonal
  neighbour's shape can change. An empty or wrong-length `blob` keeps the
  sixteen-frame sides mode, so stage 39 terrains read and behave as before.
  The inspector switches a terrain to 47 tiles and labels each frame with its
  sides and corners.

### Sorting layers are named bands above `sort_order`

Stage 41. Unity's sorting layers: an ordered list of names, back to front
(`Background`, `Default`, `Foreground` unless `App::with_sorting_layers`
says otherwise), and a `sorting_layer: String` on `Sprite`, `Tilemap`,
`Text` and `ParticleEmitter`. The draw key is `(layer rank, sort_order,
entity index)` — `draw_key` takes the rank now — so `sort_order` orders a
drawable only among its own layer, and moving a whole band forward is one
edit to the list rather than to every sprite in it.

- **Compatible on disk:** the field defaults to `Default` and is not written
  when it is, so every scene already saved reads and draws as before.
- **One answer for draw and pick:** the list rides in `Sheets::with_layers`
  (the draw path and `UiFrame::sheets` both pass the App's), and
  `Sheets::rank` falls back to the default list when none is given, as tests
  and headless callers do. An unknown name sorts as `Default` and is warned
  about once. `Default` is always in the list: everything naming no layer is
  on it.
- **Project-wide, in a file** (stage 42): `assets/default.layers.ron`
  (`(version: 1, layers: [...])`), by convention as the input map is, read at
  startup by the editor and the game alike so the inspector offers the layers
  the game sorts by; hot reloaded. `App::with_sorting_layers` in code wins
  over it, as `with_actions` does. A broken file keeps the layers in use.
  `*.layers.ron` is its own asset kind — out of the scene list, shown as
  "LAYERS" in the browser.
- **The watcher now passes project files** (`*.input.ron`, `*.layers.ron`).
  It filtered by asset kind, and since `is_scene` excludes input maps, a
  running game never saw `default.input.ron` change — 27a's hot reload worked
  at the `App` level but no event ever reached it. Pinned by
  `tests/watch.rs::project_files_arrive_too`.
- The screen-space UI keeps its own order (`sort_order`, depth, index): it is
  drawn in its own pass, above the world, whatever the world's layers.

### Post-processing is one graded pass between the world and the HUD

Stage 43. The smallest render graph that pays its way: the world is drawn
into an offscreen target, `PostPass` grades it into the frame, and what
must not be graded — the HUD, the editor overlay — is drawn after it.

- **`PostSettings`** (render) / **`PostProcess`** (scene, on `Camera`):
  exposure, contrast around linear middle grey, saturation, tint, vignette —
  Godot's `Environment` adjustments and Unity's grading volume, cut to what a
  2D game reaches for. Neutral is the identity, and not written to a scene.
  The active camera's grade is used, in the game and in the editor preview.
- **Colour space:** the pass samples the source's sRGB view, so it reads
  linear; it grades in linear and writes an sRGB target, which encodes. One
  conversion each way, never two — pinned by `headless_post.rs`, where a
  neutral grade of 0.5 linear reads back 188, not the darker double-encoded
  value.
- **Paths:** the window path draws into a renderer-owned target the size of
  the surface and grades into the swapchain; the editor draws into
  `scene_target`, grades into `post_target`, and the viewport panel shows
  `post_target` with the line overlay on it. A full-screen triangle from the
  vertex index, no vertex buffer; nonsense settings are clamped to safe ones.
- **Not yet:** effects that need more than one pass (bloom, blur) — the
  point at which a real graph of passes and transient targets earns itself.
  (The graph and bloom landed in stage 47, below.)

### Tilemap chunks are cached between frames, and so is the batch

Stage 44, measured first with `batch_stress`: a 32 768-tile layer wholly in
view cost 3.6 ms a frame to rebuild, every tile's frame resolved through its
atlas again. Now 0.26 ms.

- **`TileMeshCache`** (scene, owned by the app's draw path), keyed by layer
  entity, parallax copy and chunk — Godot's per-quadrant canvas items at our
  storage and culling grain. Two levels: **local quads** (corners, UVs,
  texture) and **world vertices** for the last matrix and colour, so a layer
  that moves re-transforms but never re-resolves a frame.
- **Stale by stamp, not by flag**: the layer's cell `Revision`, tile size,
  sheet and atlas handles, `Atlases::generation()` (bumped by a reload under
  the same handle), the placeholder, the animation definitions, and — only
  for a chunk holding an animated tile — the frame each animation is on.
  Two consumers could not share a dirty flag; a stamp each remembers can.
- **Same batch, always**: a chunk wholly in view is copied; one straddling
  the view's edge is pushed quad by quad from its local quads, so each is
  culled as before. The tests build every frame both ways and compare — an
  edit, a move, a recolour, a resize, the clock, a new animation, an atlas
  reload, parallax copies. `SpriteBatch::from_world` stays uncached.
- **Entries a build did not draw are dropped** at its end: despawned
  layers, erased chunks, chunks scrolled away. Memory follows the screen.
- **The batch's buffers are kept too** (`SpriteBatch::rebuild`): with the
  cache in place, allocating a fresh megabyte-scale batch each frame was
  most of what was left — 2.1 ms of the 2.4.

### GPU particles: the CPU counts births, the GPU does the particles

Stage 45. `ParticleEmitter::simulation` is `Cpu` (default, the reference)
or `Gpu` — Godot's `CPUParticles2D` / `GPUParticles2D` pair as one switch on
one component, with the same parameters and look.

- **Split**: the CPU keeps rate, bursts and "births wait for room" — one
  piece of code for both — and a `GpuPlan` per emitter: a ring cursor and a
  ledger of births not yet known dead (by the *longest* lifetime plus a
  0.1 s margin, since the GPU ages newborns a frame late), so a live
  particle's slot is never handed out again. The GPU (`particles_sim.wgsl`,
  one invocation per slot) picks each newborn's angle, speed and lifetime
  from a PCG hash of slot and step, and integrates the rest — velocity then
  position, the CPU's order. Steps between two drawn frames merge into one
  dispatch, because a uniform written through the queue lands once per
  submission.
- **Drawing**: instanced, six vertices per slot, no vertex buffer — the
  vertex shader reads the ring as a read-only storage buffer; a dead slot
  collapses to a point. The batch records a `GpuEmitterDraw` where the
  emitter's sort key falls and **seals** the range before it, so
  `SceneDraw` (`Mesh` ranges and `Particles`) keeps painter's order across
  two pipelines. The HUD path is untouched (`MeshDraw`).
- **Capacity** is `max_particles`, up to `MAX_GPU_PARTICLES` (2²⁰) against
  the CPU's 10 000. `alive()` is an upper bound on the GPU.
- **Fallback**: `ParticlePipelines::supported` needs `COMPUTE_SHADERS` and
  `VERTEX_STORAGE`; without them (WebGL2, some GL) the renderer has no
  particle pipelines and `advance(.., gpu: false)` runs GPU emitters on the
  CPU. A switch either way lets the other side's particles die out.
- **Culled** (stage 50): each ledger entry also keeps where its births
  were and their *reach* — fastest speed × longest life + ½|a|·life² + half
  the widest size, scaled by the emitter for world space. The union of
  those boxes (carried by today's matrix for local space) is
  `gpu_bounds`; an emitter whose box misses the view, or whose ledger is
  empty — nothing alive — gets no draw. World-space sparks left behind a
  moving emitter keep it drawn while they could be on screen.
- **Not done**: sorting by age, collisions, sub-emitters, and repeating
  parallax copies of a GPU emitter (drawn once).
- **Verified** in `headless_particles.rs` on hardware: births and wrap,
  integration, the dead staying dead, and a particle drawn between two
  sprites in painter's order.

### A job pool of our own, and the batch's first use of it

Stage 46. `fanalor-jobs`: a fixed set of workers made with the window, and
`JobPool::scope` — `std::thread::scope`'s borrowing rule (a job may borrow
anything that outlives the call) without a thread per job. The shape of
Bevy's `ComputeTaskPool::scope` and Godot's `WorkerThreadPool` groups.

- **Safety argument**, in `scope.rs`: a job's lifetime is erased to sit in
  the queue (`Job::erase`, the crate's one `unsafe` transmute), and `scope`
  does not return — normally or unwinding, via a drop guard — until every
  job it spawned has run. A job cannot borrow a scope-local: a
  `compile_fail` doctest pins it.
- **The caller works while it waits**, so `n` workers run `n + 1` jobs and
  a job that opens its own scope cannot deadlock the pool. A panicking job
  is caught; the scope finishes the rest and resumes the first panic.
- **No work stealing, one queue.** Frame jobs are a few dozen chunks; a
  mutex-guarded deque is not where the time goes. Revisit with a profile.
- **The batch tried it and lost** (stage 48, measured, then removed): a
  pre-pass placing sprites on the pool was 5–20 % *slower* than one thread
  at 5 000, 50 000 and 200 000 sprites, with the pre-pass buffer reused.
  Placing a sprite is a few dozen nanoseconds; writing and re-reading its
  four vertices through a side buffer costs more than the work saved, and
  the ordered append is the bulk. The batch is single-threaded again. The
  pool waits for a consumer whose work per item is compute, not copying —
  asset decoding — and is wired in only once a measurement says it wins.
  `TextureSizes: Sync` stays; it costs nothing. (The physics step was
  measured too: 0.2–0.8 ms for 270–500 contacts, too little to split.)
- **Its consumer: decoding textures** (stage 49). `Textures::preload` reads
  and inflates PNGs across the pool (`decode_png` needs no device) and
  uploads them on the caller in the paths' order, so handles are the ones
  loading in a loop would give — pinned, with broken and duplicate paths.
  `resolve_world_textures` (Open, undo, start) preloads every texture the
  scene names first, on a pool made for the occasion and joined after, so
  no thread idles between scenes. `decode_stress`: 48 noisy 512² sheets,
  58 ms → 32 ms on 12 threads — the uploads, serial, are the rest.
- **What did win, both by profiling first:** the sort recomputed each
  key's sorting-layer rank (a name lookup) on every comparison — keyed
  once per entity, the 5 000-sprite level went 4.1 ms → 1.8 ms (stage 46);
  and `WorldTransforms` copied locals and parents into hash maps before
  composing — read straight from the sparse sets into a dense array
  indexed by `Entity::index` (generation-checked), composing went
  0.94 ms → 0.20 ms and the level 1.8 ms → **0.85 ms** (stage 48).

### The frame's post chain is a render graph; bloom is its first chain

Stage 47. `graph::RenderGraph` — Bevy's render graph and Unreal's RDG cut
to a 2D frame: passes run in the order added, each naming the slots it
reads and writes; a slot is **imported** (scene target, swapchain view) or
**created** for the frame.

- **Validated** before anything is recorded: reading a slot nothing
  imported or wrote is a `GraphError`, logged, and the frame is not
  post-processed — never a half-recorded frame.
- **Culled** backwards from the imported outputs, so an effect switched off
  costs nothing however it was wired. Bloom at intensity 0 makes no level.
- **Allocated** from a `TexturePool` kept on the renderer: a created slot's
  texture returns to the pool after its last reader, so a later slot of the
  same size and format reuses it in the same frame; textures unused for
  three frames are dropped (a resize leaves old sizes behind).
- **Not yet**: automatic ordering from dependencies (insertion order is the
  order), async compute, multiple queues. A 2D frame has neither the passes
  nor the hardware queues that make those pay.

**Bloom** (`bloom::BloomPass`, `bloom.wgsl`) is Jimenez's Call of Duty
scheme, as Bevy and Unity URP use: a prefilter with Karis's quadratic soft
threshold halves the scene, 13-tap downsamples halve it level by level
(down to 8 texels, at most seven levels, `Rgba16Float`), and 3×3 tent
upsamples walk back up, each added onto the level above by an additive
blend. The post pass adds the half-size glow × intensity to the scene in
linear light before exposure and the grade. With bloom off it binds a 1×1
black texture, so the shader has one path.

`PostSettings::bloom` / `PostProcess::bloom` (scene, on the camera):
intensity (0 = off, and not written), threshold, softness, radius.
Pinned by `headless_bloom.rs` (a white square glows past its edge, the
corners stay dark, nothing under the threshold glows, off makes no
texture) and the graph's own GPU tests.

### Particles hit the scene's colliders, swept, the same on CPU and GPU

Stage 51. `ParticleEmitter::collision: Option<ParticleCollision>` (bounce,
friction, lifetime loss, layer mask) — Unity's particle Collision module in
"World" mode. **What is hit** is the scene's own `Collider`s (boxes,
circles, and the boxes generated from solid tiles), placed by their
`Transform` as the physics places them, sensors left out, filtered by the
emitter's mask against each collider's `CollisionLayers::layers`.
Particles are on no layer; nothing collides with them. Godot's
`GPUParticles2D` collides with an SDF baked from occluders instead — a
second set of shapes to author, which would drift from the colliders.

- **Swept, not overlapped.** Each step's path, in the world, is tested
  against every shape (slab test in the box's own frame; ray–circle). The
  earliest hit puts the particle `SKIN` (1e-3) outside, reflects the
  velocity's normal part × bounce and cuts the tangential part by friction;
  the rest of the step's motion is dropped. A fast spark does not tunnel a
  thin wall. A particle that *starts* a step inside a shape dies — born in a
  wall, or caught by a moving one — rather than being pushed an unbounded
  distance out.
- **One algorithm, twice.** `particles::collide` (CPU) and `collide` in
  `particles_sim.wgsl` are line-for-line twins; the GPU tests
  (`headless_particle_collisions.rs`) use the CPU tests' numbers.
- **Local-space emitters** collide where they are in the world: the step
  carries `to_world` (and the uniform its inverse); a matrix scaled to
  nothing tests no shape.
- **Gathered once per advance**, only when some emitter collides, then
  picked per emitter by box: for the CPU, the box of this step's paths; for
  the GPU, `GpuPlan::bounds` — the GPU tests every particle against every
  shape it is handed, so it is handed only what it can reach. The ring's
  collider buffer grows by doubling and is kept when the list shrinks.
- **Culling stays conservative**: bounce and friction are clamped to
  `0..=1`, so a hit never speeds a particle up and its path is no longer
  than the free flight the reach bound measures.

### 2D lights are a light map in the render graph, multiplied into the scene

Stage 52. `PointLight2D` (colour, intensity, radius, falloff; scaled with
its entity) and `Camera::ambient: Option<[f32; 3]>`. Godot's
`CanvasModulate` + `PointLight2D` and Unity URP's global + point
`Light2D`. **Lit is opt-in per camera**: with no ambient the frame is
unlit and no lighting pass is added to the graph, so a scene that never
asked for lighting does not go dark when someone drops a light into it.

- `light::gather` (scene) reads the active camera's ambient and the lights
  whose radius reaches the view; core sets `Renderer::lighting` before each
  frame, editor and game alike (the editor previews it, as it previews the
  grade).
- `lights::LightPass` (render) adds two graph passes: a frame-sized
  `Rgba16Float` light map cleared to the ambient, each light an instanced
  quad through the world camera, added (`pow(1 − d/r, falloff)`); then
  `scene × light`, pixel for pixel by `textureLoad`, into a lit
  `Rgba16Float` frame. Bloom and the grade read the lit frame, so a light
  past one pushes what it lights into the bloom. The HUD is drawn after and
  is never lit.
- Instance data is a vertex buffer, not storage: lights work on adapters
  without vertex-stage storage (WebGL2), unlike GPU particles.
- Shadows landed in stage 53, spot lights in 56, normal maps in 57,
  light layers in 58 and culling by the cone in 60a, below.

Pinned by `headless_lights.rs` (ambient alone far away, lit past white at
the lamp, fading between, nothing outside the radius; unlit makes no
texture) and `light::tests` (unlit without ambient, view culling, parent
and scale).

### 2D shadows are a polar distance map per light, nearest edge by `Min`

Stage 53. `ShadowCaster2D` (scene) blocks every `PointLight2D` whose
`shadows: Option<LightShadows>` (strength, softness) is set — Unity's
`ShadowCaster2D` + per-light shadow strength, Godot's `LightOccluder2D` +
`shadow_enabled`. Off by default on both sides, and not written.

- **The shape is the collider by default** (`CasterShape::Collider`): the
  entity's `Collider`, placed by its own `Transform` as the physics places
  it (a circle cut into 32 sides), or on a solid tilemap layer its
  generated boxes. A wall shadows where it blocks and the two cannot drift
  — the reason stage 51 rejected a second shape set for particles. A
  `Polygon { points, closed }` in the entity's space, carried by its
  composed matrix like a sprite, is there for the shape that should shadow
  differently; it is edited in the viewport (stage 55, below), and the
  viewport draws the selected caster's outline.
- **Which edges cast** (`lights::occluder`): an open line, every edge,
  both sides; a closed outline, only the edges facing *away* from the light
  unless `self_shadow`, so the shadow starts at its far side and its lit
  face stays lit — Unity's "Self Shadows" and Godot's cull mode as one
  switch. Winding is read from the signed area, so a mirrored transform
  does not flip it; a flat or two-point outline casts as a line.
- **The map** (`lights::shadows`) is Godot's 2D shadow atlas: one
  `R16Float` texture, four rows per shadowed light (right, up, left, down),
  a texel a direction through a 90° perspective projection centred on the
  light, holding the nearest occluder's distance over the radius. Each
  casting edge is an instance drawn as a quad filling the light's row in
  each quarter; the clipper keeps it to the quarter (`|x| ≤ w`) and in
  front of the light (`z ≤ w`, a near plane at 1e-4 radii), perspective
  interpolation finds where each direction hits the edge, and a `Min` blend
  keeps the nearest — **no depth buffer**, which the engine does not have.
  Half floats, because `Min` on `R32Float` needs `FLOAT32_BLENDABLE`.
- **The lookup** is in the accumulate pass: the pixel's quarter and
  direction pick a texel in its light's rows, taps across `softness`
  radians either side — each tap turned by its angle and looked up in its
  own quarter, so a penumbra crosses the seam between two rows — average a
  soft edge (thirteen taps, softness at most 0.1 rad so they stay a degree
  apart), and the light is kept by `1 − strength × shadowed`. The bias is
  1/512 of the stored distance (two half-float steps at least) plus 1e-5
  radii: relative, as the format's rounding is. Near the radius that is
  1/2048 of it, so a very large light resolves thin walls coarsely.
- **Culled per light on the CPU**: an edge casts for a light only if it
  comes within its radius; a shadowed light nothing reaches gets no row
  and is drawn unshadowed. Rows round up to a power of two so lights coming
  and going do not reallocate the texture every frame; past the device's
  texture height (a 2048-tall map holds 512 lights) the rest are drawn
  unshadowed and it is logged when it starts. Width is
  `Camera::shadow_resolution` (1024 a quarter by default, not written when
  default), clamped to the device.
- **Casters are gathered only when** a light in view casts shadows, and
  not culled by the view: an occluder outside it can throw a shadow in.
  They reuse the light gather's `WorldTransforms`.

Rejected: **shadow volumes into a stencil** (extrude each edge away from
the light, then mask the light's quad) — needs a stencil attachment per
light and one light per pass; **an SDF** of the occluders, ray-marched per
pixel (Godot 4's `GPUParticles2D` collisions, some 2D GI) — a second
representation to keep current for every edit, and soft edges are its
point, not ours yet; **a fragment loop over every edge** — needs storage
buffers in the fragment stage, which the lights deliberately avoid (they
run on WebGL2).

- Shadows from sprite alpha landed in stage 59, below.
- **Not yet**: contact-hardening penumbrae (a
  softness that grows with distance from the occluder), merging a solid
  layer's boxes into one outline (each box casts on its own; its inner
  edges shadow the tiles behind the first row, as Godot's per-tile
  occluders do). Editing a polygon's points landed in stage 55, and
  per-layer caster masks in 61a, below.

Pinned by `headless_shadows.rs` (dark behind a box and lit beside it, the
shadow widening along the near corners' lines; the box lit unless it
shadows itself; two lamps keeping their own rows; a light without shadows
ignoring the box; a weak shadow taking part of the light; a soft edge
fading over pixels a hard one does not; every quarter and the seam between
two, hard and soft), `lights::occluder` and `lights::shadows` unit tests (which edges
cast, culling, rows, overflow) and `shadow_caster` / `light` scene tests.

`assets/scenes/lights.ron` (stage 54) shows all of it: a shadowed lamp and
a shadowed spot light (since stage 56), both with a height for the studded
plaque's normal map (stage 57), an ember that casts none, pillars shadowing by their colliders, a turned
crate that shadows itself and a wire that is an open polygon with no
collider. Generated through `save` like `demo.ron`, and drawn by
`tests/lights_scene.rs` — with and without its casters — so a scene that
loads but no longer casts is caught. `cargo test -p fanalor-scene --test
lights_scene -- --ignored write_the_lights_preview` renders it to
`target/tmp/lights-preview.png` (Cargo's `CARGO_TARGET_TMPDIR`), for a
look without a window.

### A shadow shape is edited as a viewport mode, in the entity's space

Stage 55. Unity's "Edit Shape" on `ShadowCaster2D` and Godot's polygon
editor for `OccluderPolygon2D`, in the shape the tilemap paint mode already
has (`crate::shape_edit`): the inspector's **Edit shape** turns it on for
the selected caster's polygon, and while it is on the viewport's pointer
belongs to the handles — no gizmo, no click-to-select. A drag on a point
moves it; a press on an edge's midpoint inserts a point there, and a drag
goes on to move it; a right click on a point removes it, down to two for a
line and three for an outline. `Esc` (wherever the pointer is, unless a
text field has the keyboard), the button again, a transform or paint tool
from the keys or the toolbar, or a selection that is not that caster with
a polygon turns it off. An undo or redo ends a drag in progress, so the
pointer does not write over what it restored. Dropped assets and the
collider overlay keep working meanwhile.

- **Points stay in the entity's space**: the pointer goes in through the
  inverse of the composed matrix, so a scaled, turned or parented caster
  is edited where it is drawn and stored as authored. Only a matrix with
  no inverse (scaled to nothing) is refused; a tiny caster is fine.
- **Hit-tested in screen pixels** (`shape_edit::handle`), as the gizmo is,
  points before midpoints, so the targets keep their size at any zoom.
- **One drag, one undo entry**, claimed every frame it is live, as a gizmo
  drag and a paint stroke are.
- **Where a polygon starts**: `shadow_caster::starting_polygon` — the
  entity's collider outline as it casts now (a circle as 16 points), taken
  back through the inverse of the composed matrix so the shadow does not
  move (a circle stays round on a non-uniform scale, as the physics keeps
  it), else its sprite's quad. "Casts shadows" on an entity with a sprite and no collider
  adds a polygon caster from the quad; "Use own polygon" switches a
  collider-shaped caster to that start and opens the editor; "Use collider"
  goes back.
- **Not yet**: moving several points at once, snapping, numeric entry,
  editing a solid layer's caster (its boxes are generated).

Pinned by `shape_edit::handle` (hit tests, insert, remove floors) and
`shape_edit` (when the mode turns itself off) unit tests and
`shadow_caster::starting` scene tests. The pointer interaction itself is
egui glue with no harness here; not verified in a window.

### A spot light is a point light with a cone, aimed by its entity

Stage 56. `PointLight2D::cone: Option<LightCone>` (whole angle, edge
softness), Unity URP's spot `Light2D` — a point light with inner and outer
angles — rather than a second component: everything else (radius, falloff,
shadows, culling) is the point light's, and a cone of a full turn is a point
light. `None` is the default and not written.

- **Aimed by the entity**: the cone points along the entity's +x as its
  composed matrix carries it (`PointLight2D::placed`, shared by the gather
  and the editor overlay), so the rotate gizmo aims it, a parent carries
  it, and a mirroring scale flips it. No direction field to keep in step
  with the transform.
- **In the accumulate shader**: `within_cone` multiplies the point light's
  strength by `smoothstep(cos outer, cos inner, along)`; the inner
  half-angle is the outer × (1 − softness), kept strictly inside so the
  edges never meet. A point light is sent edges below any cosine, so one
  shader path serves both. Shadows need nothing: the shadow map is per
  direction already.
- A cone with no angle or no direction gives no light at all, as a light
  with no radius does; the editor outline uses the same
  `PointLight::gives_light`, so it never outlines a light that is not
  drawn.
- The editor draws the selected light's reach: a circle, or a spot light's
  arc and edges (`view::light`). The inspector's spot toggle keeps the
  tuned cone while off, as the shadows toggle does.
- A cone of a full turn or more is sent as a point light's edges; a narrow
  one keeps its inner edge at most 1, so its middle is fully lit.
- Culled by its cone since stage 60a, and given a cookie in 62, below.

Pinned by `headless_lights.rs` (lit ahead and inside the edge, ambient
behind and beside; a soft edge fading where a hard one does not), the
instance and cone unit tests, and the gather test (a quarter turn aims it
up). The sample scene's cool lamp is a spot light.

### Normal maps are a second pass over the batch, read by lights with a height

Stage 57. `Sprite::normal_map: Option<AssetPath>` (Unity's `_NormalMap`
secondary texture, Godot's `CanvasTexture` normal) and
`PointLight2D::height: Option<f32>` (Godot's `Light2D` height). Both off
by default and not written.

- **One store, a linear view.** A normal map is an ordinary texture in
  `Textures`, bound through its non-sRGB view: `Texture::raw_view` already
  existed for egui, and `Textures::raw_bind_group` keeps a second bind
  group beside every colour one (made, swapped and reloaded together).
  Sampling a normal map through the sRGB view would decode data as colour
  and bend every normal — the double-conversion trap in its other form.
- **A second pass, not a second attachment** (`normals::NormalPass`): the
  batch's mesh ranges are drawn again, in painter's order, into an
  `Rgba8Unorm` normal buffer (`n · 0.5 + 0.5`, alpha 1 where drawn).
  Ranges without a map bind a stand-in facing the screen, so they still
  cover what is under them. Coverage is an alpha test at 0.5, not a blend:
  a sprite more than half transparent leaves the normals under it, and a
  fade crosses over at once. The normal map's own alpha is ignored (height
  packed there does not flatten it). GPU particles are not drawn, so the
  pixels they cover keep the normals of what is under them. The scene pass is
  untouched, and the pass is recorded only when the frame's lighting has a
  light with a height **and** some range has a map.
- **The tangent frame comes from screen-space derivatives** of the world
  position and UV (`dpdx`/`dpdy`), so a turned, scaled or flipped sprite
  needs nothing in its vertices — `Vertex` stays as it is for every other
  pipeline. Red follows the image's +u, green its up (−v), OpenGL's
  convention. A mirrored sprite mirrors its normals.
- **The light reads it** in the accumulate pass (group 2): a light with a
  height multiplies by `max(N · L, 0)`, `L` towards a point `height` above
  it. **A pixel no normal map covers faces the screen**, `(0, 0, 1)` —
  Godot's and Unity's rule — so a mapped sprite's flat parts match a plain
  sprite beside it; a light with a height dims what is far from it, which
  is the price of the model and why the height is per light and opt-in. No
  height, no change from before.
- `SpriteRange::normal` is part of what splits a batch run. Tilemaps carry
  their layer's since stage 60b (below); text and particles carry none.
- **A normal map that will not load is drawn flat**, not as the checker's
  colours read as normals: `Textures::is_broken` marks a handle holding the
  checker (until a reload repairs it), the draw list leaves its normal map
  out, and `Sprite::set_normal_map` says so by the normal map's name. A
  height of zero or less is no height; the inspector says "ignored".
- The height is in the light's entity units, scaled with it like the
  radius.

Rejected: **a second colour attachment on the scene pass** (MRT) — every
frame would pay for it, and the GPU particle pipeline would need the
attachment too; **a tangent per vertex** — a wider `Vertex` for every
pipeline to serve one; **a separate linear texture store** — two caches
for one file, and a hot reload that must know which to refresh.

- **Tilemaps (stage 60b)**: `Tilemap::normal_map`, one per layer, laid out
  as its sheet is — every tile samples it at the UVs it samples the sheet,
  so frames, flips and animated tiles need nothing of their own. A tile
  drawing the placeholder (a frame the atlas lacks) is flat rather than
  shaded by the wrong texels. The quads go through `batch::Surface`
  (texture, normal map, light layers), which is what a quad joins a run by;
  the chunk cache keeps only geometry and UVs, and the surface is applied
  as the chunk is copied in, so giving a layer a normal map or changing
  its light layers rebuilds no chunk. Resolved, preloaded and hot-reloaded
  with the sheet; the inspector has the path field under the sheet's.
- **Not yet**: normal maps on text (a glyph atlas has no sensible one), a
  per-light normal strength, specular, blending normals by coverage,
  particles writing their own (flat) normals.

Pinned by `headless_normals.rs` (normals towards the lamp lit and away
dark; a mirrored quad mirrors them; flat faces the screen; no height
ignores them), `lights_scene.rs` (the sample scene's studded plaque: the
lit side of a stud brighter than its far side, both alike with the map
stripped — resolved through the real `Textures`, so the linear bind group
is on the path), and batch, sprite and light unit tests; a layer's normal
map by `tilemap::cache_tests` (on every range, cached, view-edge and
uncached, also given after its chunks were cached; the placeholder flat)
and the format test (saved by path, left out when absent).

### Light layers are bits, drawn into an inverted buffer the lights test

Stage 58. `Sprite::light_layers` / `Tilemap::light_layers` (default the
first bit) and `PointLight2D::layers` (default every bit): a light lights a
surface only if they share a bit — Godot's `light_mask` and item cull mask.
Bits rather than Unity's "target sorting layers": the sorting layers order
drawing, and coupling who is lit to draw order would make moving a sprite
in front of another change its light. Defaults are not written, and a scene
that never touches them lights exactly as before.

- **A third pass over the batch** (`light_layers::LayerPass`), shaped like
  the normals pass: the mesh ranges into an `R32Uint` buffer, a small
  uniform per distinct mask this frame, coverage alpha-tested at 0.5.
  GPU emitters too since stage 60c, below. Recorded only when a lit frame
  has a light that leaves a layer out.
- **Stored inverted** — the layers a texel is *not* on — so the zero a
  buffer is cleared to, and the zeroed 1×1 stand-in bound when the pass did
  not run, put the background and everything on every layer. No upload is
  needed for the stand-in.
- **The light tests it first**: `(light.layers & ~excluded) == 0` returns
  nothing before any falloff, shadow or normal work. The mask is an
  instance attribute (`Uint32`); the buffer shares group 2 with the
  normals (`lights::scene_input`, binding 1) since stage 62, which freed
  group 3 — the fourth and last WebGPU guarantees — for a light's cookie.
- `SpriteRange::light_layers` splits batch runs; a tilemap's tiles carry
  the layer's on every path (cached chunks, chunks on the view's edge, the
  uncached mesh).
- **Text and particle emitters (stage 60c)**: `Text::light_layers` and
  `ParticleEmitter::light_layers`, default the first bit and not written,
  as a sprite's. Glyphs and CPU particles are batch quads and carry it
  through `batch::Surface`. A GPU emitter carries it on its
  `GpuEmitterDraw` / `SceneDraw::Particles`, and the layer pass draws it
  through a second pipeline: `particles_draw.wgsl`'s own vertex stage with
  a layers fragment appended to the module (`particle_layers.wgsl`), so a
  particle lands on the same texels in both passes without a copy of the
  vertex code. Built only with the GPU particle pipelines, whose draw
  layout it binds as group 2 (the mask is group 3); without them every
  emitter is on the CPU and in the batch anyway. Coverage is the same
  alpha test, so the faint edge of a soft particle keeps the layers under
  it — the rule every surface follows. A screen-space HUD's text is never
  lit and has none.
- A surface on **no** layer (mask 0) is lit by nothing, even a light of
  every layer: the pass also runs when such a range is drawn.
- The buffers' 1×1 stand-ins are read with the pixel clamped to their size,
  so a frame that did not draw one reads defined texels on every backend.
- The inspector folds the 32 toggles away (`light_layers` widget) on
  sprites, tilemaps and lights.
- **Shadow casters (stage 61a)**: `ShadowCaster2D::layers` — Godot's
  occluder light mask — default every bit and not written, so an untouched
  scene shadows as before. `Occluder::layers` carries it; `Edges` keeps it
  per shape and `casting` skips a shape sharing no bit with the light
  before any geometry, so a light no caster of its layers reaches gets no
  shadow-map rows at all. A caster on no layer blocks nothing. Inspector:
  a folded "blocks light layers" toggle under the caster's shape.
- **The ambient per layer** is a global light (stage 61b), below.

Pinned by `headless_light_layers.rs` (a layer-2 lamp lights the layer-2
quad and the background, not the layer-1 quad; every layer lights both; no
layer lights nothing), `headless_shadows.rs` (a box on layer 2 shadows a
lamp sharing it and not one that does not), the occluder and shadow-plan
tests (no shared bit, no edge and no row), `headless_particles.rs` (a GPU emitter writes its
own layers over the sprite under it, the sprite's elsewhere), instance,
batch, text and particle unit tests.

### A sprite's silhouette is traced on the CPU into ordinary occluders

Stage 59. `CasterShape::Sprite` — Unity's "Use Renderer Silhouette": the
outline of the sprite's opaque texels casts. **Traced, not rendered**: the
outline becomes the same `Occluder` polygons a collider or a polygon gives,
so the shadow map, culling, self-shadowing and softness need nothing new.

- **`fanalor_assets::Silhouettes`** decodes a texture once (from the asset
  root, beside `Textures`, which keeps no pixels on the CPU) and traces each
  rectangle of it once: the sides between texels at or past half alpha and
  the rest become directed edges with the opaque side on the right, linked
  into loops, always taking the rightmost turn where a corner has two ways
  out (islands touching diagonally stay two loops); only outer loops are
  kept (a hole's edges would shadow its own inside), then Douglas–Peucker
  at 0.75 texel turns a staircase into its slope. A shape smaller than that
  keeps its texel edges. Deterministic. The alpha a texel must reach is the
  caster's (`CasterShape::Sprite { alpha }`, half by default), and part of
  the cache key. A sheet's pixels stay decoded for the store's life, for
  the frames still to come.
- **Keyed by texture and the rectangle the sprite draws now**
  (`shadow_caster::silhouette_key`, one function for the tracing and the
  reading): an animated sprite's frames are traced as they come up and its
  shadow follows the frame. A frame that is not there (the sprite draws the
  placeholder) traces nothing. `prepare` traces what this frame's casters need
  before the lighting is gathered.
- **Carried onto the quad** by the affine map from texture UV to the quad's
  corners, read off the quad itself, so flips, regions, atlas frames and
  pixels-per-unit all land where the sprite is drawn.
- Hot reload forgets a path's pixels and outlines; they are traced again
  when next asked for. A texture that will not load is logged once and
  casts nothing.
- `light::gather` and `shadow_caster::occluders` take an optional
  `SpriteShapes` (sheets + silhouettes); without it a sprite caster casts
  nothing — which is what headless callers that never load textures get.
- Editor: "Use sprite silhouette" on a textured sprite's caster (its alpha
  threshold editable, a warning when there is no textured sprite), and
  back to collider or own polygon; the selected caster's outline in the
  viewport is its traced silhouette (`UiFrame::sprite_shapes`).
- **Holes are left out on purpose.** In 2D a hole is enclosed by the
  shape, so no ray from a light outside it reaches it without crossing
  the shape — tracing holes would change only a light placed *inside* a
  hole, and would put their edges into every other light's row for
  nothing. Revisit when a scene puts a lamp in a hole.
- **Not yet**: a simplification tolerance per caster, decoding sheets off
  the main thread.

Pinned by the tracer's unit tests (a square is four corners, a staircase
its slope, islands apart and holes out — also when they touch only at a
corner — a rectangle in its own units, the threshold deciding, nothing
traced from nothing), the store's (traced on demand, forgotten on
reload, a missing file traces nothing) and the scene's (the outline lands
on the drawn quad, mirrored when flipped; nothing without silhouettes, a
texture or the frame it asks for). The shadow from an occluder is pinned by `headless_shadows.rs`.

### A light is culled by what it reaches, a spot light by its sector

Stage 60a. Until it, a spot light was its disc everywhere outside the
fragment shader: gathered when the disc touched the view, drawn as the
disc's square, and given four shadow-map rows when any edge came within its
radius — even aimed away from all of it. `fanalor_render::Reach` (from
`PointLight::reach`, `None` for a light that gives nothing) is the disc, or
the sector between the cone's outer edges, and every one of those three
asks it:

- **The view**: `light::gather` keeps a light whose `Reach::bounds` meets
  the view — the box around a turned view's rect since stage 124. A
  sector's box is its centre, its two edges' ends and the disc's extreme
  along each axis the cone faces — so a cone wider than a half turn still
  reaches round behind its centre.
- **The quad**: the light instance carries that box as fractions of its
  radius and `vs_light` draws over it instead of the square; the fragment
  shader is unchanged (`local` is still in radii from the centre).
- **The shadow map**: an edge is drawn into a light's rows only if it comes
  into the reach (`Reach::touches_segment`: an end inside, or crossing an
  edge or the arc); a light with no such edge gets no rows. The cone is
  opened by the shadow's softness first, because the soft edge's taps look
  that far past where the light shines — without it a shadow near the
  cone's edge would lose its penumbra on the outer side. A blocking edge
  must cross the segment from the light to the pixel, which lies inside the
  cone whatever its width, so nothing that can shadow a lit pixel is left
  out.
- The cone used is the one the shader lights to (the sanitised outer
  edge), opened by 0.001 rad so a direction on the edge rounds in.

Rejected: fewer rows for a narrow cone (it would need a per-light row count
and a shader that knows which quarters a light owns — worth it when a
profile shows the map's height mattering, not before); culling by a
bounding circle around the sector (a narrow cone's circle is barely smaller
than its disc).

Pinned by `reach::tests` (boxes of narrow, quarter, wide, turned and
full-turn cones; segments ahead, behind, beside, across an edge, across the
arc only, through the light; widening), the shadow plan's (aimed away from
the only wall, no row; the softness bringing in an edge just past the
cone), the gather's (a spot light whose disc reaches the view but whose cone
does not is left out) and `headless_lights.rs` (a three-quarter cone lights
both sides behind its centre and not below it).

### A global light adds to the ambient, for the pixels of its layers

Stage 61b. `GlobalLight2D { color, intensity, layers }` — Unity URP's Global
`Light2D` — on any entity, its place ignored. **An addition, not a
replacement**: the camera's `ambient` stays what every pixel of a lit frame
gets, and each global light adds its colour where what was drawn shares one
of its light layers. Unity's global light instead *is* the ambient of the
sorting layers it targets (one per layer, a layer without one is black);
ours keeps the camera as the one switch that makes a frame lit (stage 52)
and the one ambient a scene without layers needs, and layers lift from it.
A darker layer is had by lowering the camera's ambient and lifting the
rest.

- `fanalor_render::GlobalLight` in `Lighting::globals`; `light::gather`
  collects them (all of them — they are not in any view) only into a lit
  frame. One that gives nothing (no intensity, no colour, no layer) is
  left out.
- **Drawn** by `lights_global.wgsl`: one full-screen triangle per light,
  instanced from a vertex buffer (WebGL2 again), added onto the light map
  right after its clear, through the accumulate pass's blend. It reads the
  same light-layer buffer the point lights do (group 0 here) and gives
  nothing where the pixel shares no bit — the background, drawn by nothing,
  is on every layer and gets every global light.
- A global light of every layer is more ambient and needs no layer buffer;
  one that leaves a layer out makes `Lighting::uses_layers` true, so the
  layer pass runs for it as for a picky point light.
- Editor: "Spawn global light" in the Scene menu; an inspector section
  (colour, intensity, the folded light-layer toggles) that says it needs a
  lit camera.

Rejected: **an ambient per layer on the camera** (a list of mask/colour
pairs) — a second place to look for lighting, and it would not merge into
prefabs or be spawned from a tick like a component does; **replacing the
ambient per layer** — a pixel on two layers would need a rule for which
wins, an addition has none.

Pinned by `headless_light_layers.rs` (a layer-2 global light lifts the
layer-2 quad and the background to ambient + glow and leaves the layer-1
quad at the ambient; one of every layer lifts both; `uses_layers` follows
point and global lights), `global_light::tests` (gathered when it gives
light; default layers not written) and `light::tests` (only into a lit
frame).

### A light's cookie is an image over its reach, bound as the fourth group

Stage 62. `PointLight2D::cookie: Option<AssetPath>` — Godot's
`PointLight2D` texture, Unity's light cookie: an image laid over the
square the light's radius reaches, along the entity's axes (turned and
mirrored with it), each texel multiplying the light by its colour × alpha.
White leaves it, black takes it away, a colour tints it. Panes on a floor,
a flashlight's ring, a lamp behind leaves. It multiplies a spot light's
cone, shadows and normals alike.

- **The frame numbers its cookies.** The render crate knows no asset
  handles, so `fanalor_render::Cookie { index, x, y }` points into
  `Lighting::cookies: Vec<wgpu::BindGroup>` (reference-counted clones of
  the store's colour bind groups). `light::gather` takes the `Textures` and
  wears cookies after culling (`light/cookies.rs`), each image once; with
  no store — headless callers — every light shines plain, as sprite
  silhouettes do without one.
- **Read as colour**, through the texture's sRGB view and sampler — the
  same bind group a sprite draws with, so a cookie and the sprite showing
  it agree, and hot reload swaps it under the same handle.
- **Group 3.** The accumulate pass was at WebGPU's four guaranteed bind
  groups, so the scene's normals and light layers became one group
  (`lights::scene_input`, a move-only refactor first) and the cookie took
  the fourth. Lights are drawn in runs that share a cookie (sorted by it —
  the light map is additive, so order does not matter), and the lights
  that wear none bind a zeroed stand-in the shader never samples.
- The instance carries the inverse of the cookie's axes (two rows) and a
  flag in the shadow attribute's spare lane; `worn` in `lights.wgsl` maps
  the offset into the image's `-1..1` and samples its top level
  (`textureSampleLevel`): the branches before it make derivatives
  undefined there, and a cookie's texels are large on screen.
- A cookie that would not load is not worn (the checker would be stamped
  on the floor); `set_cookie` says so by name. Axes on one line, or a
  cookie index the frame does not hold, shine plain.
- Editor: a "cookie" path field in the light inspector; resolved and
  preloaded with the scene's textures.

Rejected: **a texture array of every cookie** — one draw, but a fixed size
for every image and a re-upload when one changes; **the cookie in the
shadow map's group** — a bind group per light and shadow map pair, and a
layout the store's bind groups would not fit.

Pinned by `headless_lights.rs` (a half-black cookie lights only its white
half; turned with its light, the halves swap; a red one lets only red
through; an index the frame does not hold is plain), `light_cookies.rs`
(through the real store: two lights share one image's index and binding,
the axes turn with the entity, a missing image and no store are plain;
saved by path), and the cookie and instance unit tests.

### The selection is an ordered set, the last picked its primary

Stage 63a. `editor::Selection` replaces `Option<Entity>`: each selected
entity once, in the order picked, the last the **primary** — Unity's
`Selection.objects` and `activeObject`, Godot's last-selected node. The
primary is what the inspector edits and what every one-entity action acts
on (painting a layer, editing a caster's shape, making a prefab, the
gizmo until 63b); the set is what Delete removes, what the history watches
and what an undo or Stop puts back.

- **Picking**: a click selects one; Ctrl (Cmd) toggles one; Shift in the
  hierarchy takes the rows between the primary and the clicked one, in
  the order they are shown (applied after the tree's walk, which is the
  only time that order is known), and in the viewport adds one. A click on
  empty ground clears unless a key is held.
- **The box** (`editor::marquee`): a left drag that starts on nothing the
  gizmo takes draws a box, followed in world units, and on release takes
  in `fanalor_scene::pick::entities_within` — an entity whose drawn shape
  (quad, text box, a layer's tiles) lies **wholly** inside, or, with
  nothing drawn (a light, a camera, an empty parent), whose origin does.
  Figma's and Inkscape's rule rather than Unity's "touches": a box across
  a level must not take the ground layer every time. Bottom of the draw
  order first, so the topmost is the primary. Shift or Ctrl at release
  adds.
- **Outlines** (`view::selection`): with more than one selected, each
  selected entity's drawn shape is outlined, the primary brighter; a lone
  selection is left to the gizmo, as before.
- **Undo** keeps the selection by identity on both sides of an edit, as a
  list (`Edit::selected_before/after: Vec<SceneId>`), and puts the same
  set and the same primary back. The play snapshot does the same.
- **Delete** (`editor::delete`, the inspector's button and the Delete
  key, not while a text field has the keyboard): every selected entity and
  everything under each, one entry; a child selected with its parent is
  recorded once.
- The inspector edits what the selection shares (stage 125, below); it
  says "N selected, the last picked shown" when more than one is.

Rejected: **a hashed set** — the primary would be arbitrary and an undo
could put back a different one; **"touches" for the box** — see above.

- **The gizmo carries the set (stage 63b).** It sits on the primary and
  the drag works out where the primary goes, as before; every other
  selected entity takes the same change about the primary's pivot
  (`gizmo::follow`) — Godot's rule, and Unity's "Pivot" handle with its
  active object. A move moves each by the same amount; a turn swings each
  round the primary and turns it by the same angle; a scale stretches each
  one's offset along the primary's axes and multiplies its scale by the
  same factors (a collapsed axis on the primary scales nothing rather
  than dividing by zero). World transforms, captured when the grab
  begins, turned back into local ones as the primary's are; an entity
  under another selected one is left to ride on its parent, which would
  otherwise move it twice. The history already watched the whole set, so
  the drag is one entry. Rejected: Unity's "Center" handle, a pivot at the
  selection's middle — a second mode to explain, and the primary is where
  the handles are drawn.
- **Duplicate, copy and paste (stage 63c, `editor::clipboard`).** A copy
  is the selection's tops (`Selection::tops`: no selected entity above
  them — a child copied with its parent is copied once, under it) and
  everything under each, recorded as a save records them, with each top's
  parent by id and its place in the world. A paste spawns them as a
  prefab's copies are spawned (`prefab::spawn_scene`: fresh ids, links
  inside remapped, links out cut), then puts each top back under its old
  parent if the scene still holds it — a duplicate lands on its original,
  as in Unity and Godot — or where it stood in the world if not, as a
  paste into another scene does. One undo entry each, selecting what it
  made. Ctrl+D, Ctrl+C, Ctrl+X (a copy, then a Delete) and Ctrl+V, and
  Duplicate / Copy / Delete in the Edit menu.
- **The clipboard is the system's, as text**: a header line
  (`fanalor-entities 1`) then the copy as RON. egui hands over a paste only
  as `Event::Paste` with the clipboard's text, and only when it has some
  (egui-winit 0.35 `lib.rs`: Ctrl+C/X/V become `Copy`/`Cut`/`Paste`, never
  key events), so a clipboard of the editor's own would never hear Ctrl+V.
  As text it also pastes into a second editor window. Text without the
  header is ignored; with it, it is parsed as a scene file is, through the
  same registry (a component the build does not know survives as
  unknown), capped at 16 MiB.
- **Editing many at once (stage 125, `editor::multi_edit`).** The
  inspector still draws the primary — every section edits one `&mut T`,
  and a game's components are edited as their RON — and what that did is
  turned into an edit of the rest, through the registry rather than per
  panel. Before the sections draw, `MultiEdit::begin` takes the
  primary's components as `SerialTree`s (`format::serial_tree`: the
  type's serializer calls recorded, names and all, replayed into RON byte
  for byte); after, `finish` takes them again, finds where they differ
  (`differences`: the deepest places where the shapes still agree — one
  float of `half_extents`, or the collider itself when a box became a
  circle) and writes **only those places** into each other entity's own
  tree, loaded back through the registry. Unity's `SerializedObject` over
  several targets, with property paths; Godot's `MultiNodeEdit`, which
  sets the one property on every node. Chosen over a per-field wrapper
  every panel would opt into because it needs nothing of forty-odd
  sections and holds for a game's components unchanged — a field edited
  inside a game component's text writes that field alone. `ron::Value`
  was the obvious tree and does not work: reading RON into it drops struct
  and variant names, so a written-back enum no longer reads.
  - **Fields by name, written or not.** `skip_serializing_if` makes a
    struct's field list depend on its values — a sprite's sorting layer, a
    joint's `b` and `break_force`, a tilemap's tile data are written only
    off their defaults — so structs are walked over the union of both
    sides' field names, and maps over both sides' keys. A field one side
    leaves out is a place of its own, *absent* there (`Found::Absent`), and
    writing it puts the field in or takes it out (`SerialTree::put`), so
    the type's default comes back on reading. Comparing field lists as a
    whole instead made one sprite on a non-default layer mix every field,
    and setting a layer copy the primary's whole sprite over the rest.
  - **A map left out reads as empty.** Maps are skipped when empty
    (`BTreeMap::is_empty`: tile data, a tile's custom values, a layer's
    animations), so one side's map against the other's absence is walked
    key by key, and `put` makes the map to add a first key. A field under
    a missing entry, or a key of a map left out, finds *absent*: written
    out, it is taken out where the rest have it (frame 5 picked "Full"
    where the primary has no data for it resets the others' frame 5). The
    proposed alternative — filling every left-out field from the type's
    default tree — cannot work: serde hands a serializer nothing of a
    skipped field but its name (`skip_field`), and the default is
    serialized with the same skips, so the default tree lacks exactly
    those fields. Any other field left out is one place, written whole or
    left out whole.
  - A component every selected entity has is **shared** and editable;
    where its fields differ they are **mixed**. A component only some have
    is **partial**: its section is not drawn, and it is listed greyed,
    `Collider (2 of 3)`, with "add to the rest" (its template, to each
    that lacks it) where it has a template. One none has is editable:
    adding it to the primary adds it to all; removing a shared one removes
    it from all.
  - An entity whose value has no such place — a circle, for a box's half
    extent; a shorter list; another variant — is left alone for that
    field. **A list that grows or shrinks is one place**: adding a point,
    a terrain or an animation writes the primary's whole list over the
    rest's. A field is compared as its file writes it: floats by their
    bits, every NaN equal to every NaN, `-0.0` apart from `0.0`.
  - **Choosing what the primary already has** moves nothing on it, so no
    difference is found. A widget that commits a choice `touch`es its
    place (`mixed::touch`, kept in egui's memory for the frame, handed to
    `MultiEdit::touch`) and the place is written to all regardless —
    Unity's behaviour. The shared number field touches when it is left
    with a number typed into its `—` (Enter, Tab, a click away; not
    Escape, not left untouched), the shared checkbox on a click, and every
    dropdown or selectable button over a component field
    (`mixed::chosen`): sorting layer, simulation, text alignment, bus,
    follow target, stack and slider directions and alignments, line
    joints, caps and texture, a half tile's side. **A touch never names a
    whole component**, and one that picks an enum's variant — joint kind,
    emitter shape, flipbook timing, a tile's shape, a slider part —
    is a `Touch::Variant`: written only where the entity holds another
    variant there, so a kind picked again keeps each one already of it
    with its own limits, motor and sizes.
  - **Mixed display**, two levels. Every section gets a line under its
    rule naming its mixed fields (`≠ Sprite: color, flip_x`, each path on
    hover), whatever its widgets. The shared widgets in
    `panels/inspector/mixed.rs` show it in the row: a `DragValue` reads
    `—` (`custom_formatter`), a checkbox is half-ticked
    (`Checkbox::indeterminate`), and a widget with no mixed state — a
    colour button, an angle, a dropdown — shows the primary's value with
    its row's label marked `≠`. Transform and Sprite use them so far.
  - **The name** is written to all by the name field itself, not by the
    trees: an entity without one has an empty one, so names never make a
    partial; differing names show an empty field reading `—`.
  - **Actions done per entity**: a button that works a value out from the
    entity's own state is done to each selected entity on its own terms,
    and then tells the edit not to copy the primary's result
    (`done_for_each`) — a bone's "Set rest" and "Reset to rest", a
    skeleton's "Reset pose", a skinned sprite's "Use the skeleton's
    bones", "Generate mesh" and "Auto weights", a collider's "Fit to
    sprite" and its kind (each of another kind converted from its own
    size, each already of it kept — three boxes of 1, 2 and 3 stay so), a
    particle preset (applied to each emitter, its texture, flipbook and
    layers kept), a caster's "Use own polygon", and ticking "casts
    shadows".
    The prefab bar's Revert, Revert instance and Apply act on the
    primary's instance and record their own entry, so they are drawn
    before the edit is begun, outside it.
  - **One undo step**: the history already watches the whole selection
    from the top of the frame, so what `finish` writes — before the
    history takes the after side — folds into the primary's entry, held
    open by the same claim. A drag over three sprites is one `Ctrl+Z`.
  - **Only while editing, and not while the timeline records.** Recording
    keys the primary alone. While playing the world is the simulation's,
    and a value loaded back from its tree replaces the whole component,
    resetting what serde skips — live particles, an animator's state,
    joint impulses, a player's time — so the inspector edits the primary
    alone, as before. A primary gone by the end of the frame writes
    nothing.
  - Parent, prefab part and instance links are never written across:
    structure is each entity's own.
- **Numbered duplicates (stage 125, `clipboard::numbering`).** Duplicate
  and paste name each copied top apart from the siblings it lands among:
  kept when none has its name (a paste into another scene is still
  `Player`), else its base — a ` (n)` suffix stripped — with the first
  number from 1 that no sibling has: `Coin` → `Coin (1)`, `Coin` beside
  `Coin (1)` and `Coin (3)` → `Coin (2)`, `Coin (4)` beside `Coin` to
  `Coin (4)` → `Coin (5)`. Unity's `GetUniqueNameForSibling` (its
  `ObjectNames.GetUniqueName`, "the next available increment"); Godot
  increments a trailing number the same way, without the brackets.
  Siblings are the new parent's children, or the scene's roots. Tops of
  one paste are numbered in order, each apart from those before it, and
  later ones not yet numbered are not in its way: two copies of `Coin`
  pasted where nothing is called that are `Coin` and `Coin (1)`. What is
  under a top keeps its names (its siblings are copies too); nameless
  stays nameless. A copied prefab instance renamed so has its overrides
  refreshed in the same entry, so its name is an override rather than a
  second, separate edit.
- **Not yet**: a map entry whose fields are all set back to their
  defaults is kept as a plain entry on the rest (the panel drops a plain
  one on the primary; nothing generic knows a plain entry is
  droppable); the rest of the sections' rows showing `—` themselves
  (they carry the section's line); choosing the primary's own value in a
  dropdown deep inside a value — a curve key's ease, an animator asset's
  fields — writes nothing (no touch); writing a field into another
  entity's live value rather than through its tree, which would let
  multi-editing run while playing; a list edited element-wise across
  lists of different lengths; a section over a partial component
  editable on the entities that have it; Unity's "Center" pivot.

Pinned by `clipboard::tests` (a parent and child selected together copied
once with fresh ids, the copy's child under the copy's parent; a duplicated
child under its old parent where it was; a paste into an empty world where
the copy was taken; the text round trips, other text is not a clip, broken
text is an error; a duplicate taking the first number its siblings leave,
`Coin (4)` to `Coin (5)`, a child among its parent's children, a paste
numbered only where its name is taken, nameless staying so),
`clipboard::numbering` tests (the suffix split as Unity writes it, the
first free number, a number past `u64` or at its end, copies side by side,
copies not yet numbered out of the way), `multi_edit::tests` (equal and
differing fields, nested places, floats exact and NaN equal; partial
components; one field written leaving three sprites' differing colours
alone; a sorting layer set and unset on three sprites writing nothing
else; one sprite on another layer mixing the layer alone; a joint's
`break_force` set and unset without its anchors or bodies; a touched field
written as the primary had it; a primary despawned writing nothing;
tile data emptied on the primary leaving the rest's other frames, a first
frame's data added to the rest, "Full" picked again where the primary has
no data, a joint kind picked again turning only the other kinds; a box's
half extent left off a circle, a new shape written whole; added and removed
on all; done for each; a game's component; three frames of a drag over
three sprites one undo entry, undone back; a component added to all undone
from all and redone on all), `inspector::mixed` tests (mixed sections drawn
twice write nothing; touches taken once), `serial_tree::tests` (absent
fields and keys as places of their own, put adding and removing them, a
map left out walked as empty, fields under a missing entry absent),
`inspector::collider` tests (a kind picked again keeping three sizes),
`inspector::particles` tests (a preset keeping each emitter's texture) and
the registry's tree tests (every built-in round trips through a tree),
`gizmo::follow` tests (each tool's rule, a collapsed axis, which followers
ride on a selected parent), `selection::tests` (primary order, toggle,
Shift ranges both ways and without an order, the box replacing or
extending, ids round trip), `pick::region` tests (wholly inside, origins,
HUD never, a layer by its tiles, topmost last, outlines), `delete::tests`
(one entry for the set and its children, undone back selected in order;
nothing selected records nothing), and the undo and play tests, now over
sets.

### An instance follows its file, but for what it overrides

Stage 64. Unity's prefab propagation, by component rather than by field.

**Which record is which.** Every entity a prefab spawn makes carries
`PrefabPart { record, overridden }`: the id of its record in the file (its own
`SceneId` is fresh per instance) and the components, by registered name, the
instance has made its own. Unity's corresponding source object, by id; Godot
matches nodes by path instead, which a rename breaks. The root's
`PrefabInstance` gains `removed`: records the instance deleted from itself.

**`prefab::sync(world, registry, prefab, root)`** puts every tracked component
a part does not override back to the file's value — set where it differs,
taken off where the file no longer has one — spawns the records the file
gained (under their parent record's part), and despawns the parts whose record
it lost, with what was added under them. Untouched: the instance root's
`Transform` (its placement), the structure (`Parent`, the link, the part), an
entity with no part (added to the instance), a component this build does not
know, and a record the instance deleted. Values are compared **as their types
write them** — `ComponentRegistry::normalize` reads a value as its type and
writes it back — because a file is pretty-printed and a world's record is not.

**When.** Once when the world first meets the prefab store (a game's start,
`App::resumed`), after every scene change or additive load, on Scene ▸ Open,
and for one prefab's instances when it hot reloads. A prefab that will not
read leaves its instances as they are rather than despawning every part.

**Overrides are recorded when made, as differences.** The editor calls
`prefab::refresh_overrides` on the selection each frame, just before the
history takes the frame's after side, so an edit and the override it makes are
one entry and undo together. The set becomes exactly what differs from the
record *now*: an edit typed back to the prefab's value stops being one.
Recorded rather than worked out at sync time, because by then the file has
changed and every component the edit did not touch would look overridden.

**Instances saved before parts are adopted** on their first sync: the root is
matched to the file's root of the same name (or its first), each child to a
child record of the same name under the matched parent, and everything that
differs from the file now becomes an override — so nothing they were given
changes, and every later edit to the file reaches them. A record nothing
matched is taken as deleted from the instance.

**Editor.**
- The inspector's Prefab section names the file, lists what the entity
  overrides with a Revert each, and on the root offers **Apply to prefab**
  and **Revert instance**.
- Apply (`prefab::apply`) writes the instance over its file: each entity under
  its record id (an added one becomes a record of its own), parents by
  record, no links or parts, and the file's own root transform kept (Unity
  leaves the root's position out). It is refused if the file would contain
  itself; otherwise every instance of the file is synced. The scene's side
  of it is one undo entry; the file stays written, as a created prefab does.
- Delete on a part records it in `removed`, in the same entry.
- Create prefab from selection links every entity as a part
  (`prefab::link`).

Rejected:
- **Field-level overrides.** Comparing fields needs a value tree that keeps
  enums, which `ron::Value` does not; components are what the inspector
  shows, so they are what an author overrides.
- **Storing a copy of the prefab in each instance as the base of a
  three-way merge.** It doubles every scene, and an edit made while the
  editor was closed needs no base when the overrides are already recorded.

**Not yet.**
- Moving a part out of its instance is not recorded: a sync spawns its record
  back (under a fresh id, since stage 126, when its own is taken).
- Overrides on entities edited by something other than the selection or the
  bridge — a tick, a script — are not recorded until they are selected.

Pinned by:
- `prefab::sync` tests: a fresh instance already in step through pretty text;
  an edit reaching it but not its placement; overrides and own components
  kept; parts lost and deleted; adoption without a change; a broken file left
  alone; `sync_source` reaching only its prefab.
- `prefab::overrides` tests: an edit is an override until taken back; one
  component and all reverted; a deleted part remembered and brought back by a
  whole revert; apply writing over the file with the others following and
  the root's place kept; a linked selection already in step.
- `delete::tests`: a deleted part noted in the same entry.
- `app::scenes::tests`: a scene saved with an older copy of a prefab arriving
  in step.

**Stage 126 — variants, and nested prefabs that follow their file.** Before
this a prefab holding an instance of another held it baked: its records in
full, synced as parts of the outer prefab, so an edit to the inner file
reached instances of the outer one only once the outer file was saved again;
and there was no prefab *of* a prefab.

- **An instance stored in a prefab file is stored as a scene stores one**:
  its records in full, the `PrefabInstance` on its root, a `PrefabPart`
  (record of the inner file, overridden components) on each. A **variant**
  is a file whose root is such an instance — of its base — and a **nested
  prefab** is one inside a file. One format for every stored instance,
  scene or prefab, so the variant's overrides on its base are the same
  component-level overrides an instance in a scene has on its prefab, and
  an instance of a variant is a second layer over the first: base →
  variant → instance, each layer keeping what it overrides.
- **The store reads a file as what it spawns** (`prefab/resolve.rs`): each
  outermost stored instance in it is brought in step with its own file —
  read first, recursively, through the store — by stage 64's `sync`, in a
  scratch world over the file's records, written back out (`Prefab::file`;
  the file as on disk is kept beside it when that changed something). Every
  existing caller — a spawn, a sync, Apply, prefab mode — sees the result
  and needs no change. `Prefabs` now holds a `ComponentRegistry` for this
  (`with_registry`; `App`'s store takes the app's, and follows a swapped one
  by `ComponentRegistry::stamp`, new for every registry and change).
- **A reload reaches the files that follow it.** `Prefabs::reload(path)`
  re-reads `path`, then every loaded prefab holding an instance of it,
  directly or through another (`dependents`, each after every one it holds
  an instance of, by path among equals — the same order every time), from
  what each holds — and answers them all, or nothing for a file that reads
  as it did; `prefab::sync_sources` brings their
  instances in step. So saving the inner prefab (in its mode, or on disk,
  the watcher's hot reload) moves instances of the outer one in the open
  scene, and of every variant, without the outer file or the variant being
  saved. Apply's undo entry covers the dependents' instances too.
- **A record a sync adds gets `SceneId::derived(instance root, record)`**
  — not a fresh id — so the store's reading of an outer file and the same
  file opened in prefab mode (its world synced) give an entity the inner
  file gained one id, and an instance of the outer file keeps naming it. A
  v7 carrying the instance root's timestamp, the rest a mix of the two: a
  save orders by id, so it sorts among its instance, the same place every
  save. A fresh id where the world already holds that one.
- **An instance added inside another is its own** (`prefab/membership.rs`).
  Under an instance's root there can be two kinds of instance root: a
  *nested* one, whose entities are parts of the outer instance (their
  parts name the outer file's records), and an *added* one — a prefab
  dropped under a part, or made there from a selection — whose parts name
  its own file's. **Which is which is recorded**, on the link:
  `PrefabInstance::own` (Unity's added-objects list, kept on the added
  instance). A spawn links its roots as their own and clears it on the
  nested links it copies; Create prefab's link is its own; a link read
  without it — every file before this stage — is a nested part, which is
  what those files meant, and `sync_all` marks every outermost root as its
  own, so an old top-level instance moved under another stays one (written
  as `own: true` on the next save). A first version inferred it from the
  records a part names and was wrong both ways: a coin dropped into a coin
  names the coin's own records (taken for parts, two entities claiming one
  record, and Apply wrote the coin into itself past the cycle check), and a
  row cut from a selection holding a coin holds it under the coin file's
  own id (deleted from the row, kept in its instances as "added"). A sync
  of the outer instance leaves an own one out, as it leaves an added
  entity; `sync_in` (and `sync_all`, `sync_sources`, the store's resolve)
  syncs it with its own file after, inwards. `instance_root` walks up: the
  nearest link, then outwards through every one it is a nested part of, to
  the first in its own right. Apply writes an added instance into the file
  as a stored one (it is a nested part of the instance from then on), and
  refuses one of the file itself as the cycle it is. Its records are
  written under `SceneId::derived(added root, the record its part names)`,
  and a sync never spawns a record an instance added there already stands
  for under that id — so undoing the Apply (the dropped instance back as
  it was, its own; the file still written) and syncing leaves one copy, not
  the dropped one and the file's beside it, and Apply again writes the same
  records.
- **Cost.** One children map per `sync_all` / `sync_in` / resolve, not one
  per instance; outermost roots found by walking up, not by comparing every
  pair; `refresh_overrides` walks only upwards, and looks an entity a value
  names up only when one does. `sync_all` of 3000 two-entity coin instances
  among 20 000 other entities, in step (the dev profile, this container):
  380 ms before this stage (337a286), 177 ms now — and 2.76 s at the first
  version of the added-instance rule, which built the map per instance;
  `refresh_overrides` of one part 24 µs. Pinned as the bench
  `prefab/sync-all/3000-instances-20000-entities`.
- **Apply keeps stored instances**: the instance's records are written as
  before, then each record the file had takes back the file's link and
  part, one the instance added keeps the link and parts of a prefab dropped
  into it (becoming a stored instance), a stored part the instance deleted
  is remembered in its stored root's `removed`, and what every stored part
  overrides is worked out again against its own file (`apply/stored.rs`).
  **Apply on an instance of a variant writes the variant** — its edits
  become the variant's overrides, the base is left alone; to change the
  base, open the variant in prefab mode and Apply its root there (it is an
  instance of the base), or open the base. Unity asks which, per property;
  one rule per button is ours, and the inspector says so on a variant's
  instance. `fragment` (Create prefab from selection) keeps the parts of an
  instance inside the selection, not around it, so it stays linked.
- **Levels are read as scenes**: an additive load reads its file through
  `Prefabs::load_scene` — no prefab byte limit (a scene never had one),
  its instances not followed (the sync after the load brings them in step,
  in the world), one copy. Cached apart from the prefabs, so which is
  asked for first never changes how a file is read; one used both ways is
  held twice. `prefab::write` answers what its refresh read again, as
  `reload` does, since a reload after it finds nothing changed.
- **Loops**: the store follows root links now, so `nested_sources` and
  `reaches` count a variant's base. Refused before writing at every place
  one can be made — `prefab::write`, Apply, `prefab::variant`, a save in
  the editor (a variant of itself, a chain back, a prefab nesting itself
  through a variant). One made by hand on disk is caught while reading: the
  instance that closes the loop is left as its file has it and the prefab
  carries a `ResolveProblem::Cycle` (logged, and shown in the inspector);
  no recursion past it. Bounded besides: `MAX_DEPTH` (32) prefabs deep,
  `MAX_RECORDS` (2¹⁷) records once resolved (a few small files nesting each
  other many times would otherwise ask for billions), `MAX_LINKS` (2¹⁴)
  linked records and `MAX_SOURCES` (256) different prefabs per file (past
  either, none are followed: a crafted file of links to missing paths would
  otherwise be that many failed reads), and `MAX_PREFAB_BYTES` (16 MiB) per
  prefab file, checked before the read. The scans over a file's links are
  linear, and a file's problems and unreadable links are logged once, not
  once per instance or link.
- **Old files read as they did.** A prefab saved before this holds its
  nested instance baked with no parts; reading it adopts the instance by
  name, as an old scene's are (stage 64), which records everything that
  differs as overridden — so it spawns as it was saved, and follows the
  inner file once saved again (prefab mode's Save writes the parts). No
  migration step.
- **Variants are made** from a prefab tile's menu in the asset browser
  ("Create variant") or prefab mode's bar, as `<name> Variant.prefab.ron`
  beside the base, numbered when taken (`prefab::variant`, `variant_name`;
  the bridge's `prefab_variant`, MCP's `prefab_variant`). Opened in prefab
  mode, a variant's root is an instance of its base, so every edit there is
  recorded as the variant's override by the same `refresh_overrides`, and
  its Save writes them. Edits through the bridge now refresh the overrides
  of what they touch in their own entry, selected or not.

Why this shape. Unity's variant is a prefab asset holding a `PrefabInstance`
of the base plus a list of property modifications, and its nested prefabs
are the same instance-plus-modifications inside the outer asset — the shape
here, by component rather than property (stage 64's rejected field-level
overrides still apply). Godot's inherited scene names the base with
`instance=` and stores only the properties changed, per node path. Both
store a *sparse* delta; we store the instance whole, as a scene does,
because every reader of a scene file — a streamed region, the dedicated
server, an older build, a broken base — then still gets the variant as last
saved instead of an entity with missing components, and because one format
for stored instances means one sync, one adoption and one override rule for
scenes and prefabs alike. The cost is redundancy on disk and a diff of the
variant when it is next saved after a base edit.

Rejected:
- **`base: "path"` plus a list of overrides in the variant file** — a second
  format beside the scene's, which every reader would have to resolve.
- **Nested instances linked in the world** (an entity of an outer instance
  a part of the inner file's): one `PrefabPart` per entity cannot hold both
  the outer file's override and the scene's; resolving the outer file in
  the store keeps the layers in their own files.
- **Resolving only when a prefab is spawned, not when it is read** — the
  store hands out `&Prefab`; a level read through it (a scene change) has
  its instances resolved once at read, and the sync after the load then
  finds them in step.

Not yet: a variant of a prefab with several roots follows each root, but a
root the base gains later is not added to it; Apply asks no question of
where an edit goes (variant or base, per component, as Unity does); a
variant's root `Transform` is its own whole, as every instance root's is,
so a base edit to the root's rotation or scale does not reach it (Unity
keeps root position and rotation per instance and lets scale follow; a
split `Transform` override is the field-level overrides stage 64 left
out).

Pinned by:
- `prefab::tests::variant`: a variant naming its base and spawning it; a
  base edit reaching a variant and an instance of it; the variant's
  override kept and an instance's winning over it, then the variant's
  changed reaching the plain instance; a chain of two variants; Apply from
  an instance of a variant writing the variant, not the base.
- `prefab::tests::loops`: a variant of itself and a chain back refused with
  nothing written; a prefab nesting itself through its variant refused; a
  loop of one and of two files written on disk, and one through a nested
  (not root) instance, read with a `Cycle` problem and reloaded without
  recursing; a chain past `MAX_DEPTH` stopping.
- `prefab::tests::own`: a coin dropped into a coin following its own file,
  nothing lost or doubled, and Apply refusing it as a cycle with nothing
  written; a coin deleted from a row cut around it leaving the row's
  instances; a file from before reading its nested instance as a part and
  saving it so, its outermost root marked its own.
- `prefab::tests::store`: a level past the prefab limit read as a scene and
  refused as a prefab, whichever is asked for first.
- `prefab::tests::added`: an Apply with a dropped gem undone, synced twice,
  redone, and applied again — one gem each time, and in a fresh instance;
  one whose file is gone kept through syncs; a
  prefab dropped under a variant's root in its
  mode kept by the save, a second save, and following its own file; one
  dropped under a scene instance of a variant surviving `sync_all`,
  following its file, and Applied into the variant, linked; one made from
  a selection inside a variant staying in it.
- `prefab::tests::nested`: an inner edit reaching an instance of the outer
  prefab with its outer override kept and the outer file untouched; a
  record the inner file gains reaching the outer under the same id read by
  the store, read again and opened as prefab mode opens it; Apply on an
  outer instance keeping its inner instances linked; an outer file from
  before reading as it was and following once saved again; a diamond (one
  file nesting two that both nest a coin) reading each file once and a coin
  edit reaching both branches, in the dependents' stable order.
- `app::prefab_sync::tests`: a base changed on disk reaching an instance of
  its variant through the hot reload path; `SceneId::derived`'s test.
- `fanalor-editor/tests/prefab_variant.rs` (Xvfb, in CI): a variant made
  twice (numbered), edited in prefab mode into an override; the base's
  shine edited, and the plain coin's, the variant's and the one nested in
  an unsaved row prefab all following, the variant's colour kept.

### Joints are solved as Box2D v3 solves them, inside every sub-step

Stage 65. `Joint2D` (scene) holds two bodies together, or one to the world:
**revolute** (the anchors together, the angle free but for an optional limit
and motor), **distance** (a rod at `length`, a spring about it, or with
`min < max` a range — a rope at `min` zero) and **weld** (anchors and angle
held). Box2D's three, with its math (`b2SolveRevoluteJoint`,
`b2SolveDistanceJoint`, `b2SolveWeldJoint`).

- **A joint lives on any entity and names its bodies** — `a` (none: the
  entity itself), `b` (none: the world, `anchor_b` then a world point) —
  Godot's `PinJoint2D` shape rather than Unity's component on the body: one
  entity holds one component of a kind, and a plank pinned at both ends needs
  two joints. The common case, a joint on the body held to the world, names
  neither. Bodies are what the solver gathers: a rigid body, or a collider
  without one (immovable). A joint naming a body that is not there joins
  nothing rather than holding to the world.
- **The angle, the limit and the motor are `a`'s against `b`'s**: the joint
  lives on the body that turns, held to what it turns on, so a wheel's motor
  speed is the wheel's.
- **Inside every sub-step**, before the contacts: warm started, solved with
  the soft bias (`SolverParams::joint_softness`: twice the capped contact
  frequency, damping ratio 2 — Box2D's `jointSoftness`), and relaxed after
  the positions are integrated; once more in the final relax. **Not** the
  contacts' warm-start-once structure: a soft constraint's
  `impulse_scale · accumulated` term is tuned against a *sub-step's* impulse,
  and accumulated over a whole step it over-damped a 2 Hz spring to a
  quarter of its stiffness (the spring test caught it). A spring sits within
  0.02 of `g/k` with this.
- Limits are speculative inside (exactly the speed that closes the gap) and
  soft past them; a motor's impulse is clamped to `max_torque · h`.
- **Bodies a joint joins do not collide** unless it says `collide_connected`
  — Box2D's default, so a hinge's halves can overlap where they meet. The
  pair is left out before the narrow phase.
- **Sleep**: a joint links its bodies' islands as a contact does (one waking
  wakes the other; they rest together), and a motor drives its island, which
  then never sleeps. `Sleep::wake_islands` and `settle` take body pairs now,
  contacts' and joints' alike.
- **Warm starting** keeps the impulses on the component (`#[serde(skip)]`),
  so they travel with the entity and a loaded joint starts from rest.
- **Ids**: a joint names bodies by `SceneId`, so a prefab spawn, a paste and
  a duplicate remap one between two copied bodies to the copies
  (`Joint2D::remap`), keeping one to a body outside the copy; a prefab sync
  compares a joint in the file's record ids and writes it back in the
  instance's, and Apply writes it in record ids.
- Editor: the inspector's Joint section (kind, ends, anchors, collision,
  limit, motor, spring); Physics ▸ **Join selection** (a hinge at the last
  picked body's centre, to the other selected body or the world, starting at
  the angle they stand at; on a new joint entity if the body has one) and
  **Spawn pendulum**; the physics overlay draws every joint.

Rejected: **joints on the body, Unity's shape** — one per entity here;
**XPBD joints** — the contacts are TGS Soft, and two solvers on one body
fight.

**Stage 122 — wheel, prismatic and mouse joints; springs; breaking.**
Box2D v3's `b2WheelJoint`, `b2PrismaticJoint` and `b2MouseJoint`, worked
from its known design and the in-repo solver that already follows it (no
source to hand): the same soft constraints (`b2MakeSoft`), warm started,
solved and relaxed in every sub-step.

- **Which body is which: the joint lives on the body that moves**, as a
  revolute's lives on the body that turns. Box2D's wheel and prismatic put
  the axis on body A and slide B along it; here `a` — the wheel, the slider
  — is Box2D's B, and the **axis is in `b`'s space** (the world's when `b`
  is the world), so a wheel's motor speed is the wheel's, as a revolute's
  is, and the common case — a slider on its own entity, held to the world —
  names neither body and has a world axis. The arm on the base reaches to
  the *mover's* anchor (Box2D's `d + rA`). `solver/joint/line.rs` is the
  geometry both share; `slide.rs` their spring and limits along it.
- **`Wheel { axis, spring, limit, motor }`**: the wheel's anchor kept on
  the line (soft, as every joint's), the suspension a `RestSpring` (hz,
  damping, a rest along the axis; `None` slides freely, Box2D's
  `enableSpring` off), translation limits, and the revolute's angular
  `Motor` turning the wheel against `b`. Box2D's order: motor, spring,
  limits, line. Unity's `WheelJoint2D` (a `JointSuspension2D` of frequency
  and damping ratio, a `JointMotor2D`) is the same shape; Godot builds a
  wheel from two nodes (`GrooveJoint2D` + `DampedSpringJoint2D`), which is
  two components here for what is one constraint. Unity's `SliderJoint2D`
  is the prismatic, its `TargetJoint2D` (target, max force, frequency,
  damping) the mouse joint.
- **`Prismatic { axis, reference_angle, limit, motor, spring }`**: the line
  and the angle solved together as Box2D's 2×2 block (a push across the
  line turns the bodies too); a `LinearMotor` (speed, `max_force`), a
  `RestSpring` and limits along the axis, in Box2D's order: spring, motor,
  limits, then the block. A zero axis joins nothing, as a
  joint naming a missing body does; the inspector edits an axis as an angle,
  so it cannot make one.
- **`Mouse { max_force, hertz, damping_ratio }`**: `a`'s anchor pulled to
  `b`'s — the **target is `anchor_b`**, a world point when `b` is the world,
  so a game moves it by writing the field. The general two-body case is the
  same constraint (the point constraint's own mass matrix), so a body can be
  pulled to another. Soft in the relax pass too, as Box2D's; with no
  frequency it pulls as hard as a joint holds its anchors; the accumulated
  impulse is capped at `max_force · h`. Box2D's fixed angular damping
  (0.5 Hz) is left out — a hardcoded spring nobody can set — so a body
  picked off its centre swings about the grip. A `Mouse()` written with no
  fields takes that testbed tuning (1000 N, 5 Hz, 0.7), each field
  defaulting on its own.
- **Revolute `spring: Option<RestSpring>`** towards `rest`, radians from
  the reference, before the motor (Box2D's order). Unwrapped, as the limit
  is: an axle wound three turns winds its spring three turns.
  `RestSpring` is one struct for the three kinds that rest somewhere along a
  coordinate; a distance joint's `Spring` rests at its `length`.
- **Breaking: `break_force` / `break_torque: Option<f32>` on `Joint2D`**,
  `None` (not written) never. After the step, each joint's load is its
  impulses over the *sub-step* — they are a sub-step's, warm started in
  each — exactly Box2D's `b2Joint_GetConstraintForce` (`impulse · inv_h`):
  every linear part at once (the anchors', the line's and along it), every
  angular part at once (spring, motor, limits, held angle). Measured once
  the step is solved, so it is the settled load, not a sub-step's spike.
  Past it the **component is removed** and a `JointBroken { entity, a, b,
  force, torque }` raised once — Unity's breakable joint (removed, then
  `OnJointBreak2D`), not Box2D's report-only event: a joint left in place
  holds again next step and reports again. Removed at run time only: an
  editor Stop restores the scene file's joint; a scene never says broken.
  The events ride beside the collisions — `PhysicsWorld::broken_joints`,
  and `Tick::broken_joints` handed out as `Tick::events` are (the fixed
  tick the step before it, the per-frame tick every step since its last
  turn, gathered by `app/pending_physics.rs`). A joint whose entity or
  body a game despawned between steps joins nothing and breaks nothing.
- **A part switched off stops pushing.** Every impulse is warm started and
  stored back each step, so a motor, spring or limit removed at run time
  (or a spring at zero hertz, or a kind changed) would warm start its last
  impulse for ever: nothing else decays it. Box2D's `Enable*` setters reset
  the part's impulse; here games and the inspector edit the component
  directly, so `prepare_joints` keeps only the impulses of the parts the
  kind has and uses now (`solver/joint/active.rs`), and clamps a motor's or
  a mouse joint's to its current cap over the sub-step. A lowered
  `max_torque` is felt from the next step.
- **Singular is relative.** The point constraint's and the prismatic's 2×2
  effective mass is singular when `det <= ε · k11 · k22`
  (`solver/joint/block.rs`, Box2D's `b2Solve22`), not below a fixed `ε`:
  `det` goes as the inverse mass squared, so a fixed threshold dropped the
  joint on a body of a few tonnes with its anchor near the centre.
- **Anchors are unscaled.** An anchor is in its body's space as rotation
  and translation only — the solver turns it by the body's angle and never
  scales it. `Joint2D::anchor_in_world` and `Joint2D::anchor_on` are that
  rule, and the overlay, `join_selection` and the play-mode grab all use
  them, so a hinge put on a stretched sprite holds where it was put.
- **Sleep**: a motor on any kind, or a mouse joint, drives its island; and
  a driven joint now **wakes** its bodies at the start of the step — a motor
  or a hand put on a sleeping body changed nothing else sleep would notice.
- **Overlay**: a wheel or slider with a zero axis joins nothing in the
  solver, and the overlay draws nothing for it.
- **Editor**: the inspector lists every kind (`JointKind::NAMES`,
  `JointKind::named` the parameters a new one starts from) with its axis,
  suspension, limits, motor and spring rows, the target for a mouse joint,
  and both thresholds (switched on at 1000, not at zero, which would break
  on the next step). The overlay draws a wheel's or slider's axis between
  its limits with a mark at each, a hinge limit's two rays and `a`'s own
  axis. **Play-mode drag** (`grab.rs`): a primary drag the gizmo did not
  take, starting on a dynamic body while playing, spawns a transient entity
  (no `SceneId`: never saved or snapshot) with a mouse joint at the point
  pressed — Box2D's testbed tuning, 5 Hz, ratio 0.7, `1000 · mass` N — and
  moves its target with the pointer; release, Stop (before the restore,
  which despawns only the scene's entities) or the body going lets go.
  Unity and Godot have no such drag; their play-mode handles are gizmos,
  which stay — a gizmo teleports, the joint pulls through the solver.

- **Not yet**: joints on bodies without a collider turning (no inertia
  without a shape, as before); a motor joint (Box2D's `b2MotorJoint`,
  driving one body's offset and angle to another's — no game needs it
  yet); a gear or pulley joint; a mouse joint's angular damping; breaking
  that leaves the component flagged rather than removed; a break that
  replicates (stage 130's dogfood: `Joint2D` is not a replicated
  component, so a client's copy of a joint between replicated bodies is
  its own — it is solved against the transforms the server sends and
  breaks, or not, by the client's own physics, and its `JointBroken` is
  the client's event. A server's break reached a client in that run only
  through the transforms; a game that needs the client to know replicates
  a component of its own).

Pinned by `tests/joints.rs` (a rod and a pin pendulum keeping their length
through a swing; a rod between two falling bodies; a rope slack then taut; a
spring stretched by `g/k` and settled; a weld holding a plank level; a limit
stopping a hinge and resting on it; a motor at its speed on its axle; joined
bodies passing through each other unless asked; a hanging pendulum sleeping
while a motor's wheel does not; a parked car's suspension settling on a
slope and a wheel motor driving one; a slider driven to each limit and held
on its line, and one hanging on its spring at `rest − g/k`; a mouse joint
pulling a body to its target, and one too weak to hold it up; a revolute
spring turning a bar back to rest; a rod breaking once past its force while
a hanging one holds, then both bodies despawned with the steps going on; a
joint to a body despawned between steps; a weld breaking past its torque),
`tests/joint_switches.rs` (a motor, spring and limit switched off at run time
on a wheel, a slider and a hinge, each then coasting or falling),
`tests/heavy_joints.rs` (a mouse joint, a pin and a slider holding ten-tonne
bodies),
`prefab::sync` (a joint inside a prefab joining the instance's own bodies,
and following an edit), the scene component's format tests (every kind and
both thresholds round-trip; a 0.3 revolute reads unchanged and writes no new
field; a short wheel or slider takes its axis), the overlay's (an axis
between its limits; a hinge's rays), the tick's (each hook handed a break
once) and the editor's grab (a press pulls the grip to the pointer; ground
and a static body grab nothing; a despawned body is let go).

### Property animation is clips of eased keys, bound by name from a player

Stage 66. An `AnimationClip` (`fanalor_scene::keyframes`, a `*.anim.ron`
file) is a `length`, `looping` and tracks; a `Track` is one `Property` of
one entity — `target`, the path of `Name`s from the player down (`""` is the
player, `"arm/hand"` a grandchild) — and `Key { time, value, ease }`s. An
`AnimationPlayer` (`clip`, `playing`, `speed`; the clock never saved) plays
one clip onto its entity and the ones it names. Unity's `AnimationClip` and
Godot's `Animation` + `AnimationPlayer`, cut to what a 2D game keys.

- **Bound by name, not by `SceneId`**: a clip is shared by every entity that
  plays it, and only names are the same in every copy of a prefab — Unity's
  and Godot's reason. Two children of one name: the first. Resolved once per
  distinct path per sample.
- **A closed `Property` list** (position, rotation, scale; sprite, text and
  tilemap colour; sprite frame; point and global light colour and intensity;
  light radius), each with a `ValueKind` and its read/write arms — not a
  reflected `"Sprite.color"` string: there is no reflection, and a typed list
  is checked at load instead of every sample. Rotation is not wrapped (keys
  at `0` and `2π` are a turn).
- **An ease per key, for the segment that leaves it** (`Step`, `Linear`,
  `EaseIn`, `EaseOut`, `EaseInOut`) — Godot's per-key transition, every tween
  library's vocabulary; no Bézier tangents until there is a curve editor.
  None overshoots, so a sample stays between its keys. Integers (a frame)
  count through the ones between, truncated towards the earlier key: `0` to
  `7` over a second is a flipbook.
- **Loaded leniently**: keys sorted (stably — two at one time cut), and a
  key that is not finite or not the property's kind dropped with a warning;
  `length` zero means the last key's time. A file that will not read is an
  empty clip, and a player of an empty clip neither runs nor ends, so the
  fixed file plays from the start.
- **Applied only while playing**: a paused or ended player writes nothing,
  so other code may move the entity. A clip that does not loop applies its
  end and stops. A missing target or component costs its own track and
  warns once per clip.
- **Per frame, gated on simulation**, after the `SpriteAnimation`s (a clip
  keying a frame wins). A dynamic body's transform is the step's: animate a
  kinematic body, or a child. The store (`AnimationClips`, the shape of the
  others) is lazy in `App`, hot reloaded before prefabs; the browser lists
  `*.anim.ron` as `Animation`, dragged onto the inspector's clip field, never
  into the scene.

- **Editor (66b): a Timeline panel** over the asset browser, for a primary
  selection whose player names a clip: one row per track (its target and
  property, **key** — the value it has now, at the playhead — and **del**),
  keys as diamonds on a strip of time (click selects and moves the
  playhead, drag retimes — sorted on release, since sorting under the
  pointer would change the id egui tracks the drag by — right click
  deletes), the selected key's time, value and ease, and an "add track" row
  offering the named entities under the player (`target::paths`) and the
  properties each has that the clip does not yet animate. Times snap to
  hundredths.
- **The clip is an asset, not the scene**: its edits are held in the store
  (`AnimationClips::get_mut`, played at once by every player of it) and
  marked unsaved until **Save** (`AnimationClips::save`, pretty RON through a
  temporary file) or **Revert** (a reload); they are not in the scene's undo
  history — since stage 121 they are in the clip's own (below).
- **Preview poses between frames.** The scene is drawn before the editor's
  UI, so `Timeline::pose` writes the clip at the playhead as the editor's
  last act in a frame (after the history's after side) and `Timeline::lift`
  puts the authored values back as its first act in the next. The viewport
  shows the pose; panels, the history and a save see only what was
  authored, so scrubbing is never an edit — Unity's preview mode keeps
  authored values aside for the same reason; Godot, which writes the pose
  into the scene, needs a RESET track. The cost: the gizmo and the
  inspector show the authored values while the preview is on — except
  while recording (stage 121, below).
- **Sampling is apart from writing (stage 119).** `AnimationClip::sample`
  answers a `Pose` — at most one value per (target, property), targets in
  `target::canonical` spelling so `"/arm//hand/"` and `"arm/hand"` are one
  entry — and `Pose::apply` writes it; `AnimationClip::apply` is the two
  in a row. Between them, **`keyframes::blend(&[(&Pose, weight)])`** mixes
  N weighted poses into one, so a property several clips animate is written
  once with their mix. N inputs, not two: a crossfade is two, a blend tree
  several, a layer one more over the rest — the mechanism lives here, below
  the animator, because it is about values and clips, and every way of
  playing more than one clip at once needs it. Unity's playable mixer and
  Godot's `AnimationTree` blend nodes sit in the same place: under the
  state machine, over the clips.
- **How values mix is the property's** (`Property::mixing`): positions,
  scales, colours and intensities `Linear`ly; a rotation the short way
  round (`Angle`: `350°` and `10°` through `0°`) — not the clip's own rule,
  where keys at `0` and `2π` are a turn, because two clips' angles are two
  poses, not a spin; a sprite frame `Discrete`ly, the heaviest input's
  (the later of two equal — a crossfade switches at `w >= 0.5`). Each
  property is mixed among only the inputs that hold it, weights renormalized
  there: one only one clip animates is that clip's at full weight, never
  pulled towards a default nobody stated. An angle is mixed the short way
  from the *first* input — a fixed side, so two angles exactly half a turn
  apart sweep one way through the fade instead of flipping at `w = 0.5` —
  then re-wound as the heaviest input is, so a fade ends on its clip's own
  value. **Weight zero is absent**: an input that does not weigh a finite
  positive amount is left out, and a property only such inputs hold is not
  in the mix — a blend's weights are shares of one whole (a crossfade's
  `1 - w` and `w`), not opacities. Layers (121) composite their result over
  the lower ones (lerp or add by the layer's weight); they do not feed a
  layer to `blend` as one more input.
- **A player crossfades** (`AnimationPlayer::cross_fade(clip, seconds)`):
  the clip it played keeps playing from where it was (its own clock, its
  own speed), the new one starts, and the incoming weight runs `0 → 1`
  linearly in unscaled seconds; the last frame writes the new clip alone
  and the fade ends. Unity's `CrossFade`, Godot's `xfade_time`. A fade
  interrupted by another freezes the mix last written as a `Pose` and fades
  from that (Unity's interrupted transition: from what was showing, not
  from either clip). `play` and `restart` cut a fade short; a duration that
  is not positive is `play`. A paused player (`playing` off) holds its
  fade. A new clip that does not loop and ends first is held on its last
  frame while the fade runs on; the player is kept playing until the fade
  is over — "ended" is the fade's own flag, so a pause is still a pause —
  and stops then. The fade is never saved, like the clock. A target
  despawned or a clip reloaded mid-fade costs only its own values, as
  without a fade; a miss is warned of under the clip it is from — the
  outgoing side's once per fade, never as the new clip's. The clocks run
  in `keyframes/frame.rs`, the fade's state is `keyframes/fade.rs`.
- **`played`** counts the seconds of the clip played since it started,
  through every loop — what an animator's exit time above one counts.
- **Synced clips (stage 120)**: a player plays either its `clip` or a
  `SyncedClips` — clips on one clock in *normalized* time, each mixed at a
  weight (`play_synced`, `cross_fade_synced`, `synced_mut().weights_mut()`
  to move the weights while the clock keeps its place, `stop`). The set's
  length is the weight-averaged length of its weighted clips that have
  one, so each clip is sampled at the same fraction of its own length — a
  walk and a run keep their stride (Unity's blend-tree sync, Godot's
  blend-space `sync`). A clip of no length weighs in the mix but not the
  length — a set whose weighted clips are all of no length keeps its phase
  where it was rather than snapping to the start; the set loops when any of
  its clips does, and a clip that does not, in a set that loops, holds its
  end after the first loop (its start, playing backwards). A set with
  nothing to write (no clip that reads, at a weight) holds its clock, as an
  empty clip does. Either side of a fade may be a set; the side faded out
  keeps the weights it had. A `clip` written over a set plays (the field is
  the older way in). The set is never saved. Being on the player, not the
  animator, a set is the one shape anything playing clips together uses —
  a blend tree today, a layer's motion in 121.
- **The hot path (stage 120)**: a blend tree samples several clips per
  entity per frame, so the stage-119 mixing was made to scale. A `Pose` is
  kept **sorted** by (target, property): `get`/`set` binary-search, a
  clip's tracks — mostly in order already — append in one comparison, and
  `blend` walks its inputs side by side once (the next key is the least any
  input has not passed), with no linear scan per property and no
  allocation per property (none at all for up to eight inputs).
  `blend_into` and `AnimationClip::sample_into` reuse a buffer; `advance`
  samples every player through a few buffers, finds targets through **one
  index of the hierarchy per frame** (`target::Children`, rather than
  `children_of` scanning the world per path segment) with the last target
  remembered (a sorted pose resolves each target once, no map), keeps a
  fade's last mix by copying into the names it already owns
  (`Pose::copy_from`: no `String` per fade frame in the steady state) and
  formats a warning only when it warns. Measured with `fanalor-bench run
  --filter keyframes` (release; the median of 21 samples, after: the best
  of three runs; the bench's 8 named children × 3 tracks, 100 players):

  | benchmark | before (`c2cd5ca`) | after |
  | --- | --- | --- |
  | `keyframes/sample/24-tracks` | 1.03 µs | 0.74 µs |
  | `keyframes/blend/3x24` | 7.01 µs | 1.53 µs |
  | `keyframes/advance/100-playing` | 842 µs | 184 µs |
  | `keyframes/advance/100-crossfading` | 1.50 ms | 365 µs |
  | `keyframes/advance/100-blending-3` | — | 477 µs |

  A three-clip tree on 100 entities costs less now than one clip on 100
  entities did before.
- **Layers (stage 121)**: a player plays, over its own motion, a list of
  `PlayerLayer`s, bottom up — each a whole `AnimationPlayer` of its own
  (a clip or a synced set, its clock, speed and fade, driven by the same
  `play`/`cross_fade` calls; its own layers are not played), a `weight`
  (clamped to `0..=1`, NaN is 0), a `mask` (target paths, each with
  everything under it — `"arm"` is the arm and `"arm/hand"`; empty is all)
  and a `blend`, `LayerBlend::Override` or `Additive`. One layer per slot,
  not one motion and many weights, because an animator's layer has its own
  current state, its own fades and its own clock (Unity's layers, Godot's
  `AnimationTree` blend nodes over filtered tracks; Bevy's `AnimationGraph`
  has additive and masks per node, the same shape below a graph).
  - **A composite on top of `blend`, not one more input to it**
    (`keyframes::composite`): a blend's weights are shares of a whole, so a
    property one input holds is taken whole; a layer's weight is an
    opacity. **Override** is `mix(property, [(under, 1-w), (layer, w)])`
    — exactly `under` at 0, exactly the layer at 1, continuous between, an
    angle the short way and a frame switching at `w >= 0.5`, the same rules
    as a fade. **Additive** is `under + w · change`, numbers only; a
    discrete property (a frame) in an additive layer overrides. Scale adds
    too (Unity multiplies a humanoid's; a sprite's scale keyed `1 → 1.05`
    breathes the same either way, and adding needs no rule for zero).
  - **The change is from the clip's first frame** — Unity's default
    reference pose: an additive clip is authored as itself, a breath from
    rest, and needs no second clip or setting naming its reference. Each
    clip is sampled twice (at its time and at 0) and subtracted
    (`composite::subtract`; an angle as numbers, so a spin keyed `0 → 2π`
    adds a turn). Inside an additive layer a clip that does not animate a
    property adds nothing to it, so a fade or a tree mixing two changes
    pads the side without it with a change of nothing (`composite::pad`) —
    the shares-of-a-whole rule would otherwise hold the other side's
    change whole until the fade ended.
  - **What is under a property the motion does not animate** is the
    world's value — but the world holds what the layer wrote last frame,
    and compositing over it would compound (an override at `0.01` creeping,
    frame by frame, to the layer's value). So the player keeps, per
    property a layer writes, the value under the layers and the value
    written (`keyframes/underneath.rs`): while the world still holds what
    was written, the kept value is what is under. Once something else
    writes it (a game, the editor), **the change it made goes under**:
    `under + (now - written)` for a number, the value whole for a discrete
    one. Taking `now` whole would compound with the common read-modify-
    write (`translation += v * dt` under an additive bob put the bob under
    itself every frame — an additive `+0.2` with the game adding `0.01`
    ten times came to 3.3, not 1.3), and an override below one would damp
    the game's motion. A game that *sets* the value each frame converges,
    the same way, on showing what it sets (exactly, while the layer holds
    still; one frame of the layer's change behind while it moves) — so a
    layer over a property a game drives outright is effectively off for
    it: put the game's motion on a parent. When the motion animates the
    property, what is under is its value, fresh each frame. Unity keeps
    the scene's defaults for a related reason (write defaults). A property no layer writes any more —
    weight 0, a state that drops it, the layer taken out, the motion
    animating it now — is **handed back**: what was under is written once,
    if nothing else wrote it since. So a weight is continuous down to 0
    and 0 is exactly a no-op, and a weight cut to 0 leaves nothing behind.
  - **A layer that has ended or is paused holds its pose** over what is
    under it (sampled at its clock, which does not move): a squash played
    once stays on its last frame instead of vanishing — the base motion's
    "an ended player writes nothing" rule would, under a layer, remove its
    contribution.
  - **Layer 0 is exactly today's path**: a player with no layers (and no
    values left to hand back) is advanced by the code it was before —
    `advance` sorts players into plain and layered, and only the layered
    ones pay for a second pass. The frame's sampling moved to
    `keyframes/sample.rs` and the warnings to `keyframes/report.rs`, shared
    by both paths; the layered frame is `keyframes/layered.rs`. A missed
    value is warned of under the motion or layer it came from. Measured
    with the same bench (release, best of three runs, `fanalor-bench
    compare` of before and after): the plain paths unchanged —
    `100-playing` 183 → 183 µs, `100-blending-3` 482 → 481 µs,
    `100-crossfading` 358 → 366 µs (+2.3%, within the run-to-run spread)
    — and the new `100-layered` (each of 100 players an override layer
    masked to half its parts at 0.7 and an additive breath over all, 24
    tracks each: four clips sampled, two composites) at 1.13 ms, about
    twice a three-clip tree.
- **Record mode (stage 121)**: with **Record** on (it turns the preview on;
  the preview off turns it off) the pose is laid again in the middle of the
  editor's frame, after the hierarchy and before the inspector, so the two
  panels that edit entities — the inspector and the viewport's gizmo —
  show and start from what the viewport shows. Every animatable value of
  every named entity under the player is read then; after the viewport,
  each that moved (beyond `1e-5` relative, the float noise a gizmo's
  world-space round trip leaves on rotation and scale) is keyed at the
  playhead — into its track, or a new one, which starts with the
  authored value at `0` so a move keyed half way moves *from* where the
  entity stands — and the scene gets its authored values back before the
  scene's history looks (`timeline/record.rs`). A recorded move is one clip
  edit and no scene edit; the scene's history never sees the pose. Unity's
  record mode, keyed by the same diff; unlike Unity, where assets and
  scenes share one undo, the key goes into the clip's history. An action
  that copies what the panels see into something no clip keys would author
  the pose, so each closes the recording first (`Timeline::end_record`,
  then acts on the authored scene): a prefab's Apply and Revert, the
  inspector's Delete, a bone's **Set rest**, a collider's **Fit to
  sprite**; a shadow caster's polygon from a sprite's quad (computed before
  the click, from the frame shown) is not offered while recording. The timeline follows the player
  **above** the selection too (the nearest ancestor whose player names a
  clip), so selecting an arm keys the arm into its body's clip.
- **A clip's own undo history (stage 121)** (`timeline/history.rs`), on
  the Atlas Editor's precedent: snapshots of the clip, settled per gesture
  (nothing held, nothing typed — a key dragged or a gizmo held while
  recording is one entry), 200 deep, one history per clip path from when it
  is first shown. A Revert or a reload from disk is an edit like any other,
  so it can be undone. **Ctrl+Z over the timeline is the clip's — and
  anywhere while recording**, every edit then being a key; elsewhere the
  scene's. Undo and Redo buttons sit beside Record.
- **Copying keys (stage 121)** (`timeline/clipboard.rs`): **Copy** takes
  the selected key or, with none selected, every key at the playhead (a
  column of the pose there); **Paste** puts them at the playhead, replacing
  a key already there — a single key into the selected track when that
  track animates the same property (a position copied off one entity
  pasted onto another's; not a light's intensity into a rotation, though
  both are numbers), otherwise each back into the track it came from, or
  the track of its target and property, made if missing — so two tracks
  of one target and property keep their own keys. Ctrl+C, Ctrl+X (cutting
  what it copied: the key, or the column), Ctrl+V and Delete over the
  timeline act on keys; the clipboard is the timeline's, not the system's.
- **Not yet**: curve editing, playing the preview in time, selecting
  several keys at once (a copy is one key or one column), a layer's own
  reference pose for additive clips (it is the clip's first frame),
  syncing a layer's clock to the motion's (Unity's synced layers), a
  layer fading into a state that plays nothing (it cuts: fade the layer's
  weight), a mask per property rather than per target.

Rejected: **a state machine now** — Unity's `Animator`, Godot's
`AnimationTree` — a subsystem of its own, when a game needs one (stage 70
built it, beside); **curves on arbitrary fields by reflection**; **ids as
targets**; **blending inside the animator** — the mixing is about clips
and values, and blend trees and layers need it too; **fading by writing
twice** (out then in, each at its weight): a value is written once, and a
discrete property or a clamp in `Property::write` would not compose;
**a layer as one more input to `blend`** (stage 121) — a masked layer at
`0.01` would snap what nothing under it animates to its own value;
**compositing over the world's current value** — it compounds into a
creep; **recording through the scene's history** — a key is not a scene
edit, and a Ctrl+Z in the viewport taking one back would be the Atlas
Editor's problem again.

Pinned by `keyframes/tests.rs` (a clip moving its player and a named child
with an ease, looping; a paused player leaving its entity alone; a missing
child costing one track; bad keys dropped and the rest played; a broken file
repaired by a reload; a save read back; a sprite frame flipbook),
`keyframes/tests/fade.rs` (halfway values, the outgoing clip still playing,
a rotation the short way, a frame switching past half way, a property only
the outgoing side animates holding, an interrupt fading from the mix, a
target despawned and a clip reloaded mid-fade, a paused fade and an
incoming clip ending first and paused while held, the outgoing side's
miss warned of as its own), `blend`'s unit tests (N inputs, weight zero
absent, one-sided properties, angles half a turn apart not flipping), the unit tests of eases, values, poses, properties,
tracks, target paths and the player's clock and `played`, `app::animation` (playing only while simulating, taking a reload),
and the editor's `timeline` (a pose lifted back to the authored values), its
ruler's scale and its key re-sort. Layers (stage 121): `keyframes/tests/
layers.rs` (an override masked to an arm moving the arm and its hand and
not the leg or the root, an additive breath added by weight with no creep
over fifty frames, weight 0 identical to no layer, a property only a
layer animates continuous near 0, at half and whole, and handed back at 0,
a game turning a covered property step by step carrying its change under
the layer undamped and a value set once shifting what is under, a layer
taken out handing back, a game stepping a scale under an additive layer
not adding it up (1.3, not 3.3), a game setting values outright each
frame shown what it sets with no drift, a layer played once holding its last frame, an
additive fade into a clip without a property mixing towards no change),
`underneath.rs`'s (a number's change carried, a frame taken whole),
`composite`'s unit tests (override exact at 0 and 1 and continuous near 0,
the short way and the half-way switch, additive by weight and a frame
overriding, a change from its reference and padding) and `layer.rs` (masks
cover their subtree, weights clamp). Timeline (stage 121):
`timeline/record/tests.rs` (a recorded move keyed at the playhead with the
panels seeing the pose, a new track starting from the authored value, a
gizmo's float noise not keyed, the scene left as authored; a drag of three
frames one entry, undone and redone; nothing keyed without record; a key
copied, pasted at the playhead and undone; a cut of the column at the
playhead), `timeline/history.rs` and `timeline/clipboard.rs` (a column
copied and pasted to its tracks, one key into the selected track of its
property and not into another float's, keys of two tracks of one
property going back to their own).

### Characters are cast and slid, not simulated

Stage 67. `query::cast` (physics) is an exact shape cast — a box or a circle
moved by a vector, the first collider met, its fraction, distance, normal
and, for a shape that starts inside, the overlap's depth. On top of it,
`character::move_and_slide(world, entity, velocity, delta)` moves an entity
carrying `CharacterBody2D` (scene) and a collider, and answers the velocity
to keep and what it touched (`Slide`). Godot's `CharacterBody2D` and
`move_and_slide`; Unity's `CharacterController` and `Rigidbody2D.Slide`.

- **Casts are closed-form**, not stepped: box against box is the separating
  axis theorem over time (each face axis gives an overlap interval; first
  touch is the latest entry before the earliest exit — exact for convex
  polygons); circle against box is a ray against the box grown by the
  radius, with a corner's region taken against that corner's circle;
  circle against circle a ray against the summed radii; box against circle
  the circle cast backwards. No tunnelling, no approximation.
- **Touching is not hitting**, with tolerances: a shape touching a surface
  and moving along it or away does not hit it (a motion within 1e-5 of
  parallel is parallel; an overlap of 1e-5 left to leave is apart). Without
  them a slide along a slope read as pressing into it and stuck. For a
  touch the sweep's face is the normal, not the narrow phase's — whose
  reference face on a corner need not be the one met.
- **The collider is cast grown by the skin** (unit scale, world units), so
  the collider is kept exactly a skin from every surface along its normal at
  any angle, and one that ends nearer overlaps the grown shape and is pushed
  out. Backing off a skin along the motion instead lets a grazing walk creep
  into the gap under gravity tick by tick.
- **The loop**: cast, move to contact, classify the surface by its normal's
  angle from `up` (floor up to `floor_max_angle`, ceiling past its mirror,
  wall between), take the part going into it off the motion and off the
  velocity (a fall ends on landing, a jump on a ceiling), up to
  `max_slides`. On the ground a leaning wall is slid along as if upright, so
  a too-steep slope is not climbed by walking into it — Godot's
  `floor_block_on_wall`; in the air it is slid down. A crease (two surfaces
  facing across a corner) stops the move. Standing on a slope under gravity
  alone holds (`stop_on_slope`).
- **Seams and steps**: a box sliding over a floor of boxes meets the next
  one's corner level with its own bottom, and the exact cast rightly calls
  it a wall — the ghost collision every box-shaped character has. Answered
  as Unity's `stepOffset` and PhysX step climbing answer it: a wall met on
  the ground is tried as a step of up to `step_height` (lift as far as the
  room allows, move across, come down onto a floor; kept if it made
  progress). The same lets a ramp's foot and a low ledge be walked onto.
- **Snap**: a character that stood on a floor, did not land on one, and is
  not moving up reaches down by `snap` — down a slope, off a small step.
- The character is a collider without a rigid body: a static obstacle to
  the bodies the step moves. The inspector warns when it has one.
- **It falls by the world's gravity, read off the tick** (`Tick::gravity`,
  stage 123, Godot's `get_gravity()`): the game adds it to the velocity it
  hands `move_and_slide`, so a game that changes `App::gravity` changes
  how its characters fall along with its bodies.

**Characters push dynamic bodies, and keep their speed on slopes** (stage
123, `CharacterBody2D::push_force`, `constant_speed_on_slopes`, both
`#[serde(default)]` and off by default, so every scene moves as before):

- **A push is an impulse at the contact point, limited by a force**
  (`character/push.rs`). Each dynamic body with mass a move meets while
  moving into it is remembered — the harder of two meetings with one body —
  and once the move is over it gets, along the contact's normal into it,
  just the impulse that brings its contact point up to the character's speed
  into it, and never more than `push_force × delta`. Mass and inertia are
  the solver's own (`SolverBody::from_body`): a heavier crate takes the same
  impulse with less speed, one met low turns, a locked one does not. The
  point is the middle of where the two faces turned to each other overlap
  across the normal — a face against a face its shared middle, a corner the
  corner. Unity's `CharacterController` (`OnControllerColliderHit`) and
  Godot's `CharacterBody2D` (a loop over `get_slide_collision`) leave this
  to the game; we do it in the engine because every platformer writes the
  same dozen lines, and gets the mass or the contact point wrong.
- **The move still treats the body as solid**: the character stops at it
  this move, and the body moves when the physics step that follows
  integrates the impulse — so the character never tunnels into it, and the
  solver, not the push, keeps a crate shoved at a wall out of the wall.
  A velocity written wakes a sleeping body, as any game's write does.
- **The character is slowed to what it pushes, not stopped and not
  unslowed.** Unity keeps the controller's speed and lets the crate lag;
  a wall takes it all. Neither feels like pushing: the velocity `Slide`
  answers keeps, into a pushed wall or ceiling, the speed the body's contact
  point was already moving away at when the move began (at most the
  character's) — what the last push achieved once the solver had its say,
  not the speed this push's impulse asks for, which a crate pinned against
  a wall never reaches. A light crate is walked on at about full speed (its
  own, less a step of the floor's friction), a heavy one at its pace,
  building up as it does, and a pinned one takes it all, as a wall does — so
  a game accelerating from the slide's velocity pushes smoothly and a walk
  animation does not play against a crate that is not moving.
- **A floor is pressed only on landing.** Landing on a body presses it, by
  the speed of the fall; the floor the character already stands on is not
  pressed again — what presses into it each move is only the step's pull of
  gravity, and pressing a crate with that every step would keep it from
  ever sleeping. The speed into a floor is taken off as on any floor: kept,
  gravity would pile up in it while the crate on the ground cannot move.
- **Constant speed on slopes covers the same ground across** (Godot's
  `floor_constant_speed`, `character/slope.rs`): on the ground and not
  rising, a floor met turns what is left of the move along it, as far
  across as it had to go, and a walk down the slope it stands on runs along
  it from the start rather than off into the air for `snap` to bring back
  (it needs no snap at all). The velocity kept is the walk across, with no
  part up or down, so the next move starts level and a crest is not flown
  off — except, with `stop_on_slope` off, the part of the fall along the
  slope, so a slope is still slid down and the slide gathers speed. Only a
  move with a walk across is turned: standing, or sliding under gravity
  alone, is left to the slope as without the option. Godot keeps the speed *along* the slope; across is what a level is
  laid out in, so where a character is does not depend on the ground it
  crossed. Off, nothing changes: the part of a
  walk into a slope is taken off as before.

Rejected: **a dynamic body with friction and a ground ray** — what the
platformer's walker was until stage 123 (it slid on slopes; it now walks as
a character with a push force); fine for a crate, not for a controller;
**a capsule shape first** — the usual cure
for seams, but a third collider shape touches every narrow-phase pair; the
step handles seams for boxes, and a capsule can come with its own stage;
**stepped or bisected casts** — approximate, and they tunnel; **pushing by
moving the body's transform** — through the solver's back, into walls;
**the push applied during the move, the character moving on through the
space it made** — the body would have to be cast out of the way first, and a
body against a wall would let the character into it; **a push scaled by the
character's mass** — a character has none; a force is what a designer tunes.

- **Not yet**: a pushed body pushing back on the character (it is moved
  by the game, not by contacts); a push from the character's own overlap
  or snap (only motion pushes); the character's weight on what it stands
  on (a seesaw is tipped by landing on it, not by standing).

Pinned by `query/shape/tests.rs` (a box at a wall, onto a turned floor, a
slide along a floor not hitting it, the way out of an overlap, a circle at
a face and a rounded corner and missing past one, box/circle pairs, the
nearest through a filter, a fast cast not tunnelling) and
`tests/character.rs` (landing a skin above a floor, walking at full speed, a
wall taking the speed into it, a gentle slope climbed and a steep one a
wall, standing on a slope with and without `stop_on_slope`, a jump ending
on a ceiling, snapping down a slope and falling off a ledge, pushed out of
an overlap, a V corner, a floor of tiles without seams, a low ledge stepped
onto and a high one not — `tests/character/slide.rs`; pushing a crate and
walking on at about full speed, a heavier crate moving less and slowing it,
a push of zero a wall, a crate against a wall never into it nor the
character into the crate and, pinned, taking all of the walk, a crate stood
on going to sleep, one met low turning and one met square not, a crate
despawned mid-push and one stood on — `push.rs`; constant speed up and down
a slope against off, on the flat the same, a jump off a slope not turned
along it, with `stop_on_slope` off still sliding down and gathering speed —
`slopes.rs`), `character/push.rs` (the contact point of two faces, a corner
and a circle) and `character/slope.rs`. `cargo run -p fanalor-core --example
character` walks it and pushes a crate; the platformer's walker pushes its
crates and climbs its hill at constant speed (`tests/terrain.rs`).

### Every shape is a hull grown by a radius; boxes and circles keep fast paths

Stage 75a. `Collider` gains `Capsule { half_height, radius }` — upright
along the entity's y, `half_height` the whole half height caps included,
so a box swapped for one keeps its feet where they were, and a circle once
it is no taller than wide — and `Polygon { points, radius }`, a
`ConvexPolygon` of at most eight points plus an optional rounding
(`#[serde(default)]`, so `Polygon(points:[…])` loads). Old scenes load
unchanged: the two variants are added, nothing is renamed.

- **One representation, Box2D v3's.** `Collider::world_shape` places any
  shape as a `WorldShape`: up to eight world points grown by a radius — a
  box its corners and no radius, a circle its centre and its radius, a
  capsule its two cap centres and theirs, a polygon its points (scaled,
  turned, re-wound under a mirroring scale) and its rounding. Bounds,
  outlines (`Collider::outline`, for the debug overlay, the editor and
  shadow casters), contacts and queries all start from it.
- **A polygon is convex by construction.** `ConvexPolygon::new` hulls
  whatever it is given (Andrew's monotone chain, near-duplicates welded,
  straight corners dropped, counter-clockwise) and refuses fewer than three
  corners or more than eight; it deserialises through the same check, so a
  file listing a concave outline loads as its hull and one listing no
  polygon is a component error naming why. Eight, a fixed array, keeps
  `Collider` `Copy` with no allocation per contact — Box2D's
  `B2_MAX_POLYGON_VERTICES` for the same reason.
  `ConvexPolygon::enclosing` cuts a larger hull to eight by replacing the
  edge whose neighbours meet with the least area added, so the result still
  covers every point: what a sprite's traced silhouette becomes (the
  inspector's **Fit to sprite**, through `shadow_caster::sprite_silhouette`).
- **Contacts by kind of pair, not by pair of variants** (`narrow/`):
  polygon–polygon is `b2CollidePolygons` — the separating axis over both
  shapes' normals with the same `FLIP_BIAS` hysteresis, clipping while the
  cores overlap, and once only the rounding overlaps the faces' closest
  points (corner against corner one point along their line); separations
  subtract both radii and each point sits midway between the surfaces.
  A capsule is a two-cornered polygon there, as Box2D makes it against a
  polygon. Anything against a circle goes by its nearest feature
  (`b2CollidePolygonAndCircle`, a segment's nearest point for a capsule);
  capsule–capsule is `b2CollideCapsules`, the two segments' closest points
  clipped to two points where they lie alongside. The general code is
  pinned to answer as `box_box` does over 400 random box pairs.
- **The fast paths stay, measured.** Per pair, `box_box` takes 114 ns and
  the polygon code on the same boxes 284; `box_circle` 28 against 122 —
  building a hull's normals is most of the difference. Boxes and circles
  are most of a level, so `box_box.rs`, `box_circle.rs` and `circle.rs`
  keep their pairs and everything else goes through the hulls.
- **Casts with a capsule or a polygon are conservative advancement over
  GJK** (`query/shape/advance.rs`, `geometry/distance.rs`, Box2D's
  `b2ShapeDistance`): measure the gap between the cores less the radii, move
  as far as it allows at the speed it closes, again. Under a translation the
  gap is convex in time, so a step never overshoots and a gap that is not
  closing never will — which gives "touching is not hitting" for free. Once
  the nearest points lie on an edge, the normal is that edge's: two shapes a
  hair apart have nearest points whose difference is mostly rounding. The
  closed forms for box and circle pairs stay. Rays into a rounded hull take
  the first entry into its convex pieces — the core, a rectangle out of each
  face, a circle on each corner — each exact.
- **Inertia from the shape, about the transform's origin**
  (`solver/inertia.rs`): `b2ComputeCapsuleMass`, and `b2ComputePolygonMass`
  moved to the origin by the parallel axis theorem (a rounded polygon is
  approximated by pushing its corners out, as there). A body's mass sits at
  its transform's origin for every shape — a centre of mass offset would
  move every anchor in the solver — so a dynamic polygon is drawn around its
  origin; a static one can sit anywhere.
- **A character grows round** (`character::inflated`): a circle, a capsule
  and a polygon by their radius plus the skin, which is exactly the
  Minkowski sum; a box keeps growing square, so a box character stands on a
  ledge's very edge as before. A capsule character crosses a floor of tiles
  without a step: its rounded bottom meets no corner as a wall.
- **Particles see boxes and circles**, CPU and GPU alike: a capsule is
  exactly its middle box and two caps, a polygon the turned box around its
  points — the one shape that is not a union of the two, and the corner too
  square is the visible cost.
- **The inspector** has a Collider section: the kind (switching keeps about
  the same size), the sizes, a polygon's points (an edit that would make it
  concave stops at the last convex outline, so a point never vanishes under
  the pointer), add and remove, and Fit to sprite. The viewport draws every
  shape through `debug::draw`.

Rejected: **`center_offset` on the capsule** — no other shape has one, and
the transform is where a shape sits; **a `Vec` of points** — an allocation
per collider clone and `Collider` no longer `Copy`; **folding boxes into
the polygon code** — measured above; **GJK/EPA for the manifold** — it gives
one point and a manifold still has to be clipped, as before; **exact swept
SAT for polygons** — it does not extend to rounded shapes, and conservative
advancement is the time of impact the next stage needs anyway.

Pinned by `fanalor-scene`'s `collider/tests.rs`, `collider/polygon.rs`
(hulled in any order, collinear and inner points dropped, eight enforced,
`enclosing` covering a circle within 12 %, RON as a list, a file of no
polygon an error) and `world_shape.rs` (a capsule's outline); physics'
`narrow/polygon.rs` (two points on a polygon floor, the box agreement, a
rounded polygon's separation and midpoint, corner on corner, a capsule lying
and standing, far from the origin), `narrow/round.rs`, `narrow/capsule.rs`,
`geometry/` (segments, GJK), `solver/inertia.rs`, and `tests/shapes.rs`:
every query for every shape and every shape cast at every shape, a capsule
cast onto a turned polygon, a cast from inside and a slide along a touch, a
ray on a cap, a hexagon stack and two lying capsules settling asleep, a
hexagon rolling down a slope, a capsule character up a polygon slope and
across tiles, a polygon sensor and a one-way polygon.

### A fast body is stopped ahead of the solve, and swept after it

Stage 75b. A step collides once, at the poses it starts from, then moves
every body by its solved velocity, so a body crossing more than its own
size in a step can begin on one side of a wall and end on the other with no
contact ever found. `continuous` (physics) closes that, on by default
(`SolverParams::continuous`), with Box2D v3's split: a **fast** body — one
moving more than half its thinnest extent in a step (`b2ComputeShapeExtent`,
Box2D's safety factor) — is swept against **static** geometry, and a
`RigidBody::bullet` (`#[serde(default)]`) against kinematic and dynamic
bodies too, never against another bullet.

- **Two passes, as Box2D's speculative contacts and its time of impact.**
  Before the solve, each awake fast body's predicted move (velocity plus a
  step of gravity) is swept, and what it would meet is handed to the solver
  as a *speculative* contact: the pair's manifold measured as though both
  shapes were grown by half the gap (`narrow::speculative`, the hull code
  with the radii raised and the separations given back), so it has the
  right features and positive separations. The solver already let a
  positive separation close exactly and no further — a rigid stop, in the
  step it happens, with restitution and friction as any contact has. After
  the solve, each fast body's actual move is swept again, and one that
  still meets something — knocked off its predicted path, or turning — is
  moved back to the time of impact a hair short of it, velocity kept; the
  next step's speculative contact stops it.
- **Why not stop at the time of impact and leave the next step's overlap to
  it.** Tried first: an overlap is a soft contact, and at 300 units a second
  the soft push lets the body sink half a tenth-thick floor in a sub-step —
  past the middle, the floor's far face is nearer and the body goes through.
  The speculative contact is rigid; an overlap never forms.
- **The time of impact is conservative advancement with the turn bounded**
  (`continuous/toi.rs`, Mirtich's method, which Box2D's started from):
  advance by the gap over the move's length plus its turn times the shape's
  reach, so no point of the shape covers the gap in that time and the walk
  cannot pass through. A shape overlapping at the start is left to the
  contacts; one within reach is met only if it is moving in. A bullet's
  sweep against a moving body uses the move relative to it before the solve,
  and its end pose after.
- **Filters as contacts have them**: collision layers, sensors (never
  targets), the pairs a joint keeps apart, and one-way colliders — met only
  from the solid side and never while letting the pair through.
- **Speculative contacts are solved, not reported**: a contact about to
  happen is not one yet, so they reach neither `contacts()` nor events.
- **The cost** is a length against an extent for every awake body, and the
  sweeps for the fast few. `examples/stress.rs` runs every scene with it on
  and off: the level and the pyramid are the same within this machine's
  noise, and a hundred balls fired at a thin wall, every one fast, cost
  about 0.05 ms a step.

Rejected: **speculative margins on every contact** — Box2D v3's first line of
defence, but here the narrow phase reports overlaps only, and "touching is
not a contact" is what events, sensors and one-way passes rest on; the
speculative contact is confined to the fast bodies that need it; **bullets
by default** — every fast body against every moving one is the n² the split
exists to avoid; **sub-stepping the whole world at the time of impact** —
Box2D v2's, and the reason v3 dropped it: one fast body re-solves
everything; **a step-length cap on velocity** — hides the bug rather than
solving it.

Pinned by `continuous/toi.rs` (a box at a thin wall where its face reaches
it, a spinning bar stopped just short by its end, away and short of it
nothing, an overlap left alone) and `tests/continuous.rs`: a box, a circle,
a capsule and a polygon at 200 units a second never past a wall a tenth
thick; with it off the circle tunnels; a fast bouncing ball comes back; a
300-unit fall lands on a thin floor; a bar spinning at 60 rad/s neither
passes nor sinks into a wall; a bullet stopped by a thin dynamic plank
(pushing it) and a plain body passing it; a one-way platform catching a
fast fall and letting a fast rise through; a wall on a layer the body does
not see passed.

### One-way colliders remember what they let through; floors carry by pose

Stage 68. `OneWay { direction, arc }` (scene) makes a collider solid only to
what meets it from `direction` — in its own frame, so it turns with it —
within `arc`. Unity's `PlatformEffector2D`, Godot's one-way collision.

- **The step keeps a memory** (`OneWayPasses`, physics, beside the sleep
  state in `PhysicsWorld`): an overlap whose normal does not face the solid
  side is a pass, not a contact, and the pair stays a pass every step until
  it stops overlapping. Without it a body rising through a platform is
  caught the step its overlap's normal first turns up — halfway — and popped
  onto the top; a stateless depth threshold instead would be a number tied
  to speed and step rate. Unity's effector and Box2D's one-way sample keep
  the same state. `step` (stateless) starts it empty each call.
- **Casts** meet a one-way collider only when the face met admits the
  direction and the shape is not already partly through it, so a character
  jumps up through, walks through from the side, and lands on top. Rays,
  points and box overlaps still find it: they ask what is there.
- Dropping through is the game's: clear the platform's layer from the
  character's mask for a moment.

**Moving floors carry characters by their pose, not their velocity**:
`CharacterContact` keeps the floor's position and turn when it was stood
on, and the next `move_and_slide` first moves the character by however far
that floor has moved and turned since (`character/carry.rs`), outright — a
wall it is carried into is pushed out of by the move that follows. A
platform moved by a kinematic body, an animation clip or the game's code
carries the same; Godot's velocity-based carry misses the last two.
`platform_velocity` is what a game adds to a jump off one.

**A turning floor turns the character too, when it asks**
(`CharacterBody2D::carry_rotation`, stage 123, off by default): the carry's
turn since the floor was stood on is added to the character's own
`Transform` rotation before the move, so the move casts the turned shape
and an edge turned into the floor is pushed out of as any overlap. The
turn is taken the short way round, in (−π, π]: a floor whose rotation
crosses from π to −π turned a little, and its rider with it. Off is
the default because the common character is a capsule kept upright; Godot
leaves the body's rotation alone, Unity's `CharacterController` cannot turn
at all. `up` stays the world's: a character turned by its floor still calls
what faces `up` a floor.

Rejected: **one-way as a collision-layer trick** — layers are symmetric;
**a carry by the floor's `RigidBody` velocity** — see above; **turning `up`
with the floor** — a floor tilted past `floor_max_angle` would still be one.

- **Not yet**: dynamic bodies riding animated (non-kinematic) platforms
  by friction.

Pinned by `tests/one_way.rs` (a body landing on a platform, one thrown up
from below passing through and landing on top, a solid one still stopping
it, a character jumping up through and standing, a character carried by a
platform moving, rising and turning, and nothing once it is gone),
`tests/character/turning.rs` (turned with a tilting lift only with
`carry_rotation`, carried round its centre either way, not turned once it
is gone, and turned the short way as the lift's rotation crosses π), the
cast's one-way test, and the component's format test. The `character`
example has a one-way ledge and a lift moved by `animations/lift.anim.ron`.

### A camera rig is two components, and references go through the registry

Stage 69. `CameraFollow2D` keeps an entity — usually a camera — on a
`target` (`SceneId`): `offset`, exponential `smoothing` (a rate, so the
frame rate does not change where it lands; zero snaps), a `dead_zone` the
target moves in freely, `look_ahead` seconds of the target's velocity, and
`bounds` its view (a `Camera`'s size and the frame's aspect) stays inside —
centred when the view is wider than them. `CameraShake` is Squirrel
Eiserloh's trauma model: `add_trauma`, linear `decay`, offset = trauma² ×
smooth noise (three incommensurate sines) × `max_offset`. Godot's `Camera2D`
smoothing, drag margins and limits; Cinemachine's dead zone and lookahead.

- **Components, not `Camera` fields**: a still camera is the common
  authored case, and any entity may follow (a light trailing the player).
- **Per frame, gated on the simulation** (`camera_rig::update`, after the
  tick and animations, before the audio whose listener rides the camera).
- **A shake never drifts the camera**: since stage 124 it moves the
  *view*, never the transform (below), so following works from the rest
  position. (Before, last frame's offset was taken off the transform and
  the new one added: an absolute writer — a tween, a clip — in between
  left the difference behind for good.) The first frame — and after
  `snap()` — lands on the target instead of travelling.
- A parented follower is placed in world space through its parent's matrix.
  A missing target holds it still and warns once.
- Runtime memory lives in a `pub state` field of a type with private fields
  (`FollowState`, `ShakeState`), as `Joint2D::impulses`: private fields on
  the component itself would forbid `..Default::default()` in a game.

**References between entities are registered, not special-cased.** A
component naming entities by `SceneId` implements `SceneRefs` and registers
with `ComponentRegistry::register_with_refs`; a prefab spawn, paste,
duplicate, prefab sync and Apply rewrite its ids through
`registry.remap_refs` / `rewrite_refs`. Before this, each of those named
`Joint2D`; the camera's target was the second caller, and a third
component would have been a fourth copy everywhere.

Rejected: **follow and shake on `Camera`** (above); **random-jump shake** —
a flicker, not a motion; **a dead zone in screen fractions** — Godot's
margins; world units are independent of the window and testable headless.

**The camera turns (stage 124).** `Camera2D` gains `rotation` (radians,
counter-clockwise, the view's; `0` upright, a non-finite one read as
upright): the view matrix turns back about the view's centre after moving
it to the origin, and `viewport_to_world` / `world_to_viewport` go through
the view's own axes, so picking inverts exactly what the matrix draws.
`camera::view` and `camera::shots` take the entity's own rotation
(`camera::placement`) — and its parents' too only with
`Camera::inherit_rotation` (default off, not written then; Godot's
`ignore_rotation` the other way up): a camera hung off a rolling ball or a
character turning with its floor stayed upright before views turned, and
still does unless asked. Scale is still read for nothing, a mirrored
camera turned rather than flipped. The turn is normalised into `-π..=π`
and snapped to exactly `0` within `camera::UPRIGHT` (1e-6), so a parent's
`0.3` under a child's `−0.3`, or a whole turn, is upright — and snaps. Godot's
`Camera2D.rotation` (with `ignore_rotation` off), Unity's orthographic
camera turned about its view axis; Bevy's 2D camera is its transform, turn
and all. One field on `Camera2D`, not a second camera type: the turn is
part of where a 2D view is, and every caller that never turns pays nothing.

- **What a turned view sees is the box around its turned rect**
  (`Camera2D::visible_bounds`; `corners` for the rect itself). Every cull
  already took a world box — sprites and glyphs per quad, tile chunks,
  triangles, skinned meshes, particles in the batch, and lights by their
  reach — so they all take this one, through `Sheets::through(&view)`,
  which sets the parallax eye and the box together so no draw path can set
  one without the other. Conservative: at 45° the box holds corners the
  view does not show; a quad in them is drawn and clipped, as an
  oversized quad always was. The editor's grid covers the same box.
- **Pixel-perfect is off while turned** (`Shot::view`): a turned view's
  pixels do not run along the world's grid, so no sub-pixel shift lines
  them up, and a sprite seen turned is resampled whatever the camera does.
  The snap comes back the frame the camera is upright again. Godot's
  pixel snap has the same hole and leaves it.
- **Parallax turns with the world about the camera**: a layer's
  displacement stays a world-space translation by `camera × (1 − factor)`,
  and the view's turn applies to everything after it — so a sky pinned to
  the camera stays centred on screen and turns as the level does, the same
  turn for every layer. Godot's `Parallax2D` under a turned `Camera2D`
  behaves the same; turning a layer less than the world would be a second
  rotation nobody asked for.
- **Shots and split screen** turn per camera: each shot's view is its own
  camera's, so one player's camera can turn while the other's does not,
  and a render-texture camera turned draws its picture turned.
- **The editor's own camera stays upright** (no control turns it; Reset
  and prefab mode put it upright). The Game view shows a turned game
  camera turned, and leaving it puts the editor camera's own turn back
  (`View::set_mode` restores position, zoom and turn). The selected
  camera's rectangle is drawn turned (`Camera2D::corners`).

**A shake turns too, and shakes the view (stage 124).**
`CameraShake::max_angle` (radians, default `0`, not written when `0`) is
rotational trauma: `noise(t, 3.9) × max_angle × trauma²`, a third channel
of the same three-sine noise, phased off the offset's two. Eiserloh's talk
shakes the angle the same way; the default stays still because a turned
camera is a choice, not a default.

- **On the view, not the transform** — Cinemachine's noise, a step after
  the camera is placed. `shake::update` only works out this frame's
  offset and angle (`applied_offset` / `applied_angle`), and
  `camera::eye` — what `camera::view` and `camera::shots` place a view by
  — adds them to `placement`: the offset along the view's own axes, the
  angle to its turn. Nothing writes the transform, so an absolute writer
  (a tween or clip on the rotation) rests exactly where it wrote and a
  relative one keeps all it added. The stage-69 take-off-and-put-back
  could not tell the two apart.
- **What sees the shake**: everything drawn through the view — culling,
  parallax, lighting, picking through it, the editor's camera rectangle.
  **What does not**: the follower (it moves the rest position), the
  transform's readers (physics, replication, a game reading the camera's
  position) and the **audio listener**, which rides the transform — ears
  steady while the picture shakes, as the shake is a picture effect and a
  panning that jitters with it would only be noise.
- **A shake needs a camera** on its entity now: without a view there is
  nothing to shake (before, any entity's transform shook; no shipped scene
  shook anything else).

**Several targets are framed (stage 124).** `CameraFollow2D::targets`
(not written when empty) frames with `target`: the follower aims at the
middle of the box around every one of them (`group()`: `target`, then
`targets`, each once), and the dead zone, look-ahead and bounds work on
that middle as they did on one target. `FollowZoom` (`zoom: Option`, not
written when `None`) eases the camera's `size` — at the follower's
smoothing, first frame snapping — to the size that shows the box plus
`margin` on each side, through the camera's aspect and turn, within
`min_size..=max_size` (either way round, inside `Camera`'s limits).
Cinemachine's Target Group under a Framing Transposer with group framing;
Godot has none built in.

- **`target` stays, `targets` is added**: no migration — every older file
  reads as a group of one and writes back the same, and the common single
  target stays one field in a file. `CameraFollow2D::framing(ids)` builds a
  group. `SceneRefs` remaps all of them, so a copied group follows the
  copies.
- **No weights or radii** per member (Cinemachine has both): a margin
  covers the targets' size for a 2D group, and a weighted middle can come
  when a game asks.
- **A member that is gone drops out of the box**; a change in who is
  present moves the middle without a velocity, so the lead does not jump.
  Each missing id is said once — `debug` while others remain (an enemy
  killed is how a group shrinks), `warn` when none is left and the
  follower holds still, as one missing target always did.
- **The bounds take the turned view's box**, so a turned camera's view
  stays inside them too; the zoom fits the box seen along the turned
  view's axes. The dead zone, offset and bounds stay **world-aligned** on
  a turned camera (they are boxes in the level, as authored); only what
  the view shows turns.
- **Each camera's own aspect**: the fit and the bounds use what the
  camera draws into (`camera::aspect`, as `Shot::view` draws it) — its
  render texture's shape, or its viewport's share of the screen — not the
  window's, so a split-screen half or a minimap frames right.
  `camera_rig::update` takes the screen's aspect and the textures.
- **The fit makes room for the slack**: the box is grown by the dead zone
  and `|offset|`, since the camera may sit that far off the group's
  middle, so a fitted member stays on screen wherever the dead zone lets
  the camera rest. The lead is not included: it is a passing motion, and
  growing by it would pump the zoom with the group's speed.
- **A follower naming itself** is left out of its group, with its own
  warning, once — not "missing".
- **Editor overlay** (`view/follow.rs`): the selected follower's dead zone
  — around where it rests, less its offset, so the box is where the
  *target* moves freely — its bounds, and with more than one target the
  group's box with the zoom's margin. The inspector lists the group
  (add, remove), the zoom (margin, sizes) and the shake's `max angle`
  (degrees, `ui.drag_angle`).

- **Not yet**: a screen-aligned marquee through a turned Game view (the box
  is a world box, drawn turned, taken as drawn); a control that turns the
  editor's own camera; the audio listener's ears do not turn with it (pan
  is on world x); per-member weights and radii in a group; a turned
  view's rect, rather than its box, for the follower's bounds.

Pinned by `camera_rig/tests.rs` (landing on the target and easing the same
at any frame rate, a dead zone held then left, bounds clamping a view and
centring one too big, a lead at half a second, a missing target holding, a
parented follower, a shake fading back to rest, a copied target remapped),
`camera_rig/group_tests.rs` (two targets framed at their middle and zoomed
in and out to the limits, the zoom eased, a despawned target dropped
without a lead jump and all gone holding, a turned camera zoomed to the
turned box, every target remapped, an old single-target file read and
written back unchanged), `camera_rig/shake_tests.rs` (a turning shake
moving the view and fading to rest with the transform untouched, an
absolute writer resting exactly and a relative one keeping what it added,
the offset along the turned view, none without `max_angle`),
`follow/zoom.rs`, `group_tests.rs` again (a left-half split-screen camera
fitting its half, the fit growing by the dead zone and offset, a follower
naming itself), `tests/camera_aspect.rs` (a render-texture camera zoomed
to its 4:1 texture, on a GPU), `camera/placement_tests.rs` (a click
through a turned camera picks the sprite drawn there and not the one an
upright view would; its own turn by default and its parents' with
`inherit_rotation`; cancelling and whole turns upright; a viewport's
aspect), `batch/cull_tests.rs` and `light/tests.rs` (a view at 45° keeping
a sprite and a light seen only because it is turned and leaving out one
past its box; a pinned parallax layer centred on a turned screen),
`camera/shots.rs` (a turned shot not snapped), `fanalor-render`'s
`camera/turned_tests.rs` (matrix, pick and draw agree turned; the box at
45°; upright unchanged to the bit) and the editor's `view/follow.rs` and
`view/overlay.rs`; and `app::camera_rig` (following only while the game
runs). The `character` example follows with all of it and shakes on a hard
landing.

### A state machine chooses the clip; the player plays it

Stage 70. A `StateMachine` (a `*.animator.ron` file) holds parameters
(`Float`, `Bool`, `Trigger`, each with a starting value), states (a name, an
`.anim.ron` clip, a speed) and transitions (`from` a state or any, `to`,
conditions `If`/`IfNot`/`Greater`/`Less`, an optional `exit_time` as a
fraction of the clip). An `Animator` component runs one: a game calls
`set_float`, `set_bool` and `trigger`, and `animator::evaluate` — once per
frame, before the players advance — moves it and has the entity's
`AnimationPlayer` play the new state's clip (adding a player if it has
none). Unity's `Animator` over an `AnimatorController`; Godot's
`AnimationTree` state machine.

- **Logic and playback stay apart**: the animator only picks; playing,
  looping and keys are the player's (stage 66). A flipbook is a clip with a
  `SpriteFrame` track, so states need no second kind of motion.
- **One transition per frame**, the first in file order whose conditions
  and exit time hold; an any-state transition never goes to the state it is
  in. A trigger stays set until a transition it lets through spends it, as
  Unity's do.
- **State by name**, not index, so a hot reload that reorders states keeps
  the entity where it was; a state that is gone restarts it at the start.
- **Loaded leniently**: a transition naming a missing state or parameter,
  or testing one as the wrong kind, is dropped with a warning; a duplicate
  state keeps the first; a file that will not read runs nothing.
- `AnimationClips` and `StateMachines` are one generic `RonStore<T:
  RonAsset>` (load, hot reload, atomic save); prefabs keep their own, being
  versioned and spawned.
- The browser lists `*.animator.ron` as `Animator`; the inspector edits an
  animator's machine and, while playing, its parameters.
- **Crossfades (stage 119)**: a transition's `duration` (seconds, `serde`
  default `0`, not written when `0`) is how long it fades; `0` cuts exactly
  as before, so every older file plays as it did. Per transition only, with
  no machine-wide default: one place to look — Unity's per-transition
  duration, Godot's per-transition `xfade_time`. The animator only asks
  (`AnimationPlayer::cross_fade`); the player mixes, through the keyframes
  blend. The state changes at once — conditions and exit times read the
  incoming state — and a transition taken mid-fade is an interrupt, which
  fades from the mix showing. Entering the start state (first frame, a
  reload that lost the state, a restart) cuts. A duration that is not a
  time of zero or more loads as a cut, with a warning.
- **Exit time counts loops** (stage 119): below `1.0` it is a point in each
  loop, as before (`0.5`: half way through any loop); from `1.0` up, on a
  clip that loops, a number of loops (`player.played() / length`: `2.5`
  waits for two loops and a half) — Unity's normalized time. On a clip
  that does not loop, anything from `1.0` up is its end (Unity keeps
  counting past the end of a clip played once; here it has ended, and
  waiting longer is a timer's job). A clip of no length has nothing to
  wait for: every exit time has been reached, looping or not. `1.0` on a
  looping clip used to never pass (the phase never reaches one); it is now
  one loop.
- **The inspector lists the machine's transitions** ("idle to run", "any to
  jump") with each one's fade in seconds, under a collapsed header. The
  edit is to the store (`StateMachines::get_mut`), seen by every animator
  running the machine at once, and written by **Save** or dropped by
  **Revert** — the timeline's clip precedent; whether it is edited is kept
  in egui's memory under the machine's path. The field has no upper
  bound: egui clamps the value a ranged `DragValue` is shown, so a cap
  would rewrite a long fade typed in the file just by being opened.
- **Save writes only what the inspector edits** (`StateMachines::save_edits`,
  stage 119's `save_durations` grown by trees): the store holds the machine
  *checked*, without the transitions, states and start loading dropped,
  and saving that would delete an author's typo'd work. So the file is read
  back as written (`RonStore::read_as_written`), each transition given the
  duration of the loaded one it became (`StateMachine::take_durations`,
  matched in order on from, to, conditions and exit time), each state —
  the first of its name, as the check keeps — the loaded one's tree
  (`take_trees`), and written (`RonStore::write`); a file that no longer
  reads is not written over. It writes pretty RON, so the file's comments
  go, as a clip's do.
- **Blend trees (stage 120)**: a state's motion is a `clip` or a `tree` —
  `Blend1D { parameter, children: [(threshold, clip)] }` or
  `Blend2D { x, y, children: [(position, clip)] }` — and `State::motion()`
  says which (a tree wins over a clip; an empty tree, or neither, plays
  nothing). Both fields are **written bare** (`animator/bare.rs`:
  `clip: Path("idle.anim.ron")`, `tree: Blend1D(...)`, either left out when
  absent) so every file from before reads unchanged and the new field reads
  the same way. Entering a tree state, the animator has the player
  `cross_fade_synced` the tree's clips at the weights its parameters give;
  every frame it stays, it writes the weights again (`tree.weights(input,
  set.weights_mut())`), so they follow the game with no transition; a tree
  whose clips changed under it (a reload, an inspector edit) has them
  swapped in keeping the phase. A player since told to play a clip of its
  own is left alone, as in a clip state. Exit times read the set's phase
  and loops. The playing and the mixing stay the keyframes layer's
  (`SyncedClips`, `blend`); the tree, its parameters and its geometry are
  the animator's (`animator/tree.rs`).
  - **1D** (`tree/line.rs`): the nearest thresholds at or below and at or
    above the input mix linearly; past the ends, the end child (clamped,
    no extrapolation); children at one threshold share its weight.
  - **2D** (`tree/plane.rs`): the children are **Delaunay-triangulated**
    (brute force: the triangles whose circumcircle holds no other child,
    accepted in index order unless they overlap one already taken, so four
    children on one circle split along one diagonal and the weights stay
    continuous) and an input inside a triangle mixes its corners by
    **barycentric** weights — at a child that child alone, on an edge its
    two ends. Outside the hull it is clamped to the nearest point on an
    edge and mixes that edge's two. One child plays alone; children all on
    a line blend as 1D along it — and a triangle thinner than `1e-4` of
    the children's spread counts as a line, since a sliver's weights swing
    from one side to the other across a hair of input; coincident children
    share. The geometry
    runs in `f64` in a frame scaled to the children's spread, so one
    epsilon serves any units. This is **Godot's `BlendSpace2D`** (auto
    triangles, barycentric) — which, for Unity's *simple directional*
    layout (an idle at the centre, one clip per direction), is exactly the
    fan of triangles Unity blends over; unlike Unity it needs no rule
    about one clip per direction and takes any layout. Unity's freeform
    modes (gradient bands) were not copied: they cost a pass over every
    pair of children per frame, and the triangle blend already gives
    "nearest clips win" for a 2D game's stick or aim.
  - **Lenient**, as the rest of the machine: a tree parameter that is not
    a float, or not a parameter, reads `0`; a child at a threshold or point
    that is not finite weighs nothing; an empty tree plays nothing;
    a state with both clip and tree plays the tree — each warned of at
    load, none removed, so a save writes them back as written. The weights
    never hold a NaN: a bad input reads as `0`, and every degenerate layout
    has a rule above.
  - **The inspector** lists each tree under **blend trees**: a combo box per
    parameter (the machine's floats; a name that is none of them is shown
    as written, not replaced), a row per child (threshold, or `x` and `y`,
    and the clip's path field — dropped from the browser or typed; its
    **Clear** takes the child out), and an **add** field that appends a
    child. Rows are keyed by index, so the path field (shared by every
    inspector path) keeps the value its text was seeded from and reseeds
    when the value moves under it — a row cleared above, a Revert, a hot
    reload — rather than showing, and then committing, a stale path. Edited in the store and saved by the same **Save**/**Revert** as
    the fades (`animator/edits.rs`).
  - Unity's blend tree, Godot's `BlendSpace1D`/`BlendSpace2D`; Bevy's
    `AnimationGraph` blends by weights a game writes, with no blend
    spaces — our animator is that game, writing the weights from its
    parameters.

- **Layers (stage 121)**: a machine's top-level `states`, `transitions`
  and `start` are **layer 0**; `layers: [...]` (optional, not written when
  empty, so every older file reads and writes unchanged) are machines of
  their own over it, bottom up — each a `name`, `weight` (default 1, not
  written at 1), `mask`, `blend` (`Override` default, not written),
  `start`, `states` and `transitions`, reading the machine's shared
  parameters. Unity's animator layers, on Unity's shape: one parameter
  set, a layer per body part or effect, each its own state machine.
  `animator::evaluate` steps layer 0, then each layer in order (so a
  trigger layer 0 spends is spent for the layers), through one stepping
  function over a `Graph` (a borrowed view of a layer's start, states and
  transitions; `animator/step.rs`, `graph.rs`). Each layer plays on the
  player's `PlayerLayer` of the same place, kept in step by
  `animator/layers.rs`: one per layer, the file's weight (or the game's,
  `Animator::set_layer_weight` — Unity's `SetLayerWeight` — kept by name
  until `restart`; of two layers of one name, the first's, as
  `layer_state` reads the first), mask and blend written each frame; a
  layer whose name moved in a reload starts over, one the machine lost is
  taken out and hands back what it wrote. The player remembers that an
  animator made its layers, and they are taken out (handing back) when
  the animator runs a machine without layers — a swap, as the inspector
  makes with a restart — runs none, or is removed; layers a game put on a
  player itself are its own and left alone. Each layer's state is by name, as layer 0's
  (`Animator::layer_state`). In a layer, **a state that plays nothing is
  the usual "empty" state** and is not warned of (Unity's empty state);
  in layer 0 it still is. Checked as layer 0 is, each against its own
  states (a transition naming another layer's state is dropped); a weight
  outside `0..=1` is warned of and clamped when played, kept as written.
  Saving writes the layers' weights, masks and blends, and every layer's
  fades and trees, matched by place onto the file as written
  (`take_layer_settings`, and `take_durations`/`take_trees` over every
  layer). The inspector lists **layers** — weight (a `DragValue` that
  does not clamp the value it is shown, so a 1.5 in the file stays until
  dragged), blend, and the mask as rows with **remove** and a box offering
  the named entities under the animator's — and the transitions and trees
  of every layer, each under its layer's name; while playing, each
  layer's state. The `character` example's machine has an additive
  `impact` layer: an empty `steady` state and a `squash` (`hero/land.
  anim.ron`, keyed as a change from no change) the game triggers on every
  landing, over the ground and air states.

Rejected: **blending in the animator** — the mix is the keyframes layer's,
which blend trees and layers reuse; **a machine-wide default duration** —
two places to look for one fade; **eased fade curves** — linear is what
Unity and Godot default to, and a curve can join later as a field;
**sub-state machines**; **a graph editor now** — the file is short and hot
reloads; **children each on their own clock** (stage 120) — a walk and a
run blended out of phase slide the feet, which is what sync is for;
**a `motion` enum field** in the file (`motion: Clip(...)`) — it would
break every older file, where two optional fields written bare break
none; **Unity's angle-sorted simple directional** — it is the Delaunay fan
for its own layouts and undefined for others, so the triangulation is the
general case at the same cost.

- **Not yet**: of layers: synced layers (Unity's, a layer reusing
  another's states with other clips), IK passes, a layer's own parameter
  set, a mask per property; a visual graph editor, interruption
  rules (Unity's interruption source and ordered interruption: here any
  transition may interrupt a fade), a fade's offset into the incoming clip;
  of blend trees: a tree as a tree's child (Unity's nested trees), a speed
  per child, Unity's freeform (gradient band) 2D modes, the outgoing
  tree's weights following the parameters through a fade (they hold),
  caching a 2D tree's triangulation (it is recomputed per evaluation —
  microseconds for the ten or so children a tree has; a machine-side cache
  when a tree grows), and a visual blend-space view in the inspector.

Pinned by `animator/tests.rs` (starting in the start state with a player
added, a float moving between states at a state's speed, a trigger spent
and an any-state transition not re-entering itself, exit times waiting for
a clip, a reload keeping a state or restarting without it, bad transitions
dropped, a broken file running nothing, the shipped machine reading whole
and crossfading every move) and `animator/tests/crossfade.rs` (a fade at
half way, a transition mid-fade fading from the mix, a duration of zero
cutting and not being written, a bad duration cutting, a machine reloaded
and an entity despawned mid-fade, an exit time counting loops, an exit
time above one on a clip played once and on one of no length) and
`animator/save.rs` (a save keeping what loading dropped, and writing an
edited tree) and `animator/tests/tree.rs` (a 1D tree's weights at, between
and outside its thresholds every frame; a 2D tree at a child, on an edge,
in a triangle and outside the hull; children in step and an exit time
counting a tree's loops; an empty tree warning and playing nothing; a tree
crossfading into a clip state and back; a reloaded tree's thresholds and
clips taken at once, in step; a parameter that is not a float reading 0; a
clip state written as it always was) and `animator/tests/layers.rs` (each
layer in its own state over layer 0's, a trigger spent and the wave masked
to the arm, an empty state playing nothing, an exit time back; a layer's
weight set by the game and forgotten by a restart; a reload that renames a
layer restarting it and one that drops them all handing back; a one-layer
file written without `layers` and read back equal, a layered one too; a
layer checked against its own states with its weight kept; a save writing
the edited weight, mask, blend and a layer's fade and keeping a typo; a
machine swapped for a one-layer one and an animator removed taking their
layers out, a game's own layer left; a weight by a shared name reaching
the first layer) and
`tree/line.rs`, `tree/plane.rs`
(the weights' edge cases: shared thresholds and points, a line, one child,
a square on one circle, numbers that are not finite), and
`keyframes/synced.rs`, `keyframes/tests/synced.rs` (the weight-averaged
length and phases, weights moving without the clock, a set played once
ending, a set faded into and out of).
The `character` example's ground state is a blend tree of idle, walk
(`hero/walk.anim.ron`, authored for it) and run by `speed` — the
character accelerates, so the mix passes through the walk — and its jump
and fall clips are crossfaded to and from it; its `impact` layer squashes
it on landing.

### Navigation is a grid baked from colliders, in a crate of its own

Stage 71. `fanalor-nav` (above physics and scene, below core, re-exported as
`fanalor_core::nav`) bakes a `NavGrid` — cells over a rectangle, free or
blocked — from the scene's static colliders, and finds paths through it.
Godot's `AStarGrid2D`, Unity's 2D grid pathfinding packages.

- **A grid, not a navigation mesh**: a 2D level is mostly a grid already
  (tiles), and a grid bakes from colliders with nothing but overlap tests. A
  mesh is a stage of its own when open levels need one.
- **Baked from colliders, so from tilemaps too**: a solid layer's generated
  boxes are colliders like any other. An obstacle is solid, on a layer the
  settings look at, and not moving — no rigid body or a static one, not a
  `CharacterBody2D`, not a sensor, not a one-way platform.
- **Grown by the agent** (`clearance`, its half size): a cell is blocked
  when an agent-sized box anywhere in it would overlap an obstacle, so a path
  through free cells is one the agent fits along. Each obstacle is tested
  only against the cells under its bounds, exactly, by the step's narrow
  phase: a turned box blocks what it covers, and touching is not blocking.
- **A\*** over 8 neighbours (or 4), never cutting a blocked corner, with the
  octile heuristic, so the path is a shortest one. A start or goal a little
  inside a blocked cell uses the nearest free cell within four.
  `find_path_closest` goes as near as it can when the goal is walled off.
- **Straightened by line of sight**: a waypoint the one before can see past
  is dropped, by Amanatides–Woo traversal that checks both cells beside a
  corner it crosses and ends at the segment's end even when rounding puts
  an end on an edge in the neighbouring cell (the tests caught that).
- **The game owns the grid** and rebakes it when its walls change
  (`set_blocked` for a door): navigation is a question asked, not a cost
  every frame pays. A `Path` hands out waypoints as the agent reaches them.
- In its own crate: physics answers what collides; how to get somewhere is
  AI, and a crate with code in it.

Rejected: **a navigation mesh now** (above); **baking every frame**;
**hierarchical or jump-point search** — a grid this size is fast with plain
A*, and they can come when a level is not.

- **Not yet**: per-cell costs (mud, water), a debug overlay of the grid in
  the editor, agents avoiding each other, links for jumps or doors.

Pinned by `grid/tests.rs` (cells a wall covers and not those it touches,
clearance growing it, a path round a wall straightened with every leg clear,
an unreachable goal with no path and a closest one, diagonals never cutting
a corner, moving bodies, characters and one-way platforms left out, baking
round everything, a start pressed into a wall, waypoints handed out in turn)
and `tests/tilemap.rs` (a solid layer's tiles blocking a grid a path goes
round). The `topdown` example's chaser finds its way through a room.

### Components are reachable by name, with templates

MCP M1a. `ComponentRegistry::save_one`, `load_one`,
`remove_one` and `normalize` are public: any tool reads or writes any
component by its registered name, as RON, without a function per type.
`register` now answers a `Registration` that takes `.with_template()` —
the type's `Default`, written as saved, answered by `template(name)` — and
`.with_refs()` (what `register_with_refs` is now shorthand for).
`describe()` lists every type with whether it names entities and whether it
has a template.

- **A template is opt-in per registration**, so a game type with no
  `Default` still registers. Every built-in has one but the structure
  components (`Parent`, `PrefabInstance`, `PrefabPart`), which a tool must
  not make up: a parent link is a reparent, a part is a prefab's.
- `Collider` gained a `Default` — a box the size of a default sprite, what
  the editor gives a spawned body.
- Templates stand in for reflection: an AI client learns a component's
  fields from its default value, in the same text it will hand back.
- **Fields by path (stage 125).** `save_tree` / `load_tree` answer any
  registered component as a `SerialTree` — its `Serialize` calls recorded
  with every name serde gives, replayed into RON byte for byte — which
  `differences`, `find` and `put` address by a `TreePath` of `Field`,
  `Index`, `Variant`, `Inner` and `Key` steps (Unity's property path). A
  `Variant` step matches only its own variant, so a circle's `radius` is
  never a capsule's. A field `skip_serializing_if` left out is *absent*,
  not nowhere: `put` adds it, or takes it out to bring the default back.
  What the inspector edits a selection through.

Pinned by `format/registry/tests.rs` (every built-in but structure has a
template that loads into an entity and saves back identical; `describe`
reports references; unknown names and structure answer no template; a game
type without a default registers).

### A headless session is the player without a window

MCP M1b. `fanalor_core::Headless` runs an `App` — built as a game builds it,
registry and ticks included — with no window and no device: `open(app,
scene)` loads a scene through the app's registry, `step(frames, delta)` runs
`App::advance` and the end of the frame's input as the window would,
`press`/`release(action)` drive an action through the first of its bindings
in the real input map, `entity_ron(id)` writes an entity as a scene file
does, and `set_component(id, name, ron)` sets any registered component from
text (its handles resolved after).

- **Not a second loop**: every frame is `App::advance` — ticks, fixed steps,
  animators, players, camera rigs, prefab sync, scene requests — so a scene
  behaves headless as it does in the player. The window's start does the
  same device-free setup (`sync_all_instances`, slicings, faces, sounds, the
  input map, sorting layers); textures are not uploaded, nothing draws, the
  audio is the silent one.
- **Input through bindings**, not by writing action states: a fed action
  reaches a game exactly as a player's key would, dead zones and all.
- `App::default` has no gravity (`App::new` sets it); `Headless` is built
  from an `App::new`, as a game is.

Pinned by `app/headless/tests.rs` (the sandbox stepping and its bodies
falling; a component set from text, read back, and refused for bad text,
an unknown name or entity; a fed action moving an entity in a game's fixed
tick and stopping when let go; a missing scene an error).

### A screenshot is the editor's viewport draw, offscreen and read back

MCP M1c. `Headless::screenshot(width, height)` draws the world through the
scene's active camera — lit, graded, the HUD over it — into an offscreen
target and reads it back as RGBA (`Screenshot`, with `pixel`, `save_png`,
`png_bytes`).

- **One draw**: the world-to-target draw the editor's viewport did inline is
  `app::draw::world::WorldDraw`, used by the viewport and the screenshot
  alike, so the two cannot drift. (`draw.rs`'s helpers moved to
  `draw/parts.rs` first, move-only.)
- **A device without a window**: `GpuContext::headless` / `Renderer::headless`
  — no surface; the configuration still carries the format and size a
  window's would (`Bgra8UnormSrgb`, the common sRGB one), so every pipeline
  is built the same. `acquire` answers `None` without a surface. `None` on a
  machine with no adapter: `ScreenshotError::NoDevice`, and a run without
  pictures carries on.
- **`fanalor_render::read_rgba8`** is the readback, out of the tests:
  padded rows stepped over, BGRA swapped to RGBA, sRGB bytes as a screen
  shows them; a map that fails logs and answers black rather than panicking.
- The device and the texture store are made on the first shot and reused;
  the targets resize to each shot's size.
- **The HUD's controls need a screen.** A session without one
  (`Headless::with_screen`) leaves the controls alone, so a shot draws
  each button in its sprite's own colour, not its face — the platformer's
  white Save and Fullscreen buttons, their white labels lost on them, in
  the stage 130 dogfood pass. The MCP `run_scene` lays its HUD out on the
  shot's size, or on the window its app is made with
  (`WindowConfig::default()`) when no shot is asked for: a player always
  has a window to lay it out on (pinned by `fanalor-mcp`'s `tools/run.rs`
  test).

Pinned by `app/headless/tests.rs` (a red square in the middle of a 64×64
shot through a camera, the clear colour at the corner, PNG bytes, a second
shot at another size) and `fanalor-render/tests/headless_renderer.rs` (a
headless renderer with no surface clearing a target that reads back red).

### Logs are kept in a ring a run can read back

MCP M1d. `logging::init` installs a `Tee`: `env_logger` as before — the
terminal or `log.txt` — with every line it lets through also copied into a
ring of the last 4096 (`logging::capture`). A `LogCapture` is a cursor:
`drain()` answers the lines since it last read, oldest first, and `missed()`
how many fell out of the ring before it got to them. `Headless::take_logs`
is one, made when the session starts: what the engine said while it ran,
for a tool to hand back.

- One ring for the process, every thread's lines: a run's log is the
  engine's, not one thread's. Captures are cursors into it, so any number
  read without taking from each other.
- What reaches the ring is exactly what the logger prints — the same
  filter — so a warn-once latch still warns once.
- A game that installs its own logger captures nothing; said in the docs.

Pinned by `logging/capture.rs` (a line read once, the next one read after
it, a flood past the ring counted as missed) and `app/headless/tests.rs` (a
missing camera target's warning handed back by a session, once).

### The MCP server works on files, through the engine's own formats

MCP M2a–b. `fanalor-mcp` is a binary crate — `fanalor-mcp
--project <dir> [--assets <dir>]` — serving MCP over stdio with `rmcp` 3.11
(the official Rust SDK; `#[tool_router(router = …, vis = …)]` per group of
tools, added together, and `#[tool_handler(router = self.tool_router)]`,
checked in the vendored source). The log goes to stderr: stdout is the
protocol's.

- **Tools are plain functions** in `tools::*` over a `Project`, answering
  JSON or a `ToolError`; `server::*` only wraps them. An error is a tool
  error the client reads (`is_error`), never a protocol error or a crash.
- **Paths are asset paths**, checked by `AssetPath` (no `..`, no absolute
  path) and then canonicalised against the asset root, so a link out of it
  is refused too.
- **Entities are named** by id (the UUID `scene_read` gives) or by a path of
  names from a root (`"Player/Arm"`); a path two roots answer is refused,
  naming both ids.
- **Edits go through the engine**: load the scene into a `World` through the
  registry, edit, save atomically — or, on any failure, write nothing. A
  component is set from RON through `ComponentRegistry::load_one`, so a bad
  value is refused with the format's own message (a missing field, a span).
  Structure (`Parent`, the prefab links) is refused by name: reparenting has
  its own tool.
- Tools now: `components_list` (names, references, templates), `assets_list`,
  `scenes_list`, `scene_read`, `scene_create`, `entity_spawn`,
  `entity_delete`, `entity_reparent`, `entity_rename`, `component_set`,
  `component_remove`, `prefab_instantiate`, `asset_read`, `asset_write`,
  `run_scene`, `project_build`, `project_test`, `project_dist`. Usage and the
  `.mcp.json` example: `docs/MCP.md`.
- **`run_scene`** (M2c) runs a `Headless` session off the async runtime
  (`spawn_blocking`: an `App` is not `Send`, so it is made and dropped on the
  blocking thread) — frames, actions pressed and let go on their frames,
  then the reported entities as RON or where each named one ended up, the
  log's last 200 lines, and a screenshot as an MCP image block. No adapter
  is said in words, not failed.
- **`asset_write`** writes a RON asset only once it reads as what its name
  says — a scene (and its version), a clip, a state machine, an input map,
  an atlas (sliced), sorting layers (as RON) — atomically, and not over an
  existing file without `overwrite`. Binary assets are not written.
- **Project tools** (M2d) run cargo with arguments built from checked
  pieces — package names, a test filter that is not an option, a manifest
  inside the project — never a client's command line.
- **Engine components only.** The server knows the engine's registry; a
  game's own components are reached through a running editor built with
  them (M3), not by building the server against the game.

Pinned by `fanalor-mcp/tests/{discovery,scenes,run}.rs` — a real `rmcp` client
over an in-process pipe: the tool list, templates naming their fields,
assets and scenes listed, a scene read as entities, a path out of the
project refused; a scene made, filled from a template, renamed through a
name path, read back; five failing edits leaving the file byte-identical;
a subtree deleted and an entity freed to a root; a prefab placed and linked,
and refused into itself; a run whose bodies fall, with an image block; a run
reporting an entity in full and naming an unbound action; an asset written
only when it reads, never over a file or as a binary — and `project.rs` (a
link out of the asset root refused) and `tools/project.rs` (cargo arguments
from checked pieces).

### The editor opens any scene, and knows when it has unsaved changes

Stage 72. The editor works on one scene at a time — a `SceneDocument`: the
asset path it came from (`None` while untitled) and the history's position
when it was opened or saved. `scene_file::{new_scene, open, save, save_as}`
are the four operations, shared by the menu, the keys, the asset browser
(double-click) and the bridge; every one stops play first and replaces the
selection and history together.

- **Unsaved changes are the history's position, not a flag.** `History`
  numbers each entry as it is recorded (never reusing a number) and
  answers `position()` — the entry an undo would take back. The scene is
  dirty while that differs from the saved position. Godot's answer
  (`UndoRedo::get_version` against the saved version); Unity's
  `isDirty` flag would need every edit path to set it and could not tell
  that undoing back to the save makes the scene clean again. It holds
  because every scene edit already goes through the history.
- **Ask before letting a scene go.** New, Open (menu, browser, keys) and
  closing the window go through `scene_dialogs::request`: with unsaved
  changes it asks Save / Don't Save / Cancel; Save on an untitled scene
  names a file first and the waiting action runs after that save.
- **Closing is the UI's to agree to.** `App::with_close_guard` turns a
  close request into a question the UI answers (`UiFrame::close_requested`
  / `close` / `cancel_close`); without a UI a close is still immediate, so
  a guard can never trap a window. The title is requested the same way
  (`UiFrame::set_title`, applied after the layout and only when changed) —
  egui's viewport commands have the same shape, and the window stays
  `App`'s.
- **Pickers are the editor's own windows,** not native file dialogs: Open
  lists every scene under the asset root (`fanalor_assets::browse::find`,
  also what `scenes_list` in `fanalor-mcp` uses), Save As takes an asset
  path. A path outside the asset root cannot be typed at all, and no
  platform dialog crate (GTK on Linux) joins the build — the shape Godot
  chose for the same reason.
- **The bridge refuses to drop work.** `open` and `new` over unsaved
  changes are refused unless `discard_changes`: the person at the editor
  may be mid-edit. `save` takes an optional path (Save As); `status`
  reports the scene and `unsaved_changes`.

Pinned by `undo/history/tests.rs` (the position coming back with undo, a
new edit somewhere new), `document.rs`, `scene_file.rs` (scene paths),
`main.rs` (the command line), `app/window_requests.rs` (a guarded close
waiting for the UI, an unguarded one immediate, a guard with no UI not
trapping), `browse/find.rs`, `bridge/edits/tests.rs` (unsaved changes
kept unless dropped, clean again after undo) and `fanalor-mcp/tests/editor.rs`.

### The profiler records scopes per thread, and summarises them as a tree

Stage 73. `fanalor-profile` (standard library only, at the bottom of the
graph so any crate can time itself) records named scopes —
`let _scope = fanalor_profile::scope("solve");`, timed until dropped — and
counters (`count("contacts", n)`), frame by frame, into a ring of the last
600 frames. `Summary::of` turns a run of frames into the frame's time and a
tree of scopes by path (`update/physics/step/solve`): calls per frame,
average and worst milliseconds, own time (outside nested scopes).

- **Unity's markers, Godot's monitors.** Scopes are Unity's
  `ProfilerMarker.Auto()` — a named marker, a guard — and counters are
  Godot's monitors (entities, contacts). Bevy's `tracing` spans were the
  other option; a tracing subscriber is a framework to configure and its
  spans cost more than a timestamp pair, for a profile that wants frame
  times and a tree.
- **Per thread, no lock.** Each thread records into its own recorder and
  closes its own frames (`end_frame`, called by `App::update` and by
  `Headless::step`). An `App` lives on one thread, so its numbers are its
  thread's, and two Apps — parallel tests, two headless runs on the MCP
  server's blocking pool — never mix. The cost is that a scope on a worker
  thread is read by nobody; none of the frame's work runs on one today.
- **Off until asked for.** A disabled scope is a thread-local flag read.
  The editor's Profiler window starts recording when opened (as Unity's
  does); `editor_profile` starts it, waits for the frames and stops it
  again if it found it off; `run_scene` with `profile` records only its
  own run, on a cleared recorder.
- **What is timed now:** the frame (`update`: input, tick, animation,
  particles, audio, physics with each `step` and its `collide`, `islands`,
  `solve`, `settle`, asset reload; `draw`: ui, present or render) on the
  CPU, where `present` includes waiting for the display — and each render
  pass on the GPU (below).
- **GPU time per pass** (stage 74). `fanalor_render::GpuTimer` writes a
  timestamp into the encoder before and after each named pass
  (`CommandEncoder::write_timestamp`): every pass of the render graph by
  its name, plus `scene`, `normals`, `light layers`, `hud`, `overlay` and
  `egui`. When the encoder is finished the timestamps are resolved and
  copied into one of eight readback buffers, mapped after the submit and
  read with a non-blocking poll when they land — a frame or a few later,
  since the GPU runs behind; nothing ever waits for it. Timings arrive in
  the frame they land in (`fanalor_profile::gpu`) and summarise per pass
  (average, worst, samples). Timing needs `TIMESTAMP_QUERY` and
  `TIMESTAMP_QUERY_INSIDE_ENCODERS`, asked for when the adapter has both
  and never required; without them the timer times nothing. Encoder-level
  timestamps rather than `timestamp_writes` on each pass descriptor: one
  hook around a graph pass covers whatever it records, however many passes
  that is, without threading a query set through every pass's code — the
  shape of Bevy's render-graph diagnostics. A pass that turns out to draw
  nothing (normals in an unlit frame) reads as near zero rather than
  missing.
- **The tree is ordered as a tree**: a scope right after its parent,
  siblings in the order they first ran — first appearance alone would put
  a child first seen in a later frame (the first physics step) after
  unrelated scopes.

Pinned by `fanalor-profile`'s tests (nesting and depths, the history cap,
threads kept apart, the tree with own time and calls, a late child under
its parent), `app/headless/tests.rs` (a profiled session naming
`update/physics/step/solve` and counting entities and contacts),
`fanalor-mcp/tests/run.rs` (a profiled run, and none unless asked) and
`fanalor-mcp/tests/editor.rs` (recording until the frames are there, and
left off as found).

### The engine builds for the web; every asset read goes through one funnel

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

### A scene runs in a browser: one pack, an awaited renderer, an sRGB view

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

### In the browser, sound waits for a gesture and any game starts from its pack

The third web stage. The platformer example runs in a browser, is
walked by the keyboard and makes its coin's sound;
`crates/fanalor-player/web/test/play.mjs` checks it on WebGPU and WebGL2.

- **`fanalor_core::when_assets_ready(start)`** is how a game with its own
  `main` starts on both targets: at once natively; on the web after
  `game.pak` beside the page is fetched and mounted at
  `fanalor_assets::pack::PACK_ROOT`. Its error, or the fetch's, is logged and
  shown in the page's `#fanalor-status`. The player's web entry uses it too,
  so the fetch has one implementation. On the web
  `fanalor_assets::default_root()` is the pack's asset folder (`/game/assets`,
  `PACK_ASSETS`) — a pack's layout is fixed, so a game needs no root of its
  own. `cargo xtask pack` packs a game build like a scene build, and the page
  imports `game.js` (`wasm-bindgen --out-name game`) whichever binary it is.
- **Sound starts on the first key, click or touch.** Browsers keep an
  `AudioContext` suspended until the user interacts; only a call made while
  handling that interaction lifts it (Godot's and Unity's web exports wait for
  the same gesture). cpal's `wasm-bindgen` feature gives WebAudio as the
  device; `Output::open`'s `play` is refused quietly there, so `App` calls
  `Audio::resume` (→ `stream.play()`) from the first pressed key, button or
  touch (`app/web.rs`). It waits while there is no device yet: the page
  remembers the gesture, so a stream opened after it starts on its own.
  Natively `resume` is a no-op on a playing stream.
- **The canvas takes the keyboard** when the game starts (`focus_window`):
  a page's keys go to the focused element, and a canvas has none until
  clicked.
- **Gamepads** need nothing of ours: gilrs reads the browser's Gamepad API
  on wasm by itself.
- **Testing the gesture headless.** Headless Chromium ignores the autoplay
  policy (with or without `--autoplay-policy=user-gesture-required`) and
  reports user activation from the first load, so `play.mjs` applies the
  rule itself from an init script — a context made before the first trusted
  key or pointer starts suspended, and `resume` before one waits — and
  watches the samples cpal copies into each `AudioBuffer`. Without
  `Audio::resume` the test fails; with it the context runs and the coin's
  samples are not silent.

### A web build is a folder of four files, made by `cargo xtask dist --web`

The last web stage; how to use it is [WEB.md](WEB.md).

- **`dist --web`** builds the manifest's target — the player without
  `windowed`, or the game's own binary or example — for
  `wasm32-unknown-unknown` in release, runs `wasm-bindgen --target web
  --out-name game`, writes `index.html` (the player's
  `web/index.html`, titled after the game) and packs the manifest and assets
  (`pack.rs`) into `dist/<name>-web/`. The pack is the folder's mark, as
  `build.ron` is a native build's: `prepare_build_dir` empties nothing else.
  Godot's web export and Unity's WebGL build ship the same three things — a
  page, the wasm with its loader, the game's data.
- **The CLI is checked, not installed.** `wasm-bindgen`'s CLI must equal the
  crate's version in `Cargo.lock`; xtask reads both before the long build and
  names the `cargo install` line when they differ. Installing it from xtask
  would put a minutes-long compile behind a typo'd flag, and CI installs a
  prebuilt one (`taiki-e/install-action`).
- **No wasm-opt, no size profile.** The release wasm is about 13 MB, 4 MB
  gzipped, which hosts compress on the fly. Shrinking it (`opt-level = "z"`,
  LTO, `wasm-opt`) would change the native release too or add a tool; it waits
  for a game that needs a smaller download.
- **No threads**, so no `COOP`/`COEP` headers: any static host serves it.
  Threads on the web wait for a game that needs them.
- The web tests build through `dist --web`, so CI runs the command a person
  ships with; a `python3 -m http.server` of the folder runs the game.

### A running editor is driven through a bridge, not by speaking MCP

MCP M3. The editor, started with `--bridge [port]`, listens on
`127.0.0.1` (port 47810 unless given) for `fanalor-bridge` commands — one
JSON object per line, a `Request { id, command }` in and a
`Response { id, ok, error }` out. `fanalor-mcp`'s `editor_*` tools are its
client. Without the flag nothing is opened.

- **Split as the established bridges split.** The Unity and Godot MCP
  bridges put a small listener inside the editor (a package, an editor
  plugin) and the MCP server in a separate process that connects to it;
  the editor never links the protocol. Ours is the same shape, for the same
  reason and one more: the editor stays free of `rmcp` and `tokio`, and the
  bridge protocol is ours to keep small — a closed `Command` enum, not a
  general RPC — so it changes only when a tool needs it.
- **Applied in the frame, not on the socket's thread.** Each connection
  gets a thread that reads a line, queues it as a `Pending` and waits for
  its answer; `Editor::ui` polls the queue once a frame — after the history
  has watched, before any panel draws — and answers each request with what
  it did. A client's requests land one at a time, in order.
- **An AI edit is a person's edit.** Spawn, delete, reparent, rename and
  component set/remove go through `fanalor_scene::edit` — the same
  operations the file tools use — wrapped in `History::begin` /
  `commit_including`, one entry per call, labelled `AI: spawn`, `AI: set
  component`…: Ctrl+Z takes it back, and the Edit menu says what it would
  undo. A refused edit records nothing. Edits are refused while playing, as
  the inspector's are; reads answer the live world.
- **Play through the toolbar's paths.** `play`, `pause`, `step` (pauses
  first; 1–600 fixed steps) and `stop` (the authored scene back) call what
  the toolbar calls. Input while playing holds an action for N frames
  (`fanalor_core::input::HeldActions`, ticked in `App::update` and shared
  with `Headless` through `drive_action`), as a player would press it.
- **Seeing is the viewport as drawn.** `UiFrame::capture_viewport` reads
  back the graded viewport target — the scene lit and post-processed, no
  overlay — as a PNG, base64 in the answer and an image block in MCP.
- **Explicit, not a silent fallback.** The file tools and the `editor_*`
  tools are separate names rather than one set that falls back to files
  when no editor answers: a file written under an editor holding the same
  scene open would be overwritten by its next save. No editor is an
  answer naming the `--bridge` flag.
- **Local only.** Bound to loopback, and each peer is checked to be
  loopback all the same.

Pinned by `fanalor-bridge`'s `client.rs` and `protocol.rs` tests (a request
queued for the frame and its answer carried back, no editor listening an
error, every command reading back from its line),
`fanalor-core/src/input/drive.rs` (an action held its frames then let go,
held again restarting the count) and
`fanalor-editor/src/bridge/edits/tests.rs` (a spawn and a component set by
name path each one entry that undo restores; a refused edit records
nothing) and `fanalor-mcp/tests/editor.rs` (tools reach a stand-in editor
and carry its answers, the screenshot as an image block; no editor is an
answer naming the flag).

### The game is a crate the editor loads; its stamp decides whether it may

Stage 76. A game is a crate exposing one value through `fanalor_core::Game`:
`register` names its components, `start` comes before its first turn,
`update` and `fixed_update` are the two turns `with_update` and
`with_fixed_update` already gave closures. Its own binary links it and
hands it to `App::with_game`; the editor loads the same crate's `cdylib`
and runs a fresh one for every play. Fyrox's plugin model, the closest
engine to ours: Rust all the way, the editor hosts the game's code, a
shipped build links it statically. `games/platformer` is the first: a
`cdylib` + `rlib` library, a binary, and `scenes/platformer.ron`.

- **A game acts on the scene, not on entities it made.** The platformer
  finds its `Walker`, its `Coin`s (now with a `value`), its `Goal` (naming
  the next scene) and its `CoinCounter` by querying; the level is a scene
  file authored like any other. In the editor the scene is whatever the
  author made, and Play runs the game on it — the shape Unity's
  `MonoBehaviour`s and Godot's scripts have.
- **Two symbols** (`fanalor_core::export_game!`): `fanalor_game_stamp`, a C
  function answering a `#[repr(C)]` `Stamp`, and `fanalor_game_new`, a Rust
  function answering a `Box<dyn Game>` — called only once the stamp
  matches. Rust has no stable ABI, and the world is keyed by `TypeId`,
  which hashes the compiler, the crate metadata and every feature in: a
  library whose `Transform` has another `TypeId` would find no transforms,
  silently. So the stamp carries the plugin protocol's version, `rustc -V`
  (a build script of `fanalor-core`), the engine version, the profile, and a
  fingerprint of the `TypeId`s and layouts of the types a game shares with
  its host; `Stamp::check` names the first that differs — the compiler
  before the types it changes. A `TypeId` moves with the crate's metadata,
  not with a field added to the type, so every component the sample games
  read out of the world directly is hashed with its size and alignment too
  (stage 123, after a library built before `CharacterBody2D` grew three
  fields passed the check and read its walker through the old layout):
  `Transform`, `Sprite`, `RigidBody`, `Collider`, `Sensor`,
  `CharacterBody2D`, `CharacterContact`, `Camera`, `Name`, `Text`,
  `AudioSource`, `ParticleEmitter`, `PrefabInstance`, `PrefabPart` and
  `Tilemap`. A component a new game reads joins the list; a change that
  keeps a type's size (a field retyped to one as large) still passes, which
  is why the editor and the game are built in one command. In practice: build the editor and the game
  in **one** `cargo build -p fanalor-editor -p <game>`, so features unify.
  Each half otherwise carries its own copy of the engine, and that is
  sound exactly when the types are the same: `tests/plugin.rs` loads the
  library cargo built for the test run (which is why the crate has no
  dev-dependencies) and plays a level read by the host with it.
- **The library's `log` forwards to the host's** through one C function per
  record: a library carries its own `log`, with no logger in it, and a Rust
  trait object passed between two copies of the crate that defines it is
  not one.
- **Nothing of a library outlives it.** It is loaded from a copy (Windows
  will not let a build overwrite a loaded library; a loader asked twice for
  one path hands back the first load), and copies left by earlier
  processes are removed at the next load. A `GameLibrary` dropped as it is
  stays loaded for the rest of the process; only the unsafe `close` unloads
  it, and each game it made keeps it loaded until the game drops. The
  editor unloads by writing the scene out through the game's registry,
  `World::clear` — every entity and every storage, since a storage runs
  the code of the crate that created it — reading it back through the
  engine's (the game's components kept as unknowns), resetting both
  registries, and only then closing. Loading is the same rebuild the other
  way, and a scene the game's types refuse is read back as it was.
- **Where the game is**: `build.ron`'s `game.package`, its library beside
  the editor's executable — where the one `cargo build` puts both — or
  `--game` naming a library or a build manifest (`--game
  platformer.build.ron`). Game ▸ Reload / Unload; the menu says which is
  loaded, or why none could be.
- **The game's components in the inspector** (`inspector/game_components`):
  every registered name the engine does not have, edited as the RON a scene
  file holds and applied the moment it reads as the type, the reason shown
  while it does not — Godot's fallback for a type with no editor of its
  own; removed with ✕, added from its template.
- **Found on the way**: the asset watcher counted inotify's access events —
  every open and close of a read — as changes, so a reload read the file
  and raised another, for ever, and each reload synced prefab instances
  over their unsaved edits. A read is now no change (`tests/watch.rs`).

Not yet, and why: **the profiler inside a game** — the library's
`fanalor-profile` is its own copy, so its scopes are not in the editor's
profile; **a game's threads** — none may outlive its library, and nothing
here starts any.

Rejected: **an embedded language** (Lua, rhai) — two languages and a
doubled API, against the point of the engine; **wasm-hosted scripts**
(wasmtime) — heavy, no host inside a browser, a call boundary on every
tick; **the engine as one shared `dylib`** (Bevy's `dynamic_linking`) —
the game and the editor would share one copy, but only when built
together, which the stamp already requires, at the price of shipping the
toolchain's `libstd` beside the editor; **trusting a version string** —
two builds of one version with different features are different types.

Pinned by `fanalor-core`'s `game.rs` (a game registers and starts before its
first turn; hooks before the game; a Step steps it), `game/stamp.rs` (each
difference named, the compiler first), `game/plugin.rs` (a record crosses
as its level, target and text), `game/library.rs` (a missing library says
build it; a file that is no library is refused and leaves no copy),
`fanalor-ecs`'s `clear`, the editor's `game/project.rs`, `play.rs`'s tests
(a game component unknown and back; a scene the game cannot read left as
it was) and `inspector/game_components.rs`, and `games/platformer`'s
`tests/level.rs` and `tests/plugin.rs`. Checked by hand: the editor under
Xvfb with `--game platformer.build.ron --bridge`, the coins set to 5
through the bridge, Play, walked right — `Coins 5 / 15` — and Stop.

### A changed game is rebuilt and swapped in mid-play, through the registries

Stage 77. The editor watches the game crate named by the manifest
(`fanalor_core::game::watch`, found with `cargo metadata`), and a change to
a `.rs` file or the manifest — not under `target`, and not a read, which
inotify reports too — queues a build. The build runs off the frame
(`game::builder`, cargo's stderr read on its own thread); the old code keeps
running until it is done. A library that built is opened and installed
in place of the old one, mid-play too; a change made during a build queues
one more, so the last edit is the one built.

- **The swap is the scene's own round trip** (`game::swap::rebuild`): the
  world written out through the old library's registry, cleared — entities
  and storages — and read back through the new one's, then the old library
  closed. What survives is what a scene file keeps: every entity with a
  `SceneId` and its registered components, a body's velocity included.
  The play session goes on with a fresh game from the new library, whose
  `start` runs again. Fyrox reloads the same way, by serializing its scene
  across the swap; Unity's domain reload does too, and loses what it does
  not serialize, as this does.
- **State that must outlive an edit lives in a component.** The
  platformer's count moved from its `Platformer` struct to `CoinCounter
  { taken, total }`, which a save, a play snapshot and a reload all carry;
  `start` sets the total only on a counter that has none.
- **Built with the editor.** The build is `cargo build -p <game>` plus
  `-p fanalor-editor` when the editor is in the game's workspace, with the
  editor's profile: every dependency then resolves the features the
  running editor was built with, or the stamp would refuse the result.
  When only the game changed, cargo relinks nothing of the editor; an
  engine edit relinks it too, and the new library is refused by its stamp
  — on Windows the relink itself fails, a running executable being locked
  — and either way the editor says so and keeps the old code.
- **The game lives in the editor's workspace.** Found by the scratch-crate
  test: built from a workspace of its own, a game's engine crates came out
  with every flag the editor's had and other `-C metadata` — cargo hashes a
  path dependency by its path *from the workspace's root* — so other
  `TypeId`s, and the stamp refused it (`Mismatch::Types`, as it should).
  A game and the editor that plays it share one workspace; the template of
  78 puts the editor in the game's.
- **A failed build is shown, not hidden**: the Game menu says the old code
  runs and lists the compiler's errors with where they are
  (`builder::summary`), and the log has them. Game ▸ Rebuild builds on
  demand.
- **A scene the new types cannot read** — a component whose saved value
  the edited type no longer accepts — is read back through the old
  library's, which wrote it; the old game goes on and the menu says why.

Rejected: **patching code in place** (hot-patching functions, as
`hot-lib-reloader` or Live++ do) — the world would keep values of the old
types, whose layout the edit may have changed; the round trip through text
is the one migration that cannot misread a field; **reloading only between
plays** — the iteration loop this stage exists for is a level being played
while its code is edited; **building the game alone** — its dependencies
would resolve fewer features than the editor's, and every rebuild be
refused.

Pinned by `game/builder.rs` (a command that succeeds is built; one that
fails answers cargo's own words; the summary is the errors and where they
are), `game/watch.rs` (an edited source is a change; notes and build
output are not), the editor's `game/source.rs` (built with the editor when
they share a workspace; this workspace's platformer found by `cargo
metadata`), `games/platformer/tests/plugin.rs` (a reload mid-play keeps
the walker where it was and the count, and the new code walks it on) and
`tests/hot_reload.rs`, ignored by default for its build: a scratch crate
built, played, its tick's constant edited, the edit seen, rebuilt, swapped
in mid-play with its `Mover`'s distance carried across and the new speed
applied; then a broken edit that fails to build, names the error, and
leaves the last good code running. Checked by hand: the editor under Xvfb
playing the platformer, `WALK_SPEED` edited in `walker.rs`, rebuilt and
swapped in three seconds later, the walker at the new speed and the
counter as it was.

### A new game is a crate in the engine's workspace, made from a template

Stage 78. `cargo xtask new-game <name> [--title T]` writes
`games/<name>/`: `Cargo.toml` (`cdylib` + `rlib`, a `[[bin]]`, workspace
dependencies, no dev-dependencies), `src/lib.rs` (a `Game` moving a
`Player` component by the move actions, `export_game!`), `src/main.rs`
(through `when_assets_ready`, opening `scenes/main.ron`), `build.ron`
(`game: (package: …)`, its own `assets`), the first scene, a `README.md`,
and `tests/plugin.rs`, which loads the crate's own library as the editor
does and plays the scene headless with a key held. The engine's starting
assets are copied in: the input map and sorting layers the loop reads by
convention, the default font and its licence, a texture. It is formatted
after it is written, and refuses a folder that is there already.

- **In this workspace, not a project of its own** — the finding of 77: a
  game and the editor that plays it must share a workspace root, or every
  engine type has another `TypeId` and the stamp refuses the library.
  `games/*` is a member glob, so a new game builds at once with the editor
  beside it. A game in a repository of its own needs the editor built in
  that repository too — an editor launcher crate depending on the editor
  as a library, Fyrox's `editor` package — which is a stage of its own.
- **A game brings its assets.** `--game games/<name>/build.ron` makes the
  editor's asset root the folder that manifest names: the game's scenes,
  input map and sprites are the ones it opens and watches. `dist` and
  `dist --web` take the manifest as they are.
- **Names**: lowercase letters, digits and single dashes, starting with a
  letter; the type is the name in CamelCase (`space-trader` →
  `SpaceTrader`), refused where it would shadow a type the template uses
  (`game`, `tick`, `player`, `app`); the title is the name's words
  capitalised unless given.

CI generates `ci-game` and runs its tests and clippy (Linux), and builds
it for the web (the web job). Pinned by `xtask/src/new_game.rs` (a name
becomes a package, a crate, a type and a title; bad names refused; every
file filled in, the assets copied, the manifest planned by `dist` and
`dist --web` as it is, and never written over a game) and the editor's
`game/project.rs` (the asset root beside the manifest). Checked by hand: a
generated game played in the editor under Xvfb through the bridge.

### UI images are sprites; panels 9-slice and stack their children

Stage 79. A menu built from a skin sheet: panels and button faces that keep
a crisp frame at any size, and children laid out in rows and columns.

- **An image is a `Sprite` on a `UiRect`** — the plan's `UiImage`. A
  sprite already names a texture, a region or an atlas frame, carries a
  tint, resolves its handles on load and hot reload, and has an inspector
  with pickers; a second image type would have duplicated all of it for
  the same five fields. The world-only fields (pixels per unit, normal map,
  light layers) are ignored in screen space, as `Transform` is.
- **`UiSlice`** draws the element's sprite as nine pieces: corners at
  their own size, edges stretched along one axis, the middle along both
  (`center: false` leaves a frame around nothing). Borders are `Edges` in
  texels of the drawn frame, drawn at `scale` points per texel; borders
  wider than the rect shrink in proportion until they meet, as Unity's do;
  a mirrored sprite draws its right border on the left. On the element, as
  Godot's `NinePatchRect` margins, rather than on the image as Unity's
  sprite `border`: an atlas here is a list of frames with no per-image
  metadata, and one frame sliced two ways costs nothing this way. Without
  the frame's size in texels — no texture store, a missing frame — it is
  stretched whole. A linear sampler blends a border's last texel into the
  first pixels of the stretched piece next to it, as in every engine;
  skins pad their borders or use a nearest-filtered texture.
- **`UiStack`** places the `UiRect` children of its element one after
  another — `Row` left to right, `Column` top to bottom — `spacing` apart
  inside `padding`, the run justified `Start`/`Center`/`End` along the
  stack and each child aligned (or `Stretch`ed, the default as Godot's
  fill) across it. Godot's `BoxContainer`, Unity's layout groups. A child
  keeps the size its own `UiRect` resolves to in the padded box; its
  position is the stack's. Laid out inside `UiLayout::from_world`: the
  first child reached arranges the whole stack, since where one goes
  depends on the rest. Children past the end overflow rather than vanish.
- **Order is `UiRect::slot`**, then entity index. The hierarchy keeps no
  sibling order (a stored list was rejected for `Parent`), and a scene file
  writes entities in id order, so a menu's reading order has to be said.
  `0` is not written. Rejected: sibling order in `Parent` — it would change
  every scene and the hierarchy panel for one consumer; a list of ids on
  the stack — duplicate and prefab instancing remap `Parent`, not ids
  inside other components.
- **`UiButton::frames`** swaps the sprite's atlas frame by state — Unity's
  sprite-swap transition — frames of the button's own atlas, since a skin
  is one sheet. The tint still applies, so an image button keeps its
  colours white. `ButtonFrames::in_a_row(first)` is how a skin is cut.
- Inspector: *9-slice* and *Stack* sections with add and remove buttons,
  the state frames under the button's colours, the slot on a stacked
  child's rect. *Scene ▸ Spawn HUD column*: a centred panel that stacks.

Pinned by `ui/slice.rs` (nine pieces, corners at size, borders scaled by
points and pixels, borders that meet, no middle, mirroring, bad numbers),
`ui/stack/tests.rs` (columns and rows, slots over spawn order, centring
and end, grandchildren inside a stacked parent, overflow, a despawned
child), `ui/controls/tests.rs` (a frame per state, none without frames) and
`tests/headless_menu.rs`: a pause menu — a 9-sliced panel stacking a title
and three image buttons spawned out of order — written to a scene file and
read back, laid out in slot order, a click on a label clicking its button,
the arrow keys walking the column, and drawn on the GPU with the panel's
and buttons' frames 4 points thick and each button's middle its state's.
Checked by hand: the editor under Xvfb, a pause menu spawned through the
bridge with the coin sheet as its skin, drawn 9-sliced in slot order. That
check found the bridge's edits never looked up the handles of what they
wrote — a textured sprite spawned by a tool drew the placeholder, a text
nothing — so an applied edit now resolves the scene's assets.

### Sliders, toggles, text fields and scrolls share the buttons' focus

Stage 80. An options screen: a volume slider, a fullscreen toggle, a name
field and a list of saves that scrolls — by the mouse, the keyboard and a
pad.

- **`UiControls`** (was `UiButtons`) holds the one hover, press and focus
  every control shares, as Godot's viewport keeps one focus owner, and
  this frame's `clicked`, `changed` and `submitted`.
  `update(world, layout, fonts, &UiInput)` takes the pointer (with the
  wheel and Shift), the navigation and the typing; it stays a pure
  function in `fanalor-scene`. A control is a `UiButton` (a toggle is one),
  a `UiSlider` or a `UiTextField`; one with nothing drawn still takes the
  pointer — an invisible hit area — and a click on a child reaches the
  control above it.
- **`UiToggle`** rides on a `UiButton`, as Godot's `CheckBox` is a button
  in toggle mode: a click flips `on` and counts as a change; while on, the
  button's colour is multiplied by `on_tint`, and `on_frames` replaces its
  frames.
- **`UiSlider`**: `value` in `min..max`, snapped to `step`; a press or a
  drag along its rect sets it (a column rises from the bottom); while
  focused, the navigation along it steps it and across it moves the focus
  on, as Godot's sliders do. It draws nothing itself: children marked
  `UiSliderPart::Fill` stretch to the value and `Handle` sits on it, as
  Unity's `fillRect` and `handleRect` — any picture, 9-sliced or flat.
  Marker components rather than references: a `Parent` link is remapped
  on duplicate and prefab instancing, an id inside a component is not.
- **`UiTextField`** is Godot's `LineEdit`. The entity's `Text` is its
  style and the field writes what it shows into the text's content — the
  text, the IME composition at the caret, or the placeholder drawn at half
  alpha — so the font atlas prepares what is shown. Editing is in
  characters, never bytes: arrows, Home/End, Shift to select, Ctrl (Option
  on macOS) for words, Backspace/Delete, Ctrl+A, Enter to submit; a click
  places the caret and a drag selects. Control characters are left out:
  one line. The text scrolls sideways to keep the caret in the box and is
  cut to it; the caret is a whole-pixel bar, not blinking. Caret stops
  come from the face's metrics (`shape::caret_stops_at`), no glyph needed.
  No system clipboard in a game's text field yet: the runtime reaches none
  (only the editor does, through egui-winit).
- **Typing** is `Input::typing`: a key press's `text` (not with Ctrl or
  the logo key, not a control character) and the IME's `Commit` are typed;
  `Preedit` shows at the caret; editing keys count their repeats. The loop
  calls `set_ime_allowed(true)` only while a field has the focus — winit's
  own advice for games, since an allowed IME swallows keys while it
  composes — and puts the candidate window under the field. A game reading
  its own keys can check `tick.ui.editing(world)`.
- **`UiScroll`** shifts its UI descendants by `offset` and masks them to
  its rect. The mask is applied on the CPU: every UI quad is axis-aligned,
  so one cut to the mask with its UVs moved in proportion draws what a
  scissor would, without a draw call per mask (Godot's `clip_contents`
  scissors; Unity's `RectMask2D` clips in the shader). `UiLayout` records
  each element's clip, the nearest scroll above it and each scroll's
  content box; a masked-off part is not picked. The wheel scrolls the
  innermost scroll under the pointer; the focus moving to a control —
  by the navigation or `focus()` — scrolls every scroll above it just
  enough to show it, which is how keys and pads scroll; the offset stays
  between none and the content's reach, a stack's padding included.
- **Headless controls**: `Headless::with_screen(size)` lays the UI out
  windowless, and `input_mut()` feeds the cursor, buttons, wheel, keys,
  pad and typing as a window would.
- Editor: inspector sections for each, *Scroll children* on any UI
  element, and *Scene ▸ Spawn HUD toggle / slider / text field / scroll
  list*.

Rejected: **a widget tree with its own event loop** (egui, iced) — the
game's UI is entities the editor authors and scenes save; **an ECS
system per control with its own focus** — Godot and Unity both have one
focus per screen, and two focuses is a bug a pad finds at once.

Pinned by `ui/controls/tests.rs` and `controls/tests/widgets.rs`
(buttons; a toggle flipping and tinting; a slider dragged off its track
and stepped, passing the focus across; a field typed into, submitted and
left by a click elsewhere, keeping left and right; the wheel within the
content; the focus scrolling a list, a hidden row unclickable),
`text_field/tests.rs` (characters not bytes, selections, words, limits,
the composition until it commits), `text_field/view.rs` (scrolling to
the caret), `slider.rs`, `scroll.rs`, `layout/tests.rs` (a scroll moving
and masking, nested masks, a stack inside a scroll), `mesh/clip.rs`,
`mesh/tests.rs` (the caret after the text, the selection under it, a long
text scrolled and cut to its box, the faint placeholder), core's
`input/typing.rs`, and `fanalor-core/tests/ui_options.rs`: the options
screen by the mouse (slider pressed and dragged, toggle by its label,
the field clicked and typed in, the list wheeled and a row clicked), by
the keyboard (arrows and Enter through the default map, typing, the list
scrolling to the focus) and by a pad (D-pad and South). Checked by hand:
the player under Xvfb with `xdotool` — real X11 clicks, typing,
Backspace, Shift+Home, the toggle, the slider and the wheel.

### Text wraps at a width; keyed texts read the current language's table

Stage 81. A dialogue box whose words wrap to it, in the player's
language, switched while the game runs.

- **Wrapping is the layout's** (`fanalor_assets::fonts::layout`, with a
  `Wrap { max_width, line_spacing }` in pixels): greedy, as Godot's and
  Unity's are — as many words as fit, a break at the last space before
  the one that does not, the spaces at the break dropped; a word wider
  than the line breaks between characters rather than sticking out; `\n`
  still breaks. Line spacing scales the face's line height. Draw, pick and
  bounds all go through it, so a wrapped text is picked where it is drawn.
- **`Text::max_width`** (entity units; points on screen) and
  `line_spacing` — neither written when unset. In a `UiRect` the rect's
  width caps the wrap, so a large `max_width` means "wrap to the rect", as
  Godot's `autowrap` on a `Label`. A text field never wraps: one line.
- **`Text::key`**: a string-table key, Godot's auto-translate and Unity's
  localized string. The **`Locale`** (`fanalor-scene`) holds the current
  language and its table, `locale/<language>.ron`
  (`(version: 1, strings: {key: string})` — version 2 adds `fonts`, stage
  91 — read through the asset funnel,
  so the web bundle carries it), and writes each keyed text's string into
  its `content` every frame — after the tick, so a language switched or a
  text spawned shows the next draw, in the editor as in the game. A key
  the table lacks, or a language with no table, shows the key, logged
  once per key and language: a missing string is seen where it is
  missing. A saved table is read again while the game runs.
- **Where it is reached**: `App::with_language` (English otherwise),
  `tick.locale.set_language("es")`, `tick.locale.text(key)` for strings a
  game builds in code, `Headless::set_language`. Language names are file
  names: letters, digits, `-` and `_`.
- Inspector: *translated* with its key (the content then shown, not
  edited), *wrap* with its width, *line spacing*.

Rejected: **gettext / Fluent** — plural rules and arguments are worth
having, but a key-to-string table is what this stage's texts need, and
Fluent's syntax would be a second format beside RON; a string with
placeholders can be filled by the game from `text(key)` until a stage
needs more. **One file for all languages** (Godot's CSV) — one file per
language is what a translator is handed, and a language added is a file
added.

Pinned by `fonts/tests.rs` (words past the width break, the space at the
break dropped; a long word between characters; newlines and a wide width
unchanged; line spacing; bad widths wrap nothing), `locale/tests.rs`
(keys in the current language, a missing string and a missing table
showing keys, keyed texts following the language and plain ones not, a
saved table read again, a newer table refused) and
`fanalor-core/tests/dialogue.rs`: a dialogue box wrapped to 240 points,
clicked from English to Spanish by a button the game's tick answers —
the line re-wrapped within the box, a speaker name missing in Spanish
showing its key — and back from code.

### Tweens and timers are asked for in the tick and asked about after

Stage 82. A game moving a property to a value over time, or waiting for a
moment, from code — what a door sliding open or a power-up wearing off
needs, without authoring a clip.

- **`Tweens`** (`fanalor-scene`): `tick.tween(entity, property, to,
  seconds, ease)` over the `keyframes::Property` list clips already
  animate, with their `Ease`s — one code path writes a property for both.
  `tweens.then(previous, …)` chains a tween to start when another
  finishes, from where it left the property and with the rest of that
  frame; `cancel` stops one and its chain; `finished(id)` is true the
  frame it lands, exactly on its value. A second tween on the same
  property of the same entity takes it over (the newest target wins, as
  a retargeted move expects); a value of the wrong kind is refused,
  logged and finished at once so a chain behind it still runs.
- **`Timers`**: `tick.after(seconds, owner)` once, `tick.every(seconds,
  owner)` repeating; `timers.fired(id)` the frame one comes, `times(id)`
  how often in a long frame. Periods below a millisecond are raised to
  one, so a long frame cannot spin.
- **Asked about, not called back** — Godot's timers emit signals and
  Unity's `Invoke` names a method; here the tick checks, as it checks a
  click. A callback is the game's code held by the engine, and a game
  library reloaded mid-play (stage 77) must leave none of its code
  behind. Ids and values only.
- **Gone with their entity**: a tween's entity, a timer's owner, despawned
  — or replaced by a scene change or a reload's rebuild — drops it on the
  next step, and the chain behind a tween with it.
- Stepped once a frame, on the frame's delta, while the game simulates
  (an editor authoring moves nothing), before the tick: the tick reads
  this frame's finished tweens and fired timers.

Pinned by `tween/tests.rs` (moved and landed exactly; eased; a chain
started where the last left off with the spare time; a despawned
entity's tween and its chain stopped, not finished; a newer tween taking
a property over and leaving others; cancel; a wrong-kind value refused
with its chain still running; a missing component dropped), `timer.rs`
(once; repeating with a long frame counted; owners; a zero period
bounded) and `fanalor-core/tests/tweens.rs`: a tick fading a sprite out
while moving it right, then up in a chained tween, a timer at 0.75 s
despawning a second entity mid-shrink — its tween stopped and its own
timer never firing — and a repeating beat, all on the frames they are
due.

### A sprite material is a WGSL fragment function and its uniforms

Stage 83. A hit flash, an outline, a dissolve: a sprite or tile layer
drawn through a shader of the game's own, without the engine growing a
second sprite pass.

- **The asset**: `x.material.ron` — `(version: 1, shader:
  "materials/x.wgsl", uniforms: {"flash": Float(0.0), "tint":
  Color((1, 1, 1, 1))})` — naming a WGSL file that defines `fn
  fragment(in: Fragment) -> vec4<f32>`. The engine composes the whole
  shader around it (`fanalor_render::material::compose`): the sprite
  pipeline's camera (group 0) and texture (group 1, `albedo`,
  `albedo_sampler`), its vertex stage, `Fragment` (position, tint, UV),
  `sprite_color(in)` — what the plain shader would draw — and `struct
  Material` from the declared uniforms at group 2. Godot's
  `canvas_item` shader with the vertex stage fixed; Unity's sprite
  material. Uniform types are `f32`, `vec2` and `vec4`, laid out by
  WGSL's uniform rules in name order, at most 256 bytes.
- **Checked before compiled**: the composed source is parsed and
  validated with `wgpu::naga` when the material loads (since stage 138's
  review, also written as WebGL2's GLSL ES 300, and an `override`
  refused; and its pipeline drawn with only once the GPU, in an error
  scope, has taken it — see *A surface material may write its own
  `surface()`*), because `wgpu`
  reports a broken shader to an error scope, asynchronously, not to its
  caller. A material that will not read or validate is still a handle,
  its error logged once and shown in the inspector; its sprites draw
  plainly. Editing the `.wgsl` or the `.ron` reloads it.
- **On the entity**: `Sprite::material` / `Tilemap::material`, a
  `SpriteMaterial` — the path, and this entity's uniform values by name
  (`set("flash", Uniform::Float(1.0))` from a tick; a field per uniform in
  the inspector). The material is shared, the values are the entity's.
- **Batching**: each distinct (material revision, uniform block) is one
  `MaterialUse` in the batch; a range carries its index, so a run splits
  only where the material or its values change. A scene without materials
  batches exactly as before.
- **Drawing**: `MaterialBank` (render) compiles each material once per
  target format — keyed by its revision, so an edited material is a new
  pipeline and an old one is let go after unused frames — and uploads the
  frame's uniform blocks into one buffer, bound per range at a dynamic
  offset (strided by the device's `min_uniform_buffer_offset_alignment`).
  `MeshDraw::material` carries the pipeline and offset; the scene and UI
  passes switch pipelines only between runs that differ. Normals and
  light layers ignore materials: a material colours, lighting still
  multiplies. Screen-space sprites draw plainly.

Rejected: **a shader graph** — a node editor is a project of its own,
and WGSL is what the engine already speaks; **materials writing the
vertex stage** — a 2D sprite's corners are the batch's, and a vertex
shader per material would make every material a batch of its own;
**push constants for the uniforms** — not on WebGL2.

Pinned by `material/uniforms.rs` (layout order and alignment; overrides
of the right kind; too many or badly named uniforms refused),
`material/compose.rs` (a material composes valid; a broken one says what
and where), fanalor-assets' `materials/tests.rs` (loaded, composed, laid
out; a broken shader a handle with an error; the shader's edit reloads
the material naming it), `batch/material_tests.rs` (runs split only
where a material or its values change; no store, no materials, batched
as before), `fanalor-core/tests/materials.rs` (the shipped hit flash and
outline drawn through the engine's own frame, natively) and
`crates/fanalor-player/web/test/materials.mjs` (the same scene, built
with `dist --web`, on WebGPU and WebGL2, in CI).

### Several cameras draw a frame; one can draw into a texture

Stage 84. Two players on one screen, a minimap, pixel art that stays
crisp while the camera moves.

- **Which cameras draw** (`camera::shots`): every active camera, Unity's
  model — those with a `CameraTarget` first, then the screen's, each set
  by priority, lowest first, a later one over an earlier where viewports
  overlap. A screen camera wholly under a later full-screen one is left
  out, so a scene of several full-screen cameras draws only the highest,
  exactly as when one camera took the frame.
- **`Camera::viewport`**: a rectangle of the screen in fractions from its
  top-left (Unity's `rect`); `LEFT` and `RIGHT` split it for two players.
  Not written when full.
- **`CameraTarget`**: a camera drawing into a render texture instead —
  Unity's `targetTexture`, Godot's camera in a `SubViewport`. Its own
  component because `Camera` is `Copy` and a path is not. The texture is a
  `x.rendertexture.ron` (`(version: 1, width, height, nearest)`) that
  `Textures` loads like an image: its targets are made in the renderer's
  format, and a sprite or a HUD image naming the same file shows the
  picture (`Texture::of_target` shares the target's texture). Texture
  cameras draw first, so what shows them is this frame's; a camera never
  draws the sprite showing its own texture, since a texture cannot be
  sampled while drawn into. The editor draws render textures too, under
  its own camera.
- **The frame**: one plain full-screen camera keeps the direct path.
  Otherwise each shot is drawn through its own view, lighting (its
  ambient: `light::gather_through`) and grade into a target the size of
  its viewport — `render_scene` as the editor's view uses it — and
  `Renderer::composite` / `present_composite` lay the pictures on the
  output with the HUD over them, once. Each shot's batch is rebuilt for
  its view (culling and parallax are per camera); a shot's commands are
  submitted before the next's uniforms are written.
- **`Camera::pixel_perfect`** snaps the view so the target's pixel edges
  fall on the world's pixel grid (`Shot::view`): moved by under half a
  pixel, never scaled — and not at all while the camera is turned (stage
  124, under "A camera rig is two components"). With nearest filtering —
  `App::with_texture_filter(Filter::Nearest)`, the project's choice as
  Godot's `default_texture_filter` is — a sprite at whole texels lands
  texel for pixel.

Rejected: **scissoring one target per camera** — each camera's light
map, bloom and grade are its own, and the chain already draws a camera
into a target; **an integer-scaled low-resolution target for pixel
art** — a pixel-perfect view gives crisp texels at any window size,
and an upscaled target can come later as a camera option.

Pinned by `camera/shots.rs` (several full-screen cameras draw only the
highest; split halves both drawn, a texture camera first; unresolved and
inactive left out; pixel-perfect edges on whole pixels),
`camera/viewport.rs`, and `fanalor-core/tests/cameras.rs`: a split screen
— red on the left only, blue on the right only — with a minimap drawn
into a render texture and shown by a HUD image, both blocks in it; and a
pixel-perfect camera off the pixel grid whose every pixel over a 4 × 4
texture matches a reference worked out on the CPU, texel by texel.

### The editor snaps to a grid, shows its log, and edits project settings

Stage 85.

- **Grid snapping** (`snap.rs`, Edit ▸ Snap to grid): a move lands on the
  grid — absolute, so things line up with each other, as Unity's grid
  snapping does — a turn on multiples of `angle` degrees, a scale on
  multiples of `scale` (never on zero, a way in with no way out). Ctrl
  flips it for the drag. The grid is drawn under the gizmo while snapping
  is on, doubling its spacing when zoomed out so it never passes about a
  hundred lines a side. One function snaps the viewport's drags and the
  bridge's.
- **The Console** (Window ▸ Console): the engine's log ring (stage 70's
  capture), read each frame, kept to 2000 lines, filtered by level — the
  chosen one and louder — and by text over target and message, coloured
  by level, counts in the level buttons. Unity's Console, Godot's Output.
  The editor now starts the engine's logger (`logging::init`) rather than
  a bare `env_logger`: before, nothing it logged reached the ring.
- **Project Settings** (Window ▸ Project Settings): the input map, the
  sorting layers and `build.ron`, each edited as the RON file it is, and
  saved only if it reads — through the same parsers the engine and the
  player use (`ActionMap::from_ron`, `parse_sorting_layers`,
  `Manifest::from_ron`) — atomically, through a temporary file. The
  engine's watch reads the saved file back, so bindings and layers apply
  at once. Text rather than a form per file: the files are the truth, a
  form would be a second editor of each, and RON is what a person diffs.
- **The bridge** gains `Snap`, `Drag` (what a gizmo drag from one point
  to another does, snapped, one undo entry), `Console` (the window's
  filter) and `Settings` (read, or check and save).

Pinned by `snap.rs` (a move on the grid; off and Ctrl; turns and scales
on steps; a sparse grid however far out), `console.rs` (levels and text
filters), `project_settings.rs` (saved and read back; a file the engine
would not read refused and not written; `build.ron` beside the assets)
and `fanalor-editor/tests/bridge.rs`: the editor launched on a scratch
project under Xvfb and driven through its bridge — a snapped move and
turn and an unsnapped one, a missing texture's warning in the Console at
warn and not at error, a bad layers file refused and a good one saved
and read back live. In CI, on a software Vulkan driver.

### Touches are pointers; a virtual stick is a binding

Stage 86. The platformer played on a phone's browser.

- **`Input::touches`**: each finger's id, where it went down, where it is,
  and whether it went down or lifted this frame — kept to the end of the
  frame it lifts in, so a tap inside one frame is seen. From winit's
  `WindowEvent::Touch`, which its web backend raises for pointer events of
  type touch. Lost focus lifts every finger, as it releases every key.
- **A tap is a click**: while a finger is down, the first one drives the
  UI pointer — down when it touches, up when it lifts — so every control
  of stage 80 works by touch without knowing it.
- **`Binding::Touch(zone, dir)`**: a finger that went down in a zone of
  the screen (`Anywhere`, `LeftHalf`, `RightHalf`, `BottomLeft`,
  `BottomRight`) — `Hold` for an on-screen button, or a direction for a
  floating virtual stick whose strength is how far the finger has slid
  from where it went down, as a share of a radius (a twelfth of the
  screen's shorter side). Floating, as most mobile games' sticks are, so
  a thumb that lands off-centre still works; through the action map, so
  dead zones apply and a game reads `move_right` as it does from a key.
  The default map binds walking to `Touch(BottomLeft, …)` and jumping to
  `Touch(BottomRight, Hold)`; the platformer draws the two zones.
  `Input` knows the screen's size from the window each frame.
- The web page's canvas is `touch-action: none`: a finger on the game is
  not a scroll or a zoom of the page.

Pinned by `input/touch.rs` (down, moved, lifted over frames; a tap in one
frame; an unknown finger ignored), the touch bindings in `input/tests.rs`
(a slide's strength by how far, through the dead zone; a finger down
elsewhere drives nothing; a hold presses; read from a file),
`app/ui_input.rs` (a finger is the pointer, a tap a click) and
`crates/fanalor-player/web/test/touch.mjs`: the platformer built for the
web on a touch screen, a finger held and slid right on its stick through
Chromium's touch input, and the walker walking right — on WebGPU and
WebGL2, in CI.

### The guide is checked by running it; every public item is documented

Stage 87, version 0.1: a base is solid when someone else can use it.

- **`docs/guide/`**: seven chapters — install, a first scene, a first game
  crate, physics, UI, audio, export — written for someone who has not read
  this file. A shell block right under a `<!-- ci -->` line is a checked
  step: `cargo xtask guide` (`crates/xtask/src/guide.rs`) runs every such
  block, chapter by chapter in file order, with `bash -e` from the
  workspace root, and fails on the first that does. CI runs it in the web
  job (it needs the wasm target and `wasm-bindgen`): a game made with
  `new-game`, tested, and built with `dist --web` into a folder whose page,
  wasm and pack are checked to exist. Rust's doctests were the alternative
  and were rejected — the steps are shell, not Rust, and a guide's prose
  around them should read as a guide, not as a crate's API docs. Blocks
  without the mark (launching the editor, `apt-get`, a local server) are
  for the reader only: they need a display, root or a forever-running
  process. A guide that drifts from the tree now fails the build, which is
  the only thing that keeps one honest.
- **`#![warn(missing_docs)]`** on every library crate, with clippy's
  `-D warnings` making it an error: every public type, field, variant and
  function says what it is. The generated game's template carries it too,
  so a game started from it begins documented.
- **Two more sample games**, each a `new-game` crate grown, each with a
  headless `tests/level.rs` that plays it: `breakout` (a no-gravity ball
  with a bounce of one, bricks taken on `Touch::Began`, the paddle tilting
  the rebound, a lost ball served again) and `dodge` (rocks spawned by a
  timer that quickens, kinematic sensors, a tween fading the player out
  when hit). With the platformer they cover physics events, characters,
  timers, tweens and the HUD — what the guide points at for "more".
- **`CHANGELOG.md`** in Keep a Changelog form; the workspace is `0.1.0`.
  The `v0.1.0` tag belongs on `main` once this lands, not on a branch.

### Rebound controls are saved through the saves storage

Stage 88. A player's rebound keys survive a restart on every platform, the
web included: before, `ActionMap::save` wrote through `std::fs`, which a
browser does not have, while `Saves` already reached `localStorage`.

- **One storage seam** (`fanalor-core/src/storage.rs`, with `native.rs` and
  `web.rs` moved there from `saves/`): write whole (a temporary and a
  rename; one `localStorage` set), size, read, remove, list — by full
  path, so the folder rules stay in `saves::dir`. Three callers: save
  slots, the player's other files, and `ActionMap::save(path)`, which a
  tool uses to write the project's own map (kept for that; the editor's
  Project Settings writes text through its own atomic write).
- **The player's files beside the slots**: `Saves::write_text` /
  `read_text` / `remove_file` / `save_file::<T>` / `load_file::<T>`, under
  the slot rules made for a file name — `[A-Za-z0-9._-]`, no leading dot,
  at most 96 bytes, reads bounded at 16 MiB. One folder for everything a
  player owns, so `FANALOR_SAVE_DIR` moves all of it; a file not named
  `*.save.ron` is never listed as a slot.
- **Only what changed is kept** — Unity's binding overrides
  (`SaveBindingOverridesAsJson`), not Godot's whole `InputMap`: the App
  keeps the game's own map (`default_actions`: its file, or the map handed
  to `with_actions`), `ActionMap::overrides(defaults)` is the actions that
  differ, each whole, and `apply_overrides` lays them over the game's map,
  skipping actions the game no longer has. A whole map saved would freeze
  every default at the version the player first rebound in; a new action
  or a changed default must still reach them. The file
  (`controls.input.ron`, `PLAYER_CONTROLS`) is an input map of the current
  version, so it reads like one; with nothing changed it is removed.
- **From a tick**: `tick.save_controls()`, `tick.reset_controls()`,
  `tick.default_controls()`. **At start, and after every reload of the
  map**, the loop lays the saved controls over it (`App::use_actions`):
  natively in `finish_resume`, headless in `Headless::new`, on the web
  under `/<game>/saves/controls.input.ron`. A hot reload still discards
  unsaved runtime rebinds — the file is what the developer edits — but not
  saved ones. No folder (`App::default`) is no saved controls; a file that
  will not read is a warning and the game's own bindings stand.
- The platformer's F1-then-a-key rebinding of jump now saves.

Pinned by `saves/files.rs` (a file beside the slots, not a slot; a value
round trip; names that would leave the folder refused), `input/player.rs`
(only what changed; overrides skip actions the game lost; a round trip
through a temporary user folder; a broken file an error),
`app/tick_controls.rs` (a key rebound and saved in one headless session
drives jump in the next, and the old key does not; a reset saved leaves no
file) and `crates/fanalor-player/web/test/rebind.mjs`: the platformer built
for the web, jump rebound to J, the key read back from `localStorage`, the
page reloaded, and J jumps the walker while Space does not — on WebGPU and
WebGL2, in CI.

### A game's window requests are carried out between frames

Stage 89. `tick.window` (`fanalor-core/src/window/game_window.rs`,
`GameWindow`): how the window fills the screen (`Fullscreen::Windowed`,
`Borderless`, `Exclusive(VideoMode)`), its inner size, vsync, and the
monitors with their modes (`monitors()`, `monitor()`, `modes()`,
`Monitor::resolutions`, `best_mode`) — plain values in `window/display.rs`
a game can list, compare and save.

- **Requests, like scene changes**: `set_fullscreen`, `set_size`,
  `set_vsync` are kept until the frame is over and carried out after the
  present, before the next frame is asked for — Godot's
  `DisplayServer.window_set_mode` and Unity's `Screen.SetResolution` defer
  the same way, and for the same reason: a window resized inside the frame
  would resize the surface being drawn into. The last request of a kind
  wins. Reads (`fullscreen()`, `size()`, `vsync()`) are the window as the
  loop last saw it, so the frame after a request reads it granted.
- **One seam** (`window/seam.rs`, `WindowSeam`): what the loop needs of a
  window — abilities, what is shown, monitors, and the three changes. The
  real one is winit's window plus the renderer (`app/window_seam.rs`), the
  only place the requests meet the platform; a headless session has a
  pretend window that grants everything (`app/headless/window.rs`); tests
  drive the app's ticks against a fake (`window/fake.rs`) that writes down
  each call.
- **Fullscreen first, then the size**: a windowed size asked while
  fullscreen is kept and applied when the window is windowed again, so an
  options screen can set both in either order. Exclusive takes the window's
  monitor's mode that matches exactly, else the size at its highest
  refresh, else borderless (with a warning) — Wayland has none, nor the
  web. A zero size is refused.
- **Vsync is the surface's present mode**, in `fanalor-render`
  (`GpuContext::set_vsync` / `Renderer::set_vsync`, reconfiguring the
  surface): on is `Fifo`, which every surface has and which a context now
  starts with (before, the default config took the adapter's first listed
  mode); off is `AutoNoVsync` (immediate, else mailbox, else FIFO), so it
  can never fail. The platform layer asks; winit never meets wgpu.
- **The state is read every frame** before the ticks (`refresh_shown`):
  a platform can change it with no event — a browser granting fullscreen
  to a canvas already the size of the page sends no resize, and Escape
  leaves fullscreen behind the game's back. Monitors are re-read on start,
  resize, move and scale change, and after each request.
- **In the editor the requests are dropped**, logged once a frame they
  arrive: the editor's window is not the game's (Unity's
  `Screen.SetResolution` does nothing in its editor either).
- **On the web**: fullscreen is the canvas through the Fullscreen API
  (winit 0.30 calls `requestFullscreen` at once), which the browser grants
  only with transient activation — a key, click or touch in the last few
  seconds, which a tick reacting to one has; exclusive is borderless; the
  size is the page's and vsync the browser's (`abilities()` says so, and
  the requests are logged and dropped); no monitors are listed.
- The platformer goes fullscreen and back on F11 or its HUD's Fullscreen
  button.

Pinned by `window/display.rs` (resolutions listed once, largest first; the
best mode for a size), `window/game_window/tests.rs` (nothing until the
frame is over; exclusive and its fallback; a size kept while fullscreen and
applied on leaving; a size and vsync; a zero size refused; a page takes
only fullscreen; the editor drops them), `app/window_seam.rs` (every request
from a tick reaching the fake window between frames, each frame reading
what the last asked; the editor's window untouched),
`fanalor-render/tests/headless_vsync.rs` (vsync on from the start, off and
on by asking), the platformer's `tests/level.rs` (F11 headless) and
`crates/fanalor-player/web/test/fullscreen.mjs`: the platformer built for the
web, its Fullscreen button clicked, the canvas the page's fullscreen
element, clicked again and it is not — on WebGPU and WebGL2, in CI.

### The options screen is a prefab the engine's code fills by name

Stage 90. `assets/prefabs/options.prefab.ron` and `fanalor_core::options`:
a display row (windowed, fullscreen, exclusive where the monitor has
modes), a resolution slider, a vsync toggle, one volume slider per bus,
a scrolling list with one row per action to rebind, Reset controls and
Back — built from stage 80's controls only (stage 94 brings dropdowns,
tabs and a theme, and restyles it).

- **A prefab, not an engine-drawn dialog** — the shape of Unity's and
  Godot's sample options menus: a scene the game instances, a script
  behind it. `OptionsScreen::open(tick, &OptionsConfig)` spawns it,
  unlinks it from its file (a prefab sync must not put back the texts it
  writes), finds each part by its `Name` and fills the lists by stamping
  the prefab's own `Volume row` and `Binding row` once per bus and action
  with the new `Tick::duplicate` (the editor's duplicate: a prefab
  fragment spawned again, unlinked), then removes the templates and sizes a
  fixed list to its rows. Restyle anything, keep the names; a part
  missing is a warning and that row is left out. `update(tick)` each frame
  answers `Outcome::Open` or `Closed`; `close` saves and despawns.
- **Every change applies as it is made** — `tick.window` (from the next
  frame), the bus volume, the action map — **and is kept on close**:
  the controls through `tick.save_controls()` (stage 88's overrides), the
  rest as `Settings` (`options.settings.ron` beside the slots: fullscreen,
  windowed size, vsync, volume by bus; versioned, every field defaulted).
  `Settings::apply_saved(tick)` puts the display and volumes back from a
  game's `start`; the loop already laid the controls over the map. The
  screen opens on the game as it runs (the window's real state, the live
  volumes) plus the windowed size kept — F11 since the last save shows.
- **Rebinding**: a row clicked waits ("press a key… (Esc cancels)"); the
  next control pressed becomes the action's first binding *of its kind*
  (`ActionMap::assign`: keyboard and mouse, or gamepad — a row shows one of
  each, `Jump: Space / Pad South`), read from the frame after the click so
  the accept that started it is not taken. Unlike `rebind`, `assign`
  takes the control off no other action: binding jump to the key that
  walks would silently unbind walking. The clash is shown instead, on
  both rows and in a clash colour (`ActionMap::conflicts`, among the
  listed actions), for the player to resolve — Unity's rebinding sample
  and Godot's projects do the same. The cancel action is `ui_cancel`
  (Escape, a pad's East), new in the default map with `pause` (Escape,
  Start); it cannot be bound from the screen. `Binding` is `Display` now
  (`J`, `Up`, `Mouse Left`, `Pad South`).
- **Resolutions** are the window's monitor's modes, else the common 16:9
  sizes that fit on it, plus the size it starts at — smallest first, so
  the slider's right is bigger; none on the web ("set by the page"), where
  vsync reads "the browser's".
- The platformer pauses on Escape (`menu.rs`, `assets/prefabs/
  pause.prefab.ron`): Resume, Options; Back returns to the pause menu. The
  walker stands still under it. `cargo xtask new-game` copies the options
  prefab into a new game.

Pinned by `options/settings.rs` (a round trip; another version refused;
missing fields defaulted), `options/screen/labels.rs` (names as words; a
row with both kinds and its clash), `options/screen/display.rs` (modes,
else the common sizes; the display mode going round; no exclusive without
modes), `input/rebinding.rs` (assign by kind, no repeats, a clash kept and
reported), `input/label.rs`, `options/screen/tests.rs` (the shipped prefab
opened headless: a volume per bus and a row per action, the templates
gone; a rebound key shown, a clash coloured, Back saving both files;
Escape cancelling a rebind before closing; the display rows reaching the
window; a volume slider setting its bus) and the platformer's
`tests/options.rs`: Escape, Options, jump rebound to J, Back, Escape —
then a new headless session with the same player folder, where J jumps
and Space does not; and the level standing still under the pause menu.
### A long clip is streamed by its settings file, and music cross-fades at equal power

Stage 104. Before it every clip decoded whole at load (`clip.rs`): fine for a
coin, 23 MB a minute for 48 kHz stereo music.

**Where `stream` is decided: on the asset.** Unity makes it an `AudioClip`
import setting (Load Type: Streaming), Godot an `.import` setting of the
Ogg stream (with `loop` and `loop_offset` beside it), FMOD a flag when the
sound is created — all three on the sound, none on the thing playing it.
The `AudioSource` was the alternative and was rejected: two sources naming
one file would disagree about how it is stored, and a tick playing a handle
has no source at all. This engine has no import sidecars, so the settings
are an asset of their own, `*.clip.ron`, named wherever a sound is:

```ron
(version: 1, file: "audio/theme.ogg", stream: true, loop_start: 4.0, loop_end: Some(62.5))
```

`Clips::load` follows it to the sound — `stream: true` probes only the
header (`decode::probe`), otherwise decodes whole as before — and applies the
loop points either way (`Clip::with_loop`; a looping voice plays the intro
once, then `loop_start..loop_end`). A plain `.wav`/`.ogg` named directly is
what it always was. `is_clip` accepts the suffix, so the watcher, the asset
browser and a drop on the viewport treat it as a sound; editing the `.ogg`
reloads every settings clip naming it (`Clips::reload` now answers every
handle that changed).

**One `Clip` type, two representations**, Unity's shape: resident samples
or an `Arc<StreamSource>` (a path natively; the pack's bytes where one is
mounted, which on the web is always). Everything that plays a clip plays
either.

**Who decodes.** Each voice of a streamed clip gets its own `StreamDecoder`,
made and primed with 100 ms on the calling thread at `Audio::play`, feeding
a fixed `ring` of one second of samples (`stream::BUFFER`; 384 KB at 48 kHz
stereo). The ring is single-producer single-consumer over `AtomicU32` slots,
no `unsafe`, no lock, nothing allocated after it is made; the voice's
`StreamReader` keeps the two frames it interpolates between and pulls the
next as the cursor crosses one. The device callback only copies out of it.
Natively a `fanalor-stream` thread (`Streamer`) tops every ring up every
5 ms, asleep on a channel when nothing streams. `wasm32-unknown-unknown`
has no threads, so there the same `Pump` runs from `Audio::end_frame` once
a frame — the second of buffer covers a slow frame many times over. A
decoder that falls behind leaves silence, not a skip, and the count is
logged from the decoder's side (the callback cannot log). A stopped voice's
feed is retired to the main thread like its clip (`Retired`); its ring's
`closed` flag ends the decoder. Only the first two channels are queued —
all the mixer reads.

**Loop points are the decoder's job**, so the voice never sees a seam. At
`loop_end` (or the file's end) it seeks to 4096 frames before `loop_start`
with `SeekMode::Accurate`, resets the decoder and drops frames by packet
timestamp until `loop_start`: exact for WAV, and for Vorbis whose first
packet after a reset is silenced. A container that cannot seek is opened
again and decoded through. A loop that keeps turning back with nothing in
it (a header longer than the file) ends the stream rather than spinning.

**`tick.audio.play_music(handle, fade)`** makes a clip the music: looping,
on the `music` bus, cross-fading from the last one. `Ramp` gained a
`Curve`; `EqualPower` fades along `from·cos θ + to·sin θ`, so the outgoing
cosine and incoming sine have squared gains summing to one at every frame —
two linear halves are each −6 dB at the middle, a dip anyone hears.
`Command::Play/Fade/Stop` carry the curve. Naming the track already playing
keeps it (`Clip::same`, by pointer), so a tick may name its area's music
every frame. `stop_music`, `play_music_with` for other params.

Pinned by `stream/tests.rs` (every frame in order then the end; intro then
loop, with and without a loop end; one second of ring and no more; primed
before the voice starts; a dropped feed ends the decoder; the thread fills
it; an empty loop ends), `stream/ring.rs` (order, wrap, all-or-nothing
frames, two threads), `tests/streaming_memory.rs` (a counting allocator: a
three-minute 16 kHz stereo WAV — 23 MB resident — plays start to end
through the mixer with a 237 KB peak, asserted under 2 MB, and no silent
block), `mixer/tests.rs` (an equal-power cross-fade's two voices hold
`L² + R²` at one, ±0.1 %, every frame), `ramp.rs`, `audio/tests.rs` (the
commands a cross-fade sends; the same track kept), `clips/tests.rs` and
`clips/settings.rs` (streamed from disk or from a pack, resident with a
loop, broken settings silent, edits of either file reaching the clip).

### Buses carry effects in order, laid out by `default.buses.ron`

Stage 105. `bus.rs` said buses feeding buses would wait for "an effect to put
on a node"; now there are effects, and routing stays one level deep — every
bus feeds the master — because inserts on a bus need no graph.

**Inserts, then the fader**, a desk's channel strip and Unity's, Godot's and
Wwise's shape: a bus's voices are summed into the bus's own block, its
chain runs first to last, then its volume, then it joins the master; the
master's chain and volume run on the sum, then the limiter. Before this
stage each voice multiplied a copy of its bus's ramp and there were no
per-bus buffers; now the mixer works in `BLOCK`s of 256 frames with one
preallocated block per bus (32 × 256 × channels floats), so any buffer
length a host asks for is handled without growing anything. A bus is run
only when a voice is on it or it has effects — a delay's echoes and a
reverb's tail outlive the last voice — and a reverb's tail follows its
bus's fader.

**The effects** (`effect/`), each on the first two channels:

- `LowPass` / `HighPass`: an RBJ-cookbook biquad (Web Audio's
  `BiquadFilterNode` formulas), transposed direct form II, 12 dB/octave,
  cutoff clamped to 10 Hz..0.49·rate. Coefficients recomputed every 16
  frames while the cutoff or Q ramps.
- `Delay`: a line per side, `MAX_DELAY` (2 s) long whatever the time, so a
  time moved from a tick never allocates; fractional read (a moving time
  bends pitch like tape, no click); feedback capped at 0.95; `mix` is a
  dry/wet cross-fade.
- `Reverb`: Freeverb — 8 lowpass-feedback combs and 4 all-passes a side,
  Jezar's tunings scaled from 44.1 kHz to the device rate, 23-sample stereo
  spread; `room_size`, `damping`, `width`, `mix`.
- `Duck { by, depth, threshold, attack, release }`: the bus pulled to
  `1 − depth` while `by` is above `threshold`, along straight lines in gain,
  so it is fully down exactly `attack` after `by` sounds. Every bus's level
  (its voices' peak times its volume) is measured after all voices are
  summed and before any chain runs, so a duck hears its trigger in the same
  block whatever the bus order — no lag and no ordering rule. Activity is
  per block (5 ms at 48 kHz).

**Built on the main thread.** `EffectDesc` (serde) is the effect as a file
or a tick says it; `Effect::build` makes the running one at the device rate
on the calling thread, delay lines and combs included, and
`Command::SetBusEffects` sends the finished chain, at most `MAX_EFFECTS`
(8). The replaced chain comes back as `Retired::Effects` and is freed in
`end_frame`. `Audio` mirrors each bus's descriptions — for a settings
screen, and so a device opened late gets them (`replay_bus_effects`). An
effect with a `NaN` or negative number is left off with a warning; a merely
large one is clamped where used.

**Rampable from a tick like a volume**: `tick.audio.set_bus_param(bus,
effect, Param::Cutoff, 4000.0, over)` slides the effect at that index
(`Command::SetBusParam`, a `Ramp` per parameter; a duck's numbers move
along its own attack and release). It answers `false` for an effect or a
parameter that is not there, so a typo is told. `set_bus_effects` replaces
a chain; `fanalor_core::effect` re-exports the types for a game.

**Where bus config lives: `default.buses.ron`**, a new project file
beside `default.layers.ron` (version 1), Godot's `default_bus_layout.tres`
in shape — stage 23b had only code, because there was no settings file yet:

```ron
(version: 1, buses: [
    (name: "music", volume: 0.8, effects: [Duck(by: "dialogue", depth: 0.7)]),
    (name: "sfx", effects: [Reverb(room_size: 0.6, mix: 0.25)]),
])
```

`parse_bus_layout` checks it (version, a name twice, a bus ducked by itself,
effect numbers); `App` reads it at startup and on hot reload
(`app/bus_layout.rs`) and `Audio::apply_layout` applies it *additively*:
buses are registered by name and never renumbered, so voices already
playing stay on their bus and a table from `with_buses` keeps working; a bus
the previous layout set and the new one drops goes back to unity with no
effects. The editor's Project Settings gets an "Audio buses" tab (the same
check-then-save RON editor as the other files; the bridge's `settings` takes
`buses`), the asset browser lists it as `BusLayout`, and `new-game` copies
the shipped file.

Pinned by `effect/tests.rs`, all offline through the mixer at 48 kHz: a
1 kHz low-pass passes 200 Hz within 0.5 dB, is −3 dB ± 0.5 at the cutoff and
below −30 dB at 8 kHz (high-pass mirrored at 125 Hz); a cutoff ramped from
200 Hz to 18 kHz opens on a 4 kHz tone; a 0.25 s delay's echo peaks at
exactly frame 12 000 at half, the fed-back one at 24 000 at a quarter, with
silence between; a reverb's impulse tail falls over 40 dB in two seconds
and a bigger room rings over ten times longer; the tail follows the fader;
a 0.75-deep duck is at 0.625 half way through its 50 ms attack, at a quarter
exactly at its end, holds, and returns along its 200 ms release from the
first block the trigger is silent; effects on one bus leave another alone; a
replaced chain is retired. `tests/realtime_alloc.rs` counts allocations
around 200 renders with resident and streamed voices, every effect, a
moving parameter and a buffer that is not a whole number of blocks: zero.
`audio/tests.rs` (built and sent whole, the mirror, refused params,
layouts applied and undone), `layout.rs`, `app/bus_layout.rs` (the
conventional file, a broken one changing nothing, a reload, the shipped
file reads) and `project_settings.rs` (saved, refused when it would not mix).
### The network is a polled datagram transport, written in-house

Stage 111. A new crate, `fanalor-net`, owns every socket a game plays over.
One trait, `Transport`, moves datagrams of at most `MAX_DATAGRAM` (1200)
bytes: `update(now)` once a tick for the I/O that is neither a send nor a
receive (accepting, handshakes, flushes, releasing delayed datagrams),
`send(to, bytes)`, `recv()` drained until `None`, `reaches(address)` for
routing, and `take_closed`/`close` for transports with a stream per peer.
An `Address` names the transport kind as well as the peer (`Udp`,
`WebSocket`, `Memory`, and `Server` — the one peer a browser page dialled,
whose socket it never learns), so a UDP and a WebSocket peer on the same
`ip:port` are two peers.

- **Backends**: `UdpTransport` (`std::net::UdpSocket`, non-blocking);
  `WebSocketServer` and `WebSocketClient` natively, over `tungstenite`;
  `BrowserWebSocket` on wasm (`web-sys`'s `WebSocket`, its `onmessage`
  pushing into a queue the tick drains); `MemoryNetwork` endpoints in one
  process; `Conditioned<T>` wrapping any of them with seeded loss,
  latency, jitter (which reorders) and duplication; `MultiTransport` for a
  server on UDP and WebSockets at once, routing a send by address kind.
- **Polled, no runtime.** Godot's `PacketPeer.poll()` and renet's
  `update`/`send_packets` have the same shape; a browser can only call us
  back, and a tokio runtime (as `renet2`'s WebSocket and WebTransport
  servers need) would be a second scheduler beside the frame loop. The
  native WebSocket listener runs `tungstenite`'s handshakes on non-blocking
  streams and resumes them each update; only the native *client* uses a
  short-lived thread, because std has no non-blocking `connect` and a frame
  must not wait on one.
- **Unreliable by contract**, every backend: a full buffer or a stream
  still opening drops the datagram and answers `Ok`. Errors mean a wrong
  request (`TooLarge`, `Unreachable`) or a dead transport (`Closed`, `Io`).
  Over WebSockets nothing is lost, which makes stage 112's acks redundant
  there but harmless — one protocol over both.
- **Untrusted input is bounded at the transport.** UDP reads into a buffer
  one byte longer than the limit and drops a datagram that fills it (and
  skips Windows' ICMP resets), at most 256 skipped per call; WebSockets set
  `max_message_size` and `max_frame_size` to the datagram limit (a longer
  message ends the stream), a 256 KiB write buffer per stream, and cap
  streams (1024), half-open handshakes (64, 5 s each) and queued datagrams
  (8192) — `WebSocketLimits`.
- **Conditions are a wrapper, not a memory-network feature**, so the
  editor's network panel (stage 117) can put the same loss and latency on
  a real socket. Unity Transport's `SimulatorPipelineStage` and renet's
  conditioner sit in the same place. Applied on the way out; a bad link
  both ways wraps both ends.

**In-house, not `renet` or `laminar`.** Read from their sources (renet
2.0.1, laminar 0.5.0): renet's core is transport-agnostic and its channels
are good, but it has no unreliable-*sequenced* channel, its handshake lives
in `renet_netcode` (connect tokens from a matchmaker, UDP only), and a
browser needs the `renet2` fork's async servers. laminar binds and owns its
own `UdpSocket`, reaches the caller over `crossbeam` channels, is UDP only,
and drags `rand` 0.8 and `clap` 2. Either way the transports, the web path
and the handshake would be ours, and what is left — channels, acks,
fragmentation — is the part whose bounds on untrusted input we most want
to own and test (stage 112). CLAUDE.md's rule against framework crates
points the same way. `tungstenite` stays: it is a leaf (a protocol over any
`Read + Write`), and only `fanalor-net` may name it, as only `fanalor-core`
names `winit`.

Pinned by `fanalor-net/tests/udp.rs` (a client and server exchange
datagrams; a datagram one byte over the limit, sent raw, is dropped and the
next one arrives whole), `tests/websocket.rs` (an exchange; a closed client
reported and then unreachable; a hand-made client's over-long frame ending
its stream with nothing taken; a connection that never shakes hands timed
out while a real client still gets in), the unit tests of `memory.rs`,
`conditions.rs` (latency held to the millisecond, loss near its share and
counted, jitter reordering, duplicates, a seed replaying) and `multi.rs`,
and `crates/fanalor-player/web/test/net.mjs` in CI's web job: the wasm
`examples/web_probe.rs` in Chromium opens a `BrowserWebSocket` to the native
`examples/echo_server.rs` and gets its datagram back.

### A connection is a stateless handshake, packet acks and per-channel windows

Stage 112. `fanalor_net::Endpoint` is a server or a client over any
`Transport`: one type for both roles, because after the handshake both ends
are the same — peers, messages on channels, events — as Godot's
`MultiplayerPeer` and Unity's `NetworkDriver` are one type. Polled:
`receive(now)` at the top of a tick, `flush(now)` at the bottom, the
caller's clock in both. A server numbers clients from `PeerId(1)`; to a
client its server is `PeerId::SERVER`, and `local_id()` is the number the
server gave it (what replication will name an owner by).

- **Handshake** (`packet.rs` lays out every packet): request (protocol
  version, the config's fingerprint, a nonce) → challenge (a cookie: a
  keyed hash of address, nonce and a 10 s time slice, so the server keeps
  nothing per stranger) → response (the cookie back) → accept (a session id,
  the client's `PeerId`) or deny (a reason). netcode's shape without its
  encryption. Request and response are padded to 64 bytes — more than any
  answer — so a spoofed source gets no amplification. The fingerprint
  hashes the game's `NetConfig::protocol`, the channel layout, the message
  size and the channel budget (and the replication and lobby wire
  versions, stages 127 and 129): a mismatch is refused as
  `ProtocolMismatch` at the door rather than misread later. A response
  from a connected address with a new nonce is that client restarted.
- **Keep-alive, timeouts, reasons**: an empty payload when an ack is owed or
  the line was quiet for `keepalive` (250 ms); `timeout` (10 s) of silence
  drops a peer; a client gives up after `connect_timeout` (5 s).
  `DisconnectReason`: `Left`, `Closed`, `Kicked`, `ServerFull`,
  `ProtocolMismatch`, `Violation`, `Shutdown` (sent, three times, as a
  `disconnect` packet), and `Timeout`, `ConnectTimeout`, `TransportClosed`
  (seen only locally). Dropping an endpoint says goodbye to every peer.
- **Packet acks**, as Gaffer On Games lays them out and netcode, renet and
  Unity Transport keep: every payload carries the newest sequence received
  and 32 bits for the ones before. A reliable fragment is acknowledged
  when a packet that carried it is, and resent after 1.5 smoothed RTTs
  (RFC 6298's 1/8 gain; clamped to 20 ms–1 s). Sequences start at 1 so
  "nothing received yet" acknowledges nothing.
- **Channels** (`NetConfig::channels`, default one of each, `ChannelId`
  constants naming them): `ReliableOrdered`, `ReliableUnordered`,
  `UnreliableSequenced` (older than the newest delivered is dropped). Each
  has its own numbering, so head-of-line blocking stays inside a channel.
  A reliable channel's window is 512 messages from the oldest not yet
  handed out; the sender stops at the same 512 (`SendError::ChannelFull`),
  so an honest peer is never outside it.
- **Fragmentation**: a message over 1024 bytes goes as fragments of
  exactly 1024 but the last; reassembled per message id, reliable ones
  fragment by fragment, sequenced ones whole or not at all (at most four
  half-built). `max_message_size` (64 KiB default, 16 MiB at most) caps a
  message.
- **Untrusted input**: every length is checked before slicing
  (`wire.rs`), a message id must be in the window (or just behind it, a
  resend), a fragment count within the largest message, and each
  reassembly is charged to the channel's budget (`channel_budget`, 1 MiB)
  *before* its buffer is allocated. The sender counts the same charge
  against the same budget, so going over can only be hostile: the peer is
  disconnected with `Violation`. Junk from strangers is dropped; a receive
  reads at most 16 384 datagrams. Nothing in a datagram can panic us — the
  tests feed it random bytes. Not done: encryption and authentication
  (netcode.io's connect tokens) — the session id stops blind spoofing, not
  an on-path attacker.
- **Typed messages**: `encode(&value)` / `Message::decode::<T>()` (and
  `Endpoint::send_message`) are serde over `postcard` — varints, no field
  names. A message is one value; trailing bytes are an error.
- **`tick.net`** in `fanalor-core` (`app/tick_net.rs`, type `Net`): `host`,
  `join`, `start(endpoint)` (the seam for a hand-built one), `stop`,
  `peers`, `send`, `send_message`, `broadcast`, `received`,
  `take_received`, `events`, `kick`, `disconnect`, `stats`, and
  `endpoint()` for engine code built on it (replication, stage 114). The
  loop receives before the ticks and flushes after the fixed steps, every
  frame, simulating or not; the session's clock is the sum of the frame
  deltas, so a headless run is deterministic. Messages and events are per
  frame, like collision events in the per-frame hook; `take_received`
  hands each message out once for a fixed tick that runs twice. A session
  `stop`ped is kept one more frame so the game hears its own goodbye.
  `fanalor_core::net` re-exports the crate.

Pinned by `fanalor-net/tests/connections.rs`, over the memory network with
20 % loss, 30–70 ms latency (jitter reorders) and 5 % duplication: 1500
messages up to five fragments long each way, every one delivered exactly
once and the ordered ones in order, with resends counted; a sequenced
channel never going backwards and losing some; typed messages; the largest
message whole and one byte more refused; another protocol or channel
layout refused; a full server refusing one more; leave and kick seen by
both ends with their reasons; timeouts both ways and a connect to nobody;
a dropped endpoint's goodbye; 2000 random datagrams from a stranger, and a
client whose payloads' frames are turned to junk cut off for `Violation`
while an honest one carries on. `tests/sockets.rs`: one server on UDP and
WebSockets at once, a client on each, a message each way. Unit tests of
`acks.rs`, `channel/` (send, receive, assembly), `packet.rs` (every packet
round-trips; padding; 50 000 random packets) and `message.rs` (10 000
random byte strings decoded). `fanalor-core/tests/net.rs`: two headless
games, one hosting and one joining over a lossy link, talking through
their ticks. The web probe of stage 111 now runs the whole handshake from
the browser and echoes a fragmented message.

### A server is the headless game plus sockets; a listen server is a flag

Stage 113. Two ways to host, one session type underneath.

- **Host and join from a game**: `fanalor_net::host(&HostOptions)` opens a
  UDP socket for native players and a WebSocket listener for browser ones
  (`MultiTransport`; either may be `None`, port `0` picks a free one) and
  hosts on both; `fanalor_net::join("udp://host:port" | "ws://host:port")`
  makes the transport the address names (in a browser, `ws://`/`wss://`
  through `BrowserWebSocket`; hosting there is `SessionError::Unsupported`).
  `tick.net.host(&options)` and `tick.net.join(address, config)` are the
  same from a tick; `host_on`/`join_on` keep the hand-built-transport seam.
  `Endpoint::local_addrs` names every address a host is reached at.
- **Listen server** (`HostOptions::listen`): the hosting game plays as
  `PeerId::SERVER`. Its own player *joins* — a `Connected(PeerId::SERVER)`
  is the first event, a `Disconnected(SERVER, Left)` comes when the
  session stops — so one code
  path ("on `Connected(peer)`, spawn a player for `peer`") serves every
  player, the host's included. Unity's Netcode raises its client-connected
  callback for the host's own client for the same reason; Godot's
  `peer_connected` is not emitted for the host, which a Godot game then
  spawns by hand. `players()` lists the host first, then clients.
- **Dedicated server** (`fanalor-server`, a library and a binary): `Server`
  wraps stage M1's `Headless` — the game minus its window — hosts it, and
  steps it one frame per tick at a fixed rate (`ServerOptions::tick_rate`,
  60 by default, the physics step's); each tick is the network received,
  the game's ticks, the fixed steps, the network flushed. `run` paces on
  the wall clock with `Pacer`, catching up at most five ticks after a
  stall rather than bursting every client with a second's worth. Joins and
  leaves are logged and in `Server::events`; `kick`, `clients`,
  `addresses`, `shut_down` (every client told `Shutdown`). The binary runs
  a scene with no game code — `fanalor-server [SCENE] --asset-root DIR
  --udp PORT|off --ws PORT|off --tick HZ --max-clients N --protocol N
  --seconds N --port-file FILE`; a game with its own server logic builds
  its own binary on `Server::open(game_app, scene, options)`, as it builds
  its player, and its ticks run there unchanged (Unreal's dedicated server
  target and Godot's headless export are the same idea).

Pinned by `fanalor-server/tests/session.rs`: a server on UDP and WebSockets,
a client joining by `udp://` and one by `ws://` (as a browser would); both
joins seen, one client leaving (`Closed` at the server, `Left` at the
client) and the other kicked (`Kicked` at both); and the binary itself
started on `sandbox.ron` with its ports written to a file and a client
joining it. `fanalor-core/tests/net.rs`: a listen server's own player
joining first, a client by address after it, `players()` listing both,
and `stop` ending them with the client told `Shutdown`. Unit tests of
`Pacer` and the binary's arguments. `fanalor-net/src/session.rs`: server
addresses parsed by scheme.
### A folder packs into one sheet; a region keeps its index by its name

Stage 95. `fanalor_assets::packer`, run by `cargo xtask pack-atlas <folder>`
and by the editor (the asset browser's "Pack into atlas" on a folder, and
the bridge's `PackAtlas`): every PNG under a folder, at any depth, into one
sheet and the `.atlas.ron` that cuts it — `sprites/hero/` to
`sprites/hero.png` and `sprites/hero.atlas.ron` beside it. One packer
behind both, so a sheet packed from either is the same sheet.

- **Max-rects, best short side fit, biggest first** (`packer/maxrects.rs`,
  Jylänki 2010): what TexturePacker, libGDX's packer and Unity's sprite
  packer build on. Never rotated — no sprite reads a rotation flag, and a
  turned region would need its UVs turned back. The sheet is the smallest
  power-of-two pair that fits (squarer and wider first), up to
  `--max-size` (4096: WebGL2's guaranteed `MAX_TEXTURE_SIZE`).
- **Padding and extruded edges** (`--padding 2 --extrude 1`): each picture
  is copied with its outermost texels repeated outward, then the padding
  is left transparent. Padding alone swaps a neighbour's pixels for
  transparency at a bilinear edge, which still darkens it; extrusion makes
  the half-texel overreach read the edge itself.
- **Trimming** (`--trim`): transparent borders cut off, and the cut
  recorded per frame as `trim: (offset, source)` — TexturePacker's
  `spriteSourceSize`/`sourceSize` — so the frame draws where it was in the
  whole picture. A picture with nothing in it keeps one texel rather than
  becoming a zero-area frame.
- **Names, and indices that hold.** A region is named after its file's
  path under the folder, without the extension (`walk/0`). A sprite still
  names its frame by *index* (stage 22), so a re-pack orders regions by the
  atlas it replaces (`packer/order.rs`): its names keep their indices, new
  files come after, and a file that is gone keeps its slot as an empty
  frame — what still names it draws the missing-frame checker rather than
  whichever region slid into its place — unless it was last, when nothing
  can shift and it is dropped. Pivots set since (stage 96) are kept by name
  too. An atlas at the output path that will not read stops the pack: its
  names are what would have been kept. Unity keeps sprite references by
  GUID inside one texture's meta for the same reason; an index plus a name
  is the smallest change to our format that does the same.
- **The format, version 2.** An explicit frame may carry `name`, `trim` and
  `pivot`, each left out when absent, so a plain frame is written as in
  version 1 and version 1 files read unchanged. At run time they are
  `FrameMeta`, one per frame beside `Atlas::frames` (`Frame` itself stays
  `Copy` geometry). `Atlas::index_of(name)` finds a frame by name. A trim
  the frame does not fit in is dropped with a warning; a pivot outside
  `0..1` is clamped.
- **Drawing in place.** `sprite::quad` gains a `centre`: a trimmed or
  pivoted frame's quad is its part of the whole picture, sized by the
  usual rule (pixels-per-unit, or the unit square), placed so the pivot —
  the centre by default — is on the origin. Batching, picking and shadow
  silhouettes all go through `Quad::corners`/`contains`, so they agree. A
  mirrored sprite mirrors about the origin, so a pivot at the feet stays at
  the feet. UI images and tiles keep using the frame's rectangle as is.

Pinned by `packer/tests.rs` (every region is its picture again, trimmed or
not; regions padded apart and extruded; the smallest sheet; too big
refused; a re-pack keeps indices and pivots by name and empties a gone
file's slot; the sheet inside its own folder is not re-packed; an
unreadable previous atlas left alone), `atlas/tests.rs` (version 1 reads;
names, trims and pivots round-trip), `sprite/quad.rs` (a trimmed frame
where it was; a pivot on the origin; mirrored about it) and
`fanalor-scene/tests/headless_packed_atlas.rs`: the sample sprites and a
bordered badge packed trimmed and drawn through the sprite batch beside
the loose files, one texel to a pixel — every pixel identical, with nearest
and with linear filtering.

### The Atlas Editor edits the file, with an undo history of its own

Stage 96. Window ▸ Atlas Editor, or an atlas or texture in the asset
browser (double-click an atlas; "Slice in Atlas Editor" on a texture):
a sheet shown with its regions outlined, cut by a grid (cell, offset,
spacing — every whole cell, in reading order, named `<sheet>_<i>`) or by
hand (Draw region, then drag), regions picked on the sheet or in the list,
each one's name, rectangle and pivot edited (Centre and Feet buttons for
the two pivots everyone wants), a run of regions previewed as an animation
at a chosen rate, and Save writing the `.atlas.ron` (version 2, stage 95)
through a temporary file, then reloaded in the session. Opening a texture
opens the atlas beside it (`hero.png`, `hero.atlas.ron`) if there is one.

- **A document, not scene state** (`atlas_doc.rs`): the regions, the sheet
  and their history, kept apart from the scene's. The scene's history
  watches the selected entities; an atlas is a file no entity owns, and
  sharing the scene's entries would make a Ctrl+Z in the viewport take
  back a rename in a window. Unity's Sprite Editor keeps its own
  revert/apply, Godot's TileSet editor its own undo context; Ctrl+Z is
  routed to the atlas while the pointer is over its window, and to the
  scene everywhere else.
- **Snapshots, settled per gesture**: each edit is a copy of the regions
  (an atlas is at most a few hundred rectangles), recorded once nothing is
  held and nothing is being typed — a dragged field or a typed name is one
  entry, as a gizmo drag is one in the scene. Two hundred entries deep.
- **Kept honest**: a region is clamped onto the sheet and refused if none
  of it is there; a name another region has is refused (a typed one is
  shown in red and stops Save) because `Atlas::index_of` and the packer
  find regions by it; an atlas with no regions is not saved, since it
  would not load. Removing a region says that the ones after it move down
  an index — what a sprite names it by.
- **The bridge** gains `AtlasOpen`, `AtlasRead`, `AtlasSlice`,
  `AtlasRegion` (add, rename, move, pivot or remove), `AtlasUndo`,
  `AtlasRedo` and `AtlasSave`, each answering the atlas as it now is, and
  `PackAtlas` (stage 95's packer on a folder).

Pinned by `atlas_doc/tests.rs` (a sheet opens empty beside its atlas; a
grid slicing names its cells; every edit one undo entry, redo puts it back;
a change made in place is one entry once settled; duplicate names and
off-sheet regions refused; a saved atlas opens as it was), `slice.rs`,
`canvas.rs`, `preview.rs`, and `fanalor-editor/tests/authoring.rs`: the
editor launched under Xvfb, a folder packed through the bridge, the coin
sheet sliced by 16, a region renamed, a pivot set, undone and redone, a
duplicate name refused, the file saved and compared byte for byte with the
one expected, and opened again. In CI beside the bridge test.

### The brush paints a stamp: picked off the palette or the map, turned whole

Stage 97. Window ▸ Tile Palette (or "Tile Palette…" in a layer's
inspector): the selected layer's tileset laid out as its sheet is —
frames grouped into columns by their left edge and rows by their top
(`paint/palette.rs`), so a grid atlas is its grid and a packed one the
nearest grid its frames make. A click picks one tile, a drag a block.

- **A stamp, not a tile** (`paint/stamp.rs`): what the brush, the
  rectangle and the bucket paint is a block of tiles, its holes left
  alone — Tiled's stamp, Unity's brush pick. The brush puts the block's
  bottom-left on each cell it crosses; the rectangle and the bucket lay
  it as a repeating pattern. `Z` turns it clockwise (Shift+`Z` the other
  way), `X` and `Y` mirror it, Tiled's keys; buttons in the palette and
  the inspector do the same.
- **A tile has a third flag** (`Tile::transpose`, `tilemap/orientation.rs`):
  Tiled's diagonal flip, bit 29 of a stored cell, applied before the two
  mirrors. With them it makes all eight ways a square turns, so a turned
  stamp turns its tiles' pictures too — Godot 4's `TRANSFORM_TRANSPOSE`.
  Turning composes 2×2 signed permutation matrices and reads the three
  flags back. The bit was unused, so every saved map reads the same; a
  frame now goes to 2²⁹−2.
- **The bucket** (`G`, `paint/fill.rs`): every cell four-connected to the
  clicked one that holds what it holds — a diagonal gap is a wall, as in
  every paint program. A map here has no edge, so a fill of empty cells
  is kept to the box around the layer's tiles (an empty cell outside it
  fills nothing) and to the rectangle's million-cell limit.
- **The eyedropper is Alt** held as a stroke starts, with any tool: a
  click picks the tile under it, turned as it is; a drag picks the block.
  It changes no cell, so it makes no undo entry.
- **Terrains still join up**: with a terrain chosen, the brush, the
  rectangle and the bucket paint it and re-pick the edges (stages 39–40).
- **One stroke, one entry, from either end**: a stroke is press, drag
  and release (`paint/gesture.rs`), fed by the viewport's pointer or by
  the bridge's list of cells, so a test paints exactly what a hand would.
  The bridge gains `TilePick` (a palette block), `TileStamp` (turn and
  mirror), `TilePaint` (a stroke of any tool, or the eyedropper, one undo
  entry) and `TileRead`.

Pinned by `stamp.rs` (a block from its bottom-left; holes; turning and
mirroring a block and its tiles; picked off the map; the pattern),
`orientation.rs` (four quarter turns are none; a turn is Tiled's diagonal
and horizontal flags), `fill.rs`, `palette.rs`, `paint/tests.rs` (a 3×2
stamp; a rectangle of a pattern; the bucket inside walls only; the bucket
with a terrain auto-tiled; the eyedropper picks and paints nothing),
`tilemap/mesh_tests.rs` (a turned tile's UVs) and the bridge test in
`fanalor-editor/tests/authoring.rs`: a 3×2 block picked off the palette and
stamped, undone in one step and redone; a ring drawn in one stroke and
its inside filled, the ring and the outside left; the eyedropper picking
a tile and adding no undo entry; a picked tile turned and painted turned.

### A tile collides with its frame's shape and carries values a game reads

Stage 98. `Tilemap::tile_data`, by frame beside `animations` and
`terrains`: a frame's collision shape and a map of custom values —
Godot's TileSet physics and custom data layers, Tiled's tile properties.

- **Shapes** (`tilemap/tile_data.rs`): `Full` (the default, so every layer
  saved before collides as it did), `Empty` (walked through on a solid
  layer — a ladder, a doorway), `Half(side)`, `Slope { left, right }` (a
  floor from one height to another, in `0..=1` of the cell: `(0, 1)` is
  45°, `(0, 0.5)` and `(0.5, 1)` the two tiles of a gentle slope) and
  `Polygon` (any outline, colliding as its convex hull of up to eight
  points). A shape is drawn upright and turned with its tile, so one
  slope frame mirrored is the slope going the other way, and a turned half
  tile is the other half.
- **Generated colliders** (stage 25's `sync_colliders`): full tiles merge
  into boxes as before; every other shaped tile is one static convex
  polygon of its own, centred on its cell; empty adds nothing. Merging
  slopes would need concave outlines the physics does not have, and a
  slope is rarely more than a few tiles; the seam between a slope and the
  boxes beside it is what a character's `step_height` already walks over.
  A shape changed without a cell changing rebuilds too: the shapes are
  hashed into what a layer's colliders were built from.
- **Custom values** are RON literals — `{"ladder": true, "damage": 5}` —
  read by cell with `Tilemap::custom_at(cell, key)`, or by a point in the
  world with `tilemap::query::custom_under(world, point, key)`, which goes
  through each layer's transform. Kept on the layer, not in the atlas:
  that is where everything else a frame means to a layer (animations,
  terrains) already lives, and the collider sync needs nothing but the
  world.
- **The editor**: the inspector's "Tile N" section edits the picked tile's
  frame — a shape from a list, its heights, side or points, and named
  values of four kinds — undoable as any inspector edit.
- **The platformer** has a hill (`sprites/ramps.png`, a gentle slope up,
  across and down the mirrored slope) and a ladder right of the ledge,
  both tiles of one layer; `ladder.rs` reads `ladder` under the walker and
  climbs with up and down, gravity off while on it.

Pinned by `tile_data.rs` (a mirrored slope, a turned half tile, values
read as RON literals), `colliders_tests.rs` (a slope a polygon beside the
merged full run, empty nothing; a shape change rebuilds; values by cell),
`query.rs`, the platformer's `ladder.rs`, and
`fanalor-physics2d/tests/tile_slopes.rs`: a `CharacterBody2D` walked up a
gentle slope of two tiles onto a platform, and up the same slope mirrored.

### A prefab is edited on its own while the scene waits; search is Unity's `t:`

Stage 106. Two editor gaps: a prefab could only be changed through an
instance (edit it, Apply), and neither the hierarchy nor the asset browser
could be searched.

**Prefab mode** (`prefab_mode.rs`, `prefab_mode/swap.rs`). Opened from the
asset browser (a double-click on a `*.prefab.ron`, or "Edit as prefab" on
any scene tile's menu), from an instance's inspector ("Edit prefab"), or
the bridge. The prior art splits two ways: Unity's Prefab Mode opens the
asset as a temporary scene, alone or "in context" over the dimmed level,
with a breadcrumb back; Godot opens the instanced scene in a tab of its
own; Unreal opens a Blueprint editor. We have one world and one viewport,
and nothing to dim with, so it is Unity's isolation mode:

- **The scene is set aside whole**: its world written to a `SceneFile`
  (play's snapshot, same rule: what has a `SceneId`), its
  `SceneDocument`, `History`, selection and camera parked on a stack. The
  prefab's file is read into the emptied world, and the prefabs nested in
  it synced. A file that will not read puts the scene straight back.
- **The prefab is a document like a scene**: every tool, the bridge's
  edits and Save work on it unchanged. Save writes its file (refusing,
  as `prefab::write` does, a file that would contain itself — one drag
  away in this mode; now checked on every save, of a scene too) and
  reloads it in the `Prefabs` store at once rather than waiting for the
  watcher. Save As is not offered, Unity's rule: instances name the file.
- **Back** puts the scene back from its snapshot, reloads the prefab,
  and `sync_all`s — stage 64's sync, so instances follow the prefab as
  last saved, but for what each overrides. The sync is not an undo entry,
  as at Open or a hot reload. Unsaved prefab changes are asked about
  through stage 72's "save changes?" (`Then::Back`); a New, Open or Quit
  asked for in prefab mode leaves level by level, each document asked
  about in turn, since the scene set aside has unsaved changes of its own.
  The bridge refuses Open and New there instead (`prefab_close` first).
- **History per document**: the parked `History` comes back as it was,
  position and all, so the scene's `*` and Ctrl+Z are where they were and
  an undo in the prefab never reaches the scene. Swapping the world
  mid-frame would read as an edit to the watcher, so the outgoing history
  closes its frame first and the incoming one is told to record nothing
  this frame (`History::skip_frame`).
- **Nested**: an instance inside the open prefab opens in turn; the
  toolbar's second row shows the trail (`level.ron › coin.prefab.ron ›
  gem.prefab.ron`) and Back returns one level. A path already on the
  stack is refused.
- **Deferred from panels**: a button asks (`PrefabMode::request_*`) and
  `scene_dialogs::show` acts at the start of the next frame — an inspector
  still drawing the entity must not have the world replaced under it.
- **`*.prefab.ron`** names a prefab: Create prefab from selection now
  writes `<name>.prefab.ron` (stage 90's options screen already used the
  name). Any scene can still be instanced; the suffix says what its
  author meant it for, which picks the double-click and `t:prefab`.

**Search** (`search.rs`, `search/{hierarchy,assets}.rs`). Unity's syntax,
which its Hierarchy and Project windows share: words a name holds (case
aside, every word), `t:` a type. Godot filters by name only; `t:Camera`
is what finds every camera in a large scene.

- **Hierarchy**: `t:` is a registered component name (case aside); every
  `t:` must hold, so `t:Sprite t:Collider` narrows. A match's ancestors
  stay, dimmed — Godot's tree keeps the path; Unity flattens and loses
  where a match lives. Asking each entity for a component through
  `save_one` would write it out (a tilemap's chunks, per frame), so the
  registry gains `ComponentRegistry::has`, a `world.get::<T>` per type.
- **Assets**: the whole root, not the open folder (Unity's and Unreal's
  search), walked on the listing's one-second schedule while a search is
  up. `t:` is a kind — texture, atlas, sound, font, scene, prefab,
  material, animation, animator, input, layers, buses, folder, with the
  obvious aliases — and any of them may hold, since a file is one kind.
  `.material.ron` files are now their own `EntryKind::Material` (they
  were listed as scenes). A folder picked from the results is opened and
  the search ends.
- An unknown `t:` says so in the panel (and is an error on the bridge)
  rather than showing an empty list with no reason.

**Bridge**: `PrefabOpen { path | entity }`, `PrefabClose {
discard_changes }`, `HierarchySearch { query }` (matches and the parents
kept) and `AssetSearch { query }`; `Status` gains `prefab_trail`.

**Not yet**: Unity's "in context" mode (the level drawn dimmed behind the
prefab); searching by a component's field values. (A variant — a prefab of
a prefab with overrides — is stage 126: opened here, its edits are its
overrides on its base; see "An instance follows its file".)

Pinned by `prefab_mode/swap.rs` tests (a prefab saved in its mode
reaching the scene, an override kept; a prefab dropped into itself found
before saving; a broken prefab leaving the scene to come back), `search`
tests (words and types, the parents kept, `t:` narrowing, kinds and their
aliases across folders), `History::skip_frame`'s test, the registry's
`has`, and `fanalor-editor/tests/prefab_mode.rs`: the editor under Xvfb, a
level of two coin instances (one overriding its colour) searched by name
and by component, the assets by name and kind; the coin opened from an
instance, edited, undone, redone, given a child, refused a Save As and a
Back over unsaved changes, saved; back in the level its history and `*`
as they were, the plain instance green with the new child, the overriding
one still blue; then an edit dropped on the way back reaching nothing.
In CI beside the authoring test.

### Text is shaped by run, and a missing glyph falls back to the next font

Stage 91. Arabic joins and reads right to left, Devanagari moves its vowel
signs and builds conjuncts, `ffi` is one ligature — before this every
character was one `fontdue` glyph, placed by kerning alone, from one font
with one fallback (the default face for a file that would not parse).

- **A layout is the HarfBuzz pipeline, in `fanalor_assets::fonts`.** Per
  paragraph (split at `\n`): bidi levels (`unicode-bidi`,
  `ParagraphBidiInfo`), runs of one span × one level × one script
  (`itemize.rs`; Common and Inherited characters join the script before
  them, as `hb-ot-shape` expects its caller to do), each run shaped by
  `rustybuzz` (`shape.rs`), lines cut (`breaks.rs`), each line reordered
  visually and placed (`place.rs`). Chrome, Godot's `TextServerAdvanced` and
  cosmic-text are the same steps in the same order; we write the glue
  because the glue is where our spans, our atlas and our caret live.
  `rustybuzz` because it is HarfBuzz's algorithm in pure Rust — a leaf
  crate, no C toolchain for the web build (`harfrust` is its successor, not
  yet what the plan named; the swap is local to `shape.rs`).
- **Glyph ids, not characters.** `GlyphKey { font, glyph, px, embolden }`:
  shaping turns three characters into one ligature and one letter into one
  of four joined forms, none of which a `char` names. `fontdue` still
  rasterizes — by id (`rasterize_indexed`), which works because
  `FontSettings::load_substitutions` (on by default) loads every glyph a
  GSUB lookup can produce, not just those `cmap` reaches.
- **One atlas for every font**, in `Fonts` rather than one per `Font`: a line
  falling back from Latin to Arabic, or a rich text switching fonts, draws
  from one texture, so it stays one batch range. A reload clears the whole
  atlas (rare, editor-time) rather than evicting one font's glyphs.
- **The fallback chain**: the text's font, then the current language's
  fonts, then the default. Each stretch of clusters a font has no glyph for
  is reshaped with the next — whole stretches, so the next font sees words
  to join; a stretch no later font maps keeps the first font's missing
  box, so the gap shows in the text's own face. Browsers and Godot fall back
  per cluster the same way; Unity's TextMeshPro per character, which breaks
  Arabic joining across the seam.
- **Fonts per language, in the string table** (`TABLE_VERSION` 2):
  `(version: 2, fonts: ["fonts/NotoSansArabic-Regular.ttf"], strings: {…})`;
  a version 1 file reads as one naming none. Plain path strings, as a
  translator writes them. `Locale::apply_fonts` makes them
  `Fonts::set_fallbacks` after every `localize` (a comparison when nothing
  changed), so a language switched from a tick takes its fonts with it.
- **Layouts are cached** by (string, spans, wrap) behind a mutex in `Fonts`,
  so `&Fonts` — what the draw and the pick hold — can ask: the prepare, the
  draw and the pick of a frame share one layout, and an unchanged text is
  not reshaped next frame. Cleared on a reload or a new chain; started over
  at 4096 entries, so a timer's new string every frame does not grow it.
- **Lines of mixed faces**: each line is as tall as its tallest face at its
  size; baselines are the gap below one line's lowest descent to the next's
  highest ascent plus the larger line gap — a face's own line height when
  every line is one face, so Latin layout is unchanged (every stage-26 and
  stage-81 layout test still passes). `TextLayout::baselines` carries them.
- **Faux bold** (`embolden.rs`, used by stage 93's `[b]`): coverage dilated
  by `px / 24` pixels right and up, the advance widened as much —
  FreeType's `FT_Outline_Embolden` grows the outline, we have only the
  bitmap.
- **Fonts shipped**: Noto Sans Arabic, Devanagari and Hebrew (the full
  files from `notofonts.github.io`, about 500 KB together) with their OFL
  licences beside them in `assets/fonts/`. No CJK face: Noto Sans JP is
  several megabytes; a CJK string draws the text font's missing boxes until
  a game ships one and names it in its table.

Rejected: **`cosmic-text`** — a whole text engine with its own font
database, cache and editor; the plan keeps the engine pieces ours and the
leaves borrowed. **One atlas per font, kept** — a fallback in the middle of
a line would split its batch.

Pinned by `fonts/shaping_tests.rs` (`ffi` one glyph with four caret stops;
Arabic in joined forms, right to left, its first stop on the right; the
Devanagari i sign before its consonant in one cluster; a missing glyph from
the next font and the rest in the text's; what no font has is the text
font's box; kerning kept; a layout made once and again for a new chain;
faux bold wider and thicker; each glyph rasterized from its own font),
`locale/tests.rs` (a version 2 table's fonts, a version 1's none, applied as
the chain) and `fanalor-scene/tests/headless_shaping.rs`: Arabic, Devanagari
and `office ffi` drawn headless and matched against
`tests/references/*.png` (`FANALOR_BLESS=1` rewrites them), and Arabic
letters drawn joined against the same letters kept apart by zero-width
non-joiners.

### Lines break at UAX #14 opportunities and read in bidi order; arrows move visually

Stage 92. Hebrew inside English reads right to left without turning the
English around, a Japanese paragraph wraps between its characters, and a
text field's arrows go the way they point.

- **Bidi is per paragraph and per line** (the layout's steps 1 and 5,
  stage 91): `ParagraphBidiInfo` with the direction found from the first
  strong character (UAX #9 P2–P3), levels per byte; runs never cross a
  level change, and each line's glyphs are put in visual order by
  `reorder_visual` over their levels after `reordered_levels` has applied
  L1 to that line. HarfBuzz returns a right-to-left run in visual order;
  we keep shaped glyphs in logical order (reversed) so the line breaker
  sees the text's order, and the reorder turns them back — a multi-glyph
  cluster keeps HarfBuzz's own glyph order through both reversals.
- **Alignment stays physical.** `Align::Left` is the left edge in a
  right-to-left paragraph too, as Godot's `HORIZONTAL_ALIGNMENT_LEFT` and
  Unity's `TextAlignment.Left` are; a start/end alignment is a later,
  additive choice.
- **Line breaking is UAX #14** (`unicode-linebreak`): a line may end only
  at an opportunity — after a space, between two ideographs, after a hyphen
  — and not before `。` or after `「`. Greedy as before (Godot's and
  Unity's), measured on whole clusters, so a ligature or a conjunct never
  splits; trailing white space hangs and is dropped at a wrap; a word wider
  than the line still breaks between clusters; a mandatory break inside a
  paragraph (U+2028) breaks it. With no width only the mandatory breaks
  apply and nothing is dropped, so a field's trailing space keeps its stop.
- **Caret stops** (`TextLayout::carets`): one before every character of
  the string, in its order, and one after each paragraph's last — at the
  character's leading edge: its left in left-to-right text, its right in
  right-to-left. A cluster's width is shared among its characters, so
  `ffi` has stops inside its one glyph, as browsers give it.
  `shape::caret_stops_at` hands the first line's to the text field.
- **The text field moves visually**: `UiTextField::take_measured` measures
  its text as each arrow finds it, and Left/Right step to the next caret
  stop by x (`text_field/visual.rs`), so in a mixed line the right arrow
  walks right on screen, backward through the Hebrew word. Word steps,
  Home and End stay logical, as a browser's `<input>` and Godot's
  `LineEdit` have them; Unity's `InputField` moves logically everywhere,
  which sends the caret the wrong way in Hebrew. Without a font to measure
  with, the arrows stay logical. Where two logical positions share an x (a
  run boundary) they are visited one after the other. A selection over a
  run boundary is drawn as one band between its ends' stops: right for one
  direction, approximate for mixed (a browser draws one band per run).

Pinned by `fonts/bidi_tests.rs` (Hebrew inside English in visual order and
the English kept; English inside a Hebrew paragraph on its left; digits in
Arabic left to right; mixed caret stops, the Hebrew's from its right end; a
Japanese paragraph wrapped within its width with nothing dropped; `。` never
starting a line; a hyphen as a break; a wrapped right-to-left paragraph
keeping its first word on the first line), `text_field/visual.rs` (steps in
LTR, RTL and a mixed line; stops that do not fit move nothing) and
`text_field/tests.rs` (`in_visual_order`: the right arrow walks a real
`ab שלום` field through every position, x never decreasing, back through
the Hebrew; the left arrow walks it back; no font, logical).

### Rich text is inline tags parsed into spans the layout sets as one paragraph

Stage 93. A dialogue line can colour a name, embolden a warning, enlarge a
number and put a coin beside it, and a translated string can do the same.

- **Markup** (`text/markup.rs`): BBCode-like, Godot's `RichTextLabel` and
  TextMeshPro's shape — `[b]`, `[color=#f00]` (`#rgb`, `#rgba`,
  `#rrggbb`, `#rrggbbaa`, a few names), `[size=24]` (the em height in the
  text's own units), `[font=fonts/x.ttf]`, and `[icon=…]`, which closes
  nothing. Tags close in any order (each run's style is recomputed from the
  tags still open, so `[b][color]…[/b]…[/color]` does what it says). `[[`
  is a literal `[`. An unknown tag, a value that does not read, or a close
  with nothing open is shown as written — the typo is seen where it is —
  and logged once per spelling for the session.
- **Spans, one paragraph** (`text/paragraph.rs`): the parsed runs become
  stage 91's `Span`s, each with its font, raster size (`px × size /
  text.size`), faux bold or not, and a tag back to its style; the layout
  shapes, bidi-orders and wraps them as one paragraph, so a style crosses
  a line break, a run of another size makes its line taller, and a
  `[font=…]` still falls back to the language's fonts. Colour is not in
  the span — it changes no glyph — the draw looks it up by the glyph's tag:
  a run's colour replaces the text's, with the text's alpha multiplied in,
  so fading a text fades every colour in it.
- **Bold**: `Text::bold_font`, the family's bold file, sets a `[b]` run;
  with none — and for a `[b]` inside a `[font=…]`, whose family we do not
  know — faux bold (stage 91's dilation, the advance widened to match).
  Godot's `FontVariation` embolden and TextMeshPro's "bold" weight are the
  same fallback; a font *family* asset naming regular/bold/italic files is
  the general version, deferred until a stage needs italics too.
- **Icons**: `[icon=sprites/ui.atlas.ron/3]` is frame 3 of an atlas, drawn
  from the texture the atlas names; `[icon=sprites/coin.png]` is a whole
  image. An icon names its atlas frame by index; a frame's name (stage 95)
  is not accepted here yet.
  The icon stands on the baseline in a box as tall as its font's ascent,
  as wide as the picture's aspect makes it, and carries an object
  replacement character (U+FFFC) in the parsed string, which bidi and line
  breaking treat as one neutral object. `text::icons::resolve_world` loads
  what the tags name — every frame before the draw, a scan for `[icon=`
  when nothing changed, since a language switch can bring an icon — into
  `Text::icons` (never saved); an icon that does not resolve is logged and
  keeps its room but draws nothing. The batch and the UI mesh push icon
  quads with their own texture beside the glyphs'.
- **`Text::rich`** (on by default, not written when on): off shows the
  brackets. A text field's text is never rich — what was typed, brackets
  and all — however its `Text` is set; the field draws, measures and
  rasterizes it plain.
- **Strings from the locale table** are contents like any other, so they
  may carry markup.
- Inspector: *rich text*, *bold font*.

Rejected: **HTML-like tags** (TextMeshPro's `<b>`) — square brackets need
no escaping in RON strings and are what Godot users write; **a separate
`RichText` component** (Godot's `Label` vs `RichTextLabel`) — one text type
whose plain case costs one scan for `[` keeps every caller (pick, bounds,
UI, locale) on one path.

Pinned by `text/markup/tests.rs` (tags out, styled runs; nesting closed in
any order; colours in four spellings and names; unknown tags, bad values
and stray closes shown; an icon as one object character; `[[`; a font
path), `text/rich_tests.rs` (plain is one span; `[size]`, `[b]` and
`[font]` set their spans; a bold file instead of faux bold; rich off shows
brackets; a run's colour and the text's alpha on the glyphs; a coloured run
on two lines of a wrap; an icon's em box with the next letter after it; a
keyed string's markup) and `fanalor-scene/tests/headless_rich_text.rs`: a
red word, a larger green one and an atlas coin on one line, matched against
`tests/references/rich_text_line.png`, and a green run still green on the
line it wraps onto.

### Dropdowns, tooltips and tabs share the focus; a theme is written into controls once

Stage 94. The control set gets the three pieces every options screen
wants, and one file restyles all of them.

- **`UiDropdown`** turns the `UiButton` beside it into a dropdown, as
  `UiToggle` turns one into a checkbox (Godot's `OptionButton` is a
  `Button` too): the box keeps the button's hover, press, focus and
  colours, the entity's `Text` is the style and shows the chosen option.
  A click, or accept on the focus, opens the list; while it is open
  (`UiControls::open_list`) the list has the input — the pointer
  highlights and a click picks, up and down move the highlight (the
  window scrolls past `max_visible`), accept picks, cancel or a click
  outside closes it unchanged. A pick that changes the choice is a
  change, as a slider's move is. `Navigation` gained `cancel`
  (`ui_cancel`), and `UiControls::cancelled` says a cancel was spent
  closing a list, so a screen backing out on the same key does not.
- **The list is drawn by the UI pass, not spawned** (`ui/overlay.rs`,
  `ui/mesh/overlay.rs`): after every element, unmasked, under the box —
  over it where there is more room above. Unity's `Dropdown` instantiates
  a template under a top-level canvas and Godot opens a `PopupMenu`
  window; both need a layer above everything. Drawing it last is that
  layer with nothing to sort and nothing left in a saved scene. The
  prepare rasterizes the overlay's texts beside the world's.
- **`UiTooltip`** on any element: under the pointer — or on anything
  under it, a label over a row — for `delay` seconds, or while it holds
  the focus (a pad player gets them too, which Godot's mouse-only tooltip
  does not), it shows in a box under the element, kept on the screen.
  `UiInput::delta` counts the delay. Its text may be keyed (`key`, read by
  the `Locale`) and is rich text.
- **`UiTabs` and `UiTab`**: a tab button names its page (`page`, a
  `Name` under the same container); the container's `current` page shows
  and the others are `UiHidden`. Godot's `TabContainer` pairs titles with
  children by order and draws its own bar; naming lets the bar be laid
  out like any other stack, and the options screen already finds its
  parts by name. A tab with a `UiToggle` is drawn selected while its page
  shows. Clicking one reports the container as changed.
- **`UiHidden`** — a new marker, needed by tabs and useful alone: a hidden
  element and its subtree are not laid out, so not drawn, picked or
  focused, and take no room in a stack. Godot's `visible`, Unity's
  `SetActive`: the entities stay, values and all.
- **`UiTheme`, a `.theme.ron`** (`assets/ui/dark.theme.ron`,
  `light.theme.ron`): font, text colour, button colours by state, a
  selected tint, panel, field, slider, dropdown-list and tooltip colours,
  9-slice skins (texture + borders) for buttons, panels and fields,
  spacing and padding. Every section optional (`implicit_some`). Set with
  `UiControls::set_theme` or `tick.set_theme("ui/light.theme.ron")`. It is
  written into each element **once** — when the element first appears,
  and again to all when the theme changes — rather than consulted every
  frame, so code colouring a label afterwards (a clash in the controls
  list) stands; Godot resolves theme items at draw time instead, which
  would need every component's colour to be optional, a file-format break
  for every scene. "Controls that set none of their own" is spelled
  `UiOwnStyle`: an element marked so is passed over. A skin's texture and
  a font are left as paths for the loop (`App::resolve_restyled`) to load,
  since that needs the GPU. With no theme set nothing changes, so every
  existing scene draws as before.
- **The options screen** uses all three: tabs for Display, Audio and
  Controls (the hidden pages start `UiHidden` in the prefab, so the editor
  shows one page too), dropdowns for the display mode (windowed,
  fullscreen, exclusive where the monitor has modes) and the resolution
  (disabled, "Set by the page", on the web), a tooltip on every row,
  stamped rows included. Escape closes an open list before the screen.
- Registered with templates: `UiDropdown`, `UiTooltip`, `UiTabs`, `UiTab`,
  `UiHidden`, `UiOwnStyle`. Inspectors for each (hidden and own-style as
  checkboxes on every UI element); Spawn menu: *HUD dropdown*, *HUD tabs*.

Pinned by `ui/dropdown.rs` (the list under, or over near the bottom; rows
under the pointer; the highlight kept on the list and scrolling it; no
options never opens), `ui/tabs.rs` (one page, the first by default; nested
containers apart), `ui/controls/tests/popups.rs` (a click opens and an item
click picks; keys open, move and pick, cancel closes and is reported, then
down moves the focus again; a click outside closes unchanged; the open
list's boxes and items over everything; a tooltip after its delay under
the pointer, gone when it leaves, shown on focus; a tab click shows its page
and lays the other out of the screen; a hidden child takes no room),
`ui/theme/tests.rs` (**a theme swapped and every control restyled** —
button colours and skin, labels' colour and font, toggle and tab tints,
slider track and handle, field box and selection, dropdown list, tooltip,
panel and stack spacing — and the own-styled one not; a colour set after
the theme stands; a late element themed on its first frame; the shipped
themes read; a newer version refused), `options/screen/tests.rs` (tabs,
dropdowns reaching the window, Escape on an open list) and
`games/platformer/tests/options.rs` (now through the Controls tab), and
`fanalor-scene/tests/headless_overlay.rs`: in pixels, an open list over a
panel sorted above everything, its highlighted item, and a tooltip under
its element.

### The server sends what each client has not acknowledged, most important first

Stage 114. A new crate, `fanalor-replication`, between `fanalor-net`'s
connections and the scene; `fanalor-core` drives it from the loop and
`tick.net` (`app/tick_replication.rs`).

- **What is replicated** is chosen twice. A *type* opts in at registration:
  `registry.replicate::<T>()` (or `.replicated()` on the `register` chain),
  `replicate_interpolated::<T>()` for one drawn between snapshots
  (`Interpolate`, stage 115); `Transform` is, by default. An *entity* opts
  in with the `Replicated` component (`priority`, default 1). Unreal's
  `UPROPERTY(Replicated)` plus `bReplicates`, Bevy replicon's
  `replicate::<C>()` plus `Replicated`, Unity's `NetworkObject` — the same
  two switches. The registry keeps the wire conversions beside the RON ones
  (`format/registry/replicate.rs`): `postcard`, so a `Transform` is 20
  bytes, not the 50 of its RON. The server sends the component *names*
  once per client (the schema, reliable); snapshots number them by that
  list, and a client maps by name, logging a type it does not replicate.
- **Server authority.** Nothing a client sends changes a replicated
  component on the server: its say is its acknowledgements and its
  inputs (stage 116). The game moves its entities on the server; the
  loop sends the world as the frame left it, after the fixed steps.
- **Snapshots and deltas.** One snapshot per server tick (a fixed step;
  `snapshot_interval` to thin them) per client, unreliable-sequenced on a
  channel of replication's own (`ReplicationChannels`: three channels put
  after the game's by `ReplicationConfig::net_config`, which `tick.net`'s
  `host`/`join` apply once `enable_replication` / `App::with_replication`
  turned it on; a session made without them is refused by replication
  with an error, and the handshake's fingerprint refuses a client whose
  layout differs). Per client and entity the server keeps the value
  acknowledged and the value last sent, per component, and sends a
  component when the current value differs from *either*: the first is
  "a delta against the last acknowledged snapshot" (a lost change is sent
  again because it was never acknowledged), the second covers a value
  gone back to the acknowledged one while another was in flight. Values
  travel whole, so a client applies each update on its own with no
  baseline of its own — Quake 3's per-snapshot baselines would need the
  client to keep every snapshot it acknowledged; Unreal's per-connection
  shadow state, resent on a NAK, is this rule seen from the other side.
  The client reports which snapshots arrived as the newest tick and 64
  bits before it, every frame, on its own channel.
- **Spawn and despawn.** An entity's first update carries its spawn — its
  `SceneId`, the prefab it came from (`PrefabInstance`) and its owner
  (`NetOwner`) — until a snapshot carrying it is acknowledged. The client
  adopts an entity with that id if its own copy of the level has one, or
  spawns the prefab (the sprite and the children that only draw, as
  Godot's `MultiplayerSpawner` spawns by scene path and Unity by prefab
  hash), or a bare entity; a replicated part of that prefab is despawned
  locally, since it comes in a spawn of its own. Its assets are resolved
  by the loop like a tick's spawns. A despawn is in every snapshot until
  one carrying it is acknowledged, then forgotten; ids (`NetId`, a `u32`
  varint) are never reused in a session, and the sequenced channel drops
  any older snapshot, so a despawned entity is never brought back. The
  first *complete* snapshot (see below) also despawns the replicated
  entities of the client's level the server never had (one it despawned
  before the client joined) — once only, since a replicated entity spawned
  on the client later races the server's spawn of the same.
- **Both ends hold the level under the file's ids** (stage 130). A
  dedicated server opens its scene as authored (`Headless::open`); a game's
  binary opens its first one with `App::load_scene`, whose copy gave every
  entity a fresh id — so no level entity of a client (or of a listen host)
  was ever the other end's, every one was swept and sent back bare,
  without the sprite the level gave it: the arena's coin was invisible and
  its bot idle in every build (the tests open their scenes as authored,
  which hid it). With replication on (`Net::replicates`), on either end,
  **a level keeps its file's ids** on exactly these paths:
  `Headless::open`; `App::load_scene` / `Tick::load_scene`
  (`prefab::spawn_scene_as_authored`); `App::change_scene` /
  `Tick::change_scene` (`StagedScene::keep_ids`). Fresh ids on the rest:
  an additive load (`add_scene`, which may load a scene twice), a
  streamed region (a world's regions are fresh on both ends, so a
  client's region copy is never the server's), any load without
  replication, and every prefab spawn. A record whose id a `Persistent`
  entity holds — one that outlives the change — is left out, with what
  hangs under it, so no two entities answer to one id.
  **A client's change sets the level's replicated entities aside**
  rather than spawning them (`Replicas::SetAside` →
  `ReplicationClient::keep_level`): kept in the stash under their file's
  ids, unnumbered, the server's copy of each is spawned from them when
  its spawn arrives — sprite and children and all, whenever it comes,
  before or after the client's own load — and one the server never
  sends stays aside until the level goes — a coin taken before the
  client loaded the level does not come back as a ghost. A synchronous
  replace (`load_scene`) sets them aside the same way
  (`spawn_scene_as_authored` answers what it left out). The set-aside
  records outlive the session connecting (a game's opening level is
  loaded before it joins) — and, by design, a reconnect: a client that
  joins a server on another level without loading it keeps records
  nothing matches, a stale `level_waiting`, until its next scene change;
  bounded by one level and never spawned, so no ghost — and are counted
  apart from interest (`ReplicaStats::level_waiting`). A server copy of the new level that
  arrived before the change swept the old one went with it; the client
  asks for it again (`resync_despawned`) rather than when it next
  changes — and keeps asking (`client/resync.rs`), 64 a message at
  most, the ones asked longest ago first, until its spawn arrives, the
  server despawns it, it goes out of interest or the level goes: the ask
  rides the lossy input channel. An ask is listed again only once its
  answer could have come back — the round trip plus four times its
  variation, RFC 6298's bound — since each ask the server reads starts
  the entity over and sends it whole; the client knows an ask is
  outstanding, so the throttle is the client's. The server answers an
  ask for an entity it no longer has with a despawn, which travels in
  every snapshot until acknowledged: despawned while its view was being
  started over (no spawn sent, so none owed), it would otherwise be
  asked for for good. Only an id the server has issued is answered so,
  and at most 256 such despawns (`MAX_ASKED_GONE`, four messages' worth)
  wait per client, counted apart from the real ones, which are never
  refused and go first in a snapshot: a client asking for made-up ids and
  never acknowledging cannot grow what the server keeps (`server/ask.rs`). A client's streamed region still leaves them out
  (`Replicas::LeaveOut`).
  Pinned by `tests/opening_level.rs` (the opening level; both ends
  changing scene together, the server first and the client first; a
  level reloaded over a persistent entity it holds, by load and by
  change; a coin the server took before the client loaded its level, by
  load and by change, not coming back; the asks lost for twenty frames
  around a change, the coin still coming back; an ask whose entity the
  server despawned while the answer was lost, settled).
- **Budget and priorities.** `bytes_per_snapshot` (1000 by default: one
  datagram with room for its header, 60 KB/s at 60 Hz) bounds each
  client's snapshot. Due entities are taken by banked priority — each
  snapshot an entity waits, its `priority` is added to its bank; sent, it
  starts again from zero (Gaffer On Games' priority accumulator; Unreal's
  `NetPriority` times the time since last sent) — and encoded one by one
  until the next does not fit; a smaller one after it still may. A single
  update larger than the whole budget goes alone, with a warning, rather
  than starve. A snapshot that held everything due says so (`complete`).
  With interest management (stage 127, below) the budget is shared only
  by the entities relevant to that client; without it, every client is
  sent every replicated entity.
- **Untrusted input.** A snapshot or client message that will not decode
  is dropped whole; a client's lists are cut at 64; a component value that
  will not decode changes nothing. A client whose game despawned a
  replicated entity asks for it whole again (`resync`).

Pinned by `fanalor-core/tests/replication.rs`: a server and two clients
over 20 % loss, 30–50 ms latency and 2 % duplication — a level entity
adopted (not doubled) and a client-only one removed, 20 entities spawned,
moved for two seconds, seven despawned and three spawned, and both
clients' replicated entities and transforms equal to the server's,
exactly; 301 moving entities under a 600-byte budget, every snapshot at
or under it and every frame's bytes within a datagram's header of it, the
priority-40 entity kept closer than the crowd, and all of them through
once they rest; a prefab-spawned entity spawned from its prefab on the
client (its child too) and despawned with it. Unit tests of the snapshot
wire format (written in parts, read whole; junk), the ack bits, the
delta rule (`server/view.rs`), the input queue, the registry's
replication (a `Transform` is 20 bytes; junk and trailing bytes change
nothing; an unregistered type is refused) and `Interpolate`.

### A remote entity is drawn a measured staleness behind the newest snapshot

Stage 115. A client draws remote entities' interpolated components
(`replicate_interpolated`, `Transform` by default) not as each snapshot
brings them but at one moment of the server's past, between the two
samples around it (`client/samples.rs`; `Interpolate` is linear for
positions and scale, the short way round for a rotation, and written
`a + (b - a) * t` so equal ends give exactly themselves — glam's `lerp`
does not, and an entity at rest was drawn an ulp off). Components that do
not opt in are applied as they arrive.

- **The moment** (`Timeline`): each arrival's *offset* (arrival time minus
  its tick's server time) gives the quickest path over the last three
  seconds — latency without jitter. Each frame the clock asks how *stale*
  the newest snapshot in hand is against that quickest path; the most
  staleness in the window, plus one snapshot interval, is the delay. A
  model of jitter (a percentile of arrival offsets) was tried first and
  under-buffers: with jitter several intervals wide the sequenced channel
  drops every snapshot a newer one overtook, so the arrivals it measures
  are the early ones, and the clock held still every few frames. Staleness
  measures what the jitter costs as it is felt — late, lost, overtaken,
  and the wait between two. Unity Netcode's interpolation buffer and
  Overwatch size their buffers from the link the same way; Source's
  `cl_interp` fixes it by hand.
- **No jumps**: the drawn moment runs at the clock's pace corrected by at
  most 10 % toward its target (computed against where this frame would
  land, not where the last one did — the first version ran a frame
  ahead), so a change in the link is a change of pace, not a skip. Only a
  gap over a quarter second (the first snapshot, a stall) snaps. Past the
  newest sample it holds rather than extrapolates.
- **Resting entities**: a snapshot that held everything due (`complete`)
  is a sample for every entity it left out — unchanged at its tick — so an
  entity that rests and then moves is drawn moving from where it rested,
  not smeared from its last update. A budget-cut snapshot adds no such
  samples.
- The predicted entity (stage 116) is not drawn this way: its world copy
  is the client's own.

Pinned by `fanalor-core/tests/interpolation.rs`: over 60 ms latency, up to
50 ms of jitter and 5 % loss both ways, three seeds, a server entity
going round a circle one server step at a time; seven seconds of the
client's copy, frame by frame — the jitter measured above 20 ms and the
delay above it, no frame moving more than 1.12 server steps or less than
half of one (no jump, no stall), every point on the chord of server
positions at most five ticks apart. Unit tests of `Timeline` (the delay
grows with jitter delivered through a sequenced channel; a link 100 ms
slower is caught up at a pace within 10 %), of the samples (between two;
a held value is a sample) and of `Interpolate` (equal ends exact; the
short way round).

### The owned entity is predicted by the game's own movement, and replayed on correction

Stage 116. The entity a client owns (`NetOwner`, set by the server's game
on the entity it spawned for a peer, carried in its spawn) is simulated
ahead on the client and reconciled with the server, through a
`Prediction<I>` the game holds and steps from its fixed tick:
`tick.predict(&mut prediction, input, simulate)`.

- **Inputs by tick.** Each fixed step the client simulates its entity with
  the input it just read, numbers the input by its own step and queues it;
  every frame's replication message carries the newest eight not yet
  acknowledged (`input_redundancy`), so a lost one costs nothing. The
  server holds a client's inputs by number (`server/inputs.rs`) and gives
  one to each of its fixed steps, oldest first — `tick.net.input::<I>(peer)`
  in the server's fixed tick; none waiting is `None`, and the game leaves
  the entity be, never repeats the last (which would move it a step the
  client never took). A queue past `max_buffered_inputs` drops its oldest
  — a client running fast must not queue itself into latency. Each
  snapshot says the newest input simulated (`input_ack`).
- **Rewind and replay.** The predicted entity is not interpolated: its
  server values are kept as a `Correction` (every replicated component the
  server says it has, and the `input_ack` they include). At the next step,
  `Prediction` puts the entity back to that state, drops the
  acknowledged inputs and replays the rest through the same `simulate`,
  then simulates the new input. When both ran the same inputs, the replay
  lands exactly on the prediction — the steady state shows nothing;
  where they differ (a push only the server saw), the server wins.
  `PredictionStats` count corrections, replayed inputs and the distance a
  correction moved the entity. Unity Netcode's predicted ghosts, Overwatch
  and Rocket League replay commands the same way; Gaffer On Games'
  "client-side prediction" is the reference.
- **Where the fixed step is not deterministic** (in `prediction.rs`):
  only the one entity is replayed, by the game's `simulate`, not the
  world's physics step, which moves every body. So `simulate` must read
  only the entity's own replicated state, the input and the step — another
  entity is where it is *now* on the client, not where it was on the
  server at the replayed step; an entity moved by its body's velocity or
  pushed by contacts mispredicts and is corrected — move a predicted
  entity kinematically. `f32` is the same for the same operations in the
  same order on one build; a server built for another architecture may
  fuse multiply-adds differently, an ulp a step, corrected by the next
  snapshot. Errors are not smoothed on screen: a misprediction snaps. Full
  rollback of the whole world (fighting games) is its own design.
- A listen server's own player needs none of this: its entity is the
  server's. `Net::owned_by(world, peer)` finds a peer's entity there.

Pinned by `fanalor-core/tests/prediction.rs`, 150 ms of latency each way
(a 300 ms round trip): the player moves the very step it is pressed,
while the server has not heard; held for two seconds with a turn, over
60 corrections each replaying a round trip of inputs, every one landing
within 1e-5 of the prediction; let go, client and server at the same
place exactly, with only a round trip of inputs still held. And a push
the server makes alone is corrected to: the client ends where the server
put it. Unit tests of the input queue (each input once, in order; a flood
cut to the newest; oversized ones dropped).

### The editor plays a listen server and its clients in one process, over links it conditions

Stage 117. `Window ▸ Network` (`panels/network.rs`) sets how many clients
Play starts (up to three, beside the host) and how bad every link is;
`crate::netplay` runs them.

- **One process.** With clients asked for, Play hosts the editor's own
  world as a listen server — its game plays the host, in the viewport —
  and starts each client as the game run `Headless` on the scene as Play
  found it (the editor's registry, a fresh game from the loaded library),
  joined over an in-memory network; Stop ends them with the session.
  Unity's Multiplayer Play Mode and Godot's "run multiple instances" start
  each client as a process with a window; worlds in the editor's own
  process are stepped in its frame (by the server's clock, paused with
  it), their state is there to show and to read through the bridge, and
  the link is one the editor owns at both ends. What they lack is a
  picture: the renderer draws the editor's one world, so the window draws
  each client as a map of its replicated entities over the server's —
  a client lagging or missing one shows as a dot apart. A client per
  window (a player process joining over UDP) is not done.
- **Conditions** are `Conditioned` on every link, the server's and each
  client's, so a bad link is bad both ways. `LinkConditions` gained a
  bandwidth cap (bytes a second: a datagram waits for the ones before it,
  and is dropped once that wait passes a second, as a router's queue
  drops; counted as `throttled`), and `Conditioned` keeps its conditions
  behind a shared `LinkControl`, so the window turns them live after the
  transports went into their endpoints. Unity's Network Simulator
  (latency, jitter, loss) and Chrome's throttling (bandwidth) are the
  model.
- **Net stats in the profiler**: every frame a session sets `net rtt ms`
  (the largest round trip), `net bytes out`/`in` and `net packets
  out`/`in` (this frame's, the connections' running totals differenced,
  so a counter's average is the rate) and `net peers` —
  `fanalor_core::NET_COUNTERS`. A session stepped inside another's frame
  (`Headless::unprofiled`, the editor's clients) neither ends the
  profiler's frame nor sets the counters, which stay the host's.
  `UiFrame::net` reaches the session from the editor.
- **Bridge**: `net_play` (clients, latency, jitter, loss, bandwidth; a
  field left out is kept, a value out of range refused) answers the
  session — its settings, the server's connections, each client's id,
  connection, replicated entities, snapshots and interpolation delay. The
  counters read back through `profile`. No MCP tool wraps it yet.

Pinned by `fanalor-editor/tests/netplay.rs` (ignored; CI's bridge step runs
it under Xvfb): the editor on a scene with one replicated box, two clients
at 100 ms each way; both join and replicate the box, the server's round
trips read 180–400 ms, `profile`'s `net rtt ms` likewise, `net peers` 2,
bytes and packets both ways; an out-of-range setting refused; Stop ends
the clients. Unit tests of the bandwidth cap (a 10 KB/s link carries ten
1000-byte datagrams a second and drops past a second of queue) and of a
`LinkControl` changing a link from outside.

### A networked sample decides the match where the server is, and predicts only its own player

Stage 118. `games/arena` (made with `cargo xtask new-game arena --title
Arena`, then grown): two to four players race for a coin, first to five.
One game value for every end; what it does depends on where it runs.

- **Where the match is decided** — a dedicated server, a listen server, or
  a run with no session — the rules run (`authority.rs`): a player spawned
  from `prefabs/player.prefab.ron` per peer as it joins (`NetOwner` set;
  the listen host's own player is the `Connected(PeerId::SERVER)` event,
  so one path spawns all), despawned as it leaves; each player moved one
  step by its own input (`tick.net.input`, the host's from its keys); the
  coin taken by whoever reaches it, the round won at its target and
  restarted after a pause. A **client** runs none of it: it predicts its
  own player through `tick.predict` with the same `walk`, and replication
  brings the rest — `Transform`, `Player` (speed and bounds, which `walk`
  reads, so the replay matches), `Score`, and the scene's `Round` entity
  (adopted by id from the level both ends loaded; the coin likewise). The
  scores and the players' colours are drawn on every end from replicated
  state alone (`hud.rs`).
- **Inputs are whole numbers** (`Steer`, two `i8`): two bytes on the
  wire, and the same direction on both ends exactly.
- **Starting a session**: `Session::{Solo, Host, Join}` from the command
  line (`--host`, `--join ADDR`, `--bot`) or, in a browser, the page's
  `?join=ws://…`; a session already running — the editor's network play,
  a dedicated server's — is left alone. The arena's `NetConfig::protocol`
  keeps other games out at the handshake.
- **A dedicated server binary of its own**, `arena-server`, on a seam
  this stage added to `fanalor-server`: `fanalor_server::cli::main(name,
  |args| app)` is the `fanalor-server` command line and run, with the
  game's app and a chance to set defaults (its first scene, its protocol)
  on the parsed `args` — the way a game builds its player on `App::run`.
  `fanalor-server`'s own binary is now that call with no game. On the web
  the server binary builds to nothing.
- **Found by the match**: a predicted entity's non-interpolated
  components (its score) were being held back with its position; only the
  interpolated ones (where it is) are the client's own now, the rest apply
  as they arrive.

Pinned by `games/arena/tests/match.rs` (in `cargo test --workspace`, no
display): `arena-server` started as a process on a free UDP port, two
headless bot clients joining it by `udp://` and playing until a round is
won — both see the same winner, a client, at the target, the same scores,
the server's log saying it decided it, and a second of each client's
inputs simulated by the server. `tests/plugin.rs` (the template's): the
library loaded as the editor loads it, the solo player spawned and walked.
`crates/fanalor-player/web/test/arena.mjs` in CI's web job: the arena's web
build, on WebGPU and WebGL2, joins a native `arena-server` over WebSocket
from its page's `?join=`; the server spawns the page's player and the page
logs that it predicts it. Guide chapter `docs/guide/08-networking.md`,
whose checked blocks run the match test and the server for two seconds.
### Each client is sent what is near what it watches, and what leaves is despawned on it

Stage 127. `ReplicationConfig::interest: Option<Interest { radius,
cell_size, hysteresis }>` — `None`, the default, sends what stage 114
sent, every replicated entity to every client, with two bytes more on
the wire: the snapshot's cull list, empty (one byte), and the schema's
interest flag (one byte, once). Pinned: with a radius covering
everything, every snapshot is the same size as with `None`, frame by
frame, and the client ends with the same world. Only the server's is
read. The wire change is `REPLICATION_WIRE_VERSION` 2, which the
handshake checks (`NetConfig::layer_version`, in the fingerprint): a
0.3 peer is refused with `ProtocolMismatch` at connect rather than
failing every snapshot after it. Bump it on any change to a
replication message.

- **Relevance.** An entity is relevant to a client when it is within
  `radius` of one of the client's *interest points* — where the entities
  it owns (`NetOwner`) are, plus the points the game sets for it
  (`tick.net.set_interest_points(peer, points)`: a spectator's camera, a
  scout's sight; replaced by the next call, dropped when the peer leaves,
  refused for a peer not joined, at most `MAX_INTEREST_POINTS` (16) —
  each is a grid query every snapshot)
  — or when it is `Replicated { always_relevant: true }`, or it has no
  `Transform` (the match's state has nowhere to be far from). A
  `Replicated::relevance_radius` replaces the session's radius for one
  entity. The owned entity's root is always relevant to its owner,
  wherever it is: a client never loses the entity it predicts. Both new
  fields are `#[serde(default)]` and unwritten at their defaults, so every
  scene written before reads and writes back unchanged; the inspector's
  Replicated section edits them with the priority. Unreal's
  `bAlwaysRelevant` and `NetCullDistanceSquared` per actor; Unity
  Netcode's distance-based visibility and Godot's per-peer
  `MultiplayerSynchronizer` visibility are the same switch with a
  callback where this has a grid.
- **The grid, not per-pair distance** (`interest/grid.rs`): a uniform
  grid over the replicated roots, rebuilt each snapshot (a thousand hash
  pushes is cheaper than tracking which entity moved out of which cell,
  and a rebuilt grid cannot drift), and each client reads only the cells
  within its leave radius of each of its points. Unreal's replication
  graph keeps the same grid node (`UReplicationGraphNode_GridSpatialization2D`).
  Per-pair distance is clients × entities every tick; the grid is entities
  once plus each client's neighbourhood, and the snapshot that follows
  reads only the relevant entities too (it read all of them before, to
  find what was due). A cell size far below the radius would make the
  range larger than the occupied cells, and the query reads those instead;
  an entity with its own radius larger than the session's is checked
  against every point, as no cell range covers it. Measured in release
  at 1000 entities over a 400-unit map, radius 30, one point per client
  (`fanalor-bench`, `interest/…`, two runs): at **8 clients** the grid's
  rebuild and queries take 22–33 µs and the per-pair check 14 µs — eight
  thousand distances are cheap, and the rebuild is a fixed cost; at **64
  clients** the grid is 60 µs and the pairs 124 µs, the grid flat in
  clients where the pairs grow with them (and with the map, at a constant
  density). Either is under 5 % of the frame. What interest buys is the
  frame: a server step replicating the thousand moving entities to 8
  clients is **0.71–0.76 ms with interest, 3.5–3.8 ms without** — the
  snapshots read 20-odd relevant entities each instead of a thousand. The
  grid is kept for the shape the plan is going to (more clients, larger
  maps), and because what it costs at 8 is noise. Its cells hash with one
  multiply (`CellHasher`; SipHash was a third of a rebuild) and keep their
  lists across rebuilds.
- **Hysteresis.** An entity enters at `radius` and leaves past
  `radius × (1 + hysteresis)` (0.1 by default), so one on the edge is not
  despawned and spawned every tick (pinned: moved back and forth across
  the radius for four seconds under loss, the client keeps one copy).
- **Hierarchies follow their root.** A replicated child is relevant
  exactly when its topmost replicated ancestor is — placed by the root's
  position, not its own — so a client never holds half a hierarchy (a
  turret without its tank). The hierarchy itself is not replicated, so a
  client's tree can be one the server has since changed: when a culled
  entity is set aside, a replicated child of it on the client that the
  server still sends (it was moved off on the server) is unparented and
  left in the world, not despawned with it.
- **Leaving is a cull, sent as a despawn is**: in every snapshot until
  one carrying it is acknowledged (`culled`, beside `despawned`), and the
  client despawns the entity and everything under it. Unreal closes the
  actor's channel and destroys the actor on the client, and so does this
  — nothing out of interest is left in a client's world to draw, collide
  or be found by a query. But a spawn brings back only replicated
  components, and an entity of the level carries more on the client (the
  sprite it was loaded with, a prefab instance's overrides, its children
  that only draw); destroyed outright, it would come back bare. So the
  client sets its own state aside first (`client/stash.rs`): the entity
  and its non-replicated descendants as records, by `SceneId`, without
  the replicated components (the spawn brings them whole, and one the
  server removed meanwhile must not come back). Unreal loses a startup
  actor's non-replicated state this way; keeping a hidden copy in the
  world instead would have every system skip it.
- **Entering is a spawn**, with full state: a fresh view per client, so
  every component the server has is due (a component changed or removed
  while away arrives as it is now — pinned), acknowledged like any spawn.
  The client spawns it from what it set aside under that id (same ids,
  parents resolved once per snapshot), else by prefab, else bare, then
  lays the replicated components over it. An entity is not sent again
  while its cull is unacknowledged: a spawn overtaking its own cull would
  be despawned by it. An acknowledgement of a snapshot older than a view
  is of a copy the client no longer has, and is ignored (the same now
  holds for `resync`).
- **Despawned while away**: the server remembers per client which
  entities it culled and the client acknowledged, and sends those a real
  despawn, so the client lets go of what it set aside. A client that
  joins late sweeps the level's replicated entities it was never sent
  (stage 114's first complete snapshot) into the same store rather than
  destroying them — under interest, never sent may mean only far away —
  and spawns the level's copy back when one comes near. Those have no
  number the server sends, so no despawn reaches them: they are let go of
  when their level goes — a scene change lets go of every one
  (`ReplicationClient::forget_unsent`, called by the loop), a region
  unloaded of its own alone (`forget_unsent_of`, with the ids of the
  replicated entities the region spawned, noted as each landed, so one
  swept while the region was still loading is let go of too; stage 130 — it had let go of every swept entity, so a still-loaded
  level's came back by prefab or bare). That covers a region loaded
  before joining, whose entities carry fresh ids the server never sends.
  One the server despawned before the client joined is kept until then.
- **References** (`SceneRefs`: a joint's other body, a camera target) to
  an entity out of interest name an id the client does not hold; they
  resolve the way a reference to any id not yet spawned does, once both
  are relevant — a joint to a body out of interest joins nothing on that
  client (`joint_ends` finds bodies by id every step) until it is back. A game whose client-side logic needs the target relevant
  marks it `always_relevant` or gives it a radius.
- **Budget**: an irrelevant entity costs a client nothing — no view, no
  bank, no bytes; the relevant ones are taken by banked priority within
  `bytes_per_snapshot` as before (pinned: 300 entities moving far away
  and 20 near under a 600-byte budget, every snapshot complete).
- **Editor**: `Window ▸ Network` shows each client's relevant entities
  in the server's table and draws each client's interest radius round its
  points on its map; `net_play` answers `relevant` per server peer; the
  profiler's `net relevant` counter sums them. `games/arena` opts in at a
  radius of 20 (its floor is 17 × 9: everything stays relevant, the grid
  still runs end to end) with its coin `always_relevant`; its match test
  checks the server culls by interest and each client holds all four.
- **Not yet**: interest by anything but distance (teams, line of sight,
  a room graph — Unreal's other replication graph nodes); dormancy (an
  entity at rest kept relevant but not compared each tick); the editor's
  network play setting interest itself (it hosts with the default config,
  so a game's interest applies to a dedicated or listen server it
  starts).

Pinned by `fanalor-core/tests/interest/` (split by concern in stage 134):
entering at the radius and leaving past it under 20 % loss, back again
where the server has it, and
let go of once despawned while away; what a late joiner swept let go
of at a scene change; a child the server moved off its culled parent
left in the world; the edge held for four seconds with
one copy; always-relevant, positionless and own-radius entities; the
owned entity's far root and a hierarchy that comes and goes whole;
the owner despawned and a spectator point set; a level entity back with
its sprite, a changed component and a removed one; the budget; the
same snapshot sizes and world as `None`; a client joining late;
(`tests/replication.rs`) a peer on the previous wire version refused;
(`tests/streaming_replication.rs`) a region unloaded letting go of what
was swept of it while the level's far door is kept and comes back with
its sprite. Unit tests of
the grid (radius, leave radius, own radius, a tiny cell, negative cells),
the stash (kept but for the replicated components, a replicated child
kept on its own, let go of), the view (a cull acknowledged, an old
acknowledgement missing a new copy), `Interest`'s checks, `spawn_records`
and `Replicated`'s format.

### A shot is tested where its shooter saw the target, no further back than a bound

Stage 128. A client draws remote entities a jitter buffer behind the
newest snapshot (stage 115), which is a round trip and that buffer behind
where the server has them. A server that tested a client's shot against
the world as it is now would make every player lead their target by
their own latency. So the server keeps the recent past of what can be
shot and tests each shot there.

- **What is remembered**: entities marked `LagCompensated` (fanalor-scene,
  a unit marker beside `Replicated`; registered, `"LagCompensated": ()`
  in a file; the inspector's checkbox under *Replicated*, shown on any
  replicated entity or one already marked). Each server tick, after the
  fixed step, the loop records every marked entity's `Collider` and
  `Transform` (`PoseHistory::record`, `fanalor-physics2d/src/rewind.rs`) as
  that tick — the tick the snapshot carries, so the history and what the
  client draws are the same values. The *shape* is recorded with the pose
  (a `Collider` is `Copy`; a crouch that swaps the box is tested at the box
  it had). Sorted by entity, binary-searched; the ring reuses its oldest
  tick's storage. A tick not after the newest (a new session) starts it
  again. Unity Netcode's `PhysicsWorldHistory` keeps every collider; Source
  keeps only players; this keeps what the game marks, so the walls cost
  nothing and an unmarked game costs an empty query a tick.
- **The view time travels with each input** (`ViewTime`: the server tick
  and 256ths of the next, a few bytes; `ReplicationClient::queue_input`
  takes it from the `Timeline`'s drawn moment when the input is made —
  the frame the player was looking at). Per input, not per message or from
  an RTT estimate: the server's input queue keeps each input's moment and
  `ReplicationServer::view_time(peer)` is the one of the input this step
  simulates. Valve computes the target from `cl_interp` and the latency
  the server measures; reporting the drawn moment instead covers the
  measured, moving jitter buffer of stage 115 exactly, which a fixed
  `cl_interp` does not have. **Wire version 3** (`REPLICATION_WIRE_VERSION`):
  the input list's entries grew the moment, so a 0.4-stage-127 peer is
  refused at the handshake.
- **The bound** (`LagCompensation { history, max_rewind, slack }`, a
  field of `ReplicationConfig`, on by default; only the server's is
  read): the reported moment is the client's word, so
  `LagCompensation::target` takes it no later than the newest tick held
  (a client claiming the future gets the present) and no further back
  than what the server *measured* of that client allows —
  `LagCompensation::allowed` of a `MeasuredLag`
  (`ReplicationServer::measured_lag`): `rtt + 4 × rtt_variation` (TCP's
  RFC 6298 bound on a round trip; fanalor-net's connection now keeps
  `RTTVAR` beside the smoothed RTT, `ConnectionStats::rtt_variation`),
  plus two snapshot intervals (a client's jitter buffer is its worst
  staleness — up to an interval of waiting for the next snapshot, plus
  the jitter — and one interval on top), plus the ticks that input
  waited in the server's queue (`InputQueue` notes each input's arrival
  tick), plus `slack` (50 ms: the frame an input waits for the client's
  fixed step, jitter the buffer saw and the round trip did not) — capped
  by the absolute `max_rewind` (500 ms); `PoseHistory` then takes it no
  earlier than its oldest tick (`history`, a second, Source's). A view
  lags the server by a round trip, the jitter buffer and the queue wait:
  a fixed bound alone is either too tight for a slow link and sparse
  snapshots (the first 200 ms bound sat exactly at the cap at 40 ms each
  way with a snapshot every three ticks, and missed a fifth of perfectly
  aimed shots at 60 ms each way or 100 ms at every tick) or lets a quick
  client claim a slow one's past. Relative, a player is rewound as far
  as their link really is; the cap is what a *target* can feel at worst
  — shot behind cover half a second after reaching it, by someone whose
  link truly is a 300 ms round trip with a 100 ms buffer, past what an
  action game is played over. Source rewinds by its client's
  `cl_interp` plus measured latency up to `sv_maxunlag` (one second);
  Overwatch favours the shooter within a bound and makes the rest lead.
  Pinned: with `max_rewind` 50 ms, shots are tested three ticks back at
  most and the laggy shooter misses; a forged client claiming the full
  cap on a quick link is held under ten ticks.
- **The query** (`fanalor-physics2d/src/rewind/rewound.rs`): `Rewound` — the
  same `ray`, `cast`, `point` and `overlap_aabb` as `query`, reading a
  table of past poses in place of the world's. Each marked collider is put
  between the two recorded ticks around the moment with the `Interpolate`
  the client draws with (so the history interpolated is what the client
  interpolated), everything unmarked is read where it is now. The live
  world is never changed: `query`'s collider walk takes an optional
  pose table (`query/poses.rs`), so there is nothing to swap in and out,
  no state another system or a panic halfway could see. Source moves its
  players back and forward around the test
  (`StartLagCompensation`/`FinishLagCompensation`), which is cheaper per
  query and needs every reader of a position to know a rewind is on;
  Unity tests against a copied collision world. A table of a hundred poses
  is the cost of one rewound query — measured below.
- **Who is there**: an entity spawned after the moment (not in the tick at
  or before it) is not; one despawned since is not either — it is not in
  the world to report, as in Source, where a player gone is gone from
  every rewind, and a hit on an entity that no longer exists would hand
  the game an id it cannot use. One recorded before the moment and not
  after (it lost its collider) is held at the earlier pose.
- **Interest** (stage 127) is enforced: `Net::rewound` hides every
  collider the server replicates — marked or not — that was not relevant
  to the peer at the last snapshot: the client had no copy of it to aim
  at. Read from the relevance set the snapshot already built, so it is a
  set lookup per replicated collider; what is not replicated (the
  level's walls, loaded on every end) stays, and a peer that is not one
  of the server's clients (the listen host) or a session without
  interest hides nothing.
- **Moved in the fixed tick**: poses are recorded after each fixed step,
  so a lag-compensated entity moved in the per-frame `update` is in the
  history only from the next step, and the guide says so.
- **Through `tick.net`** (`fanalor-core/src/app/tick_lag.rs`):
  `rewound(world, peer)` in the server's fixed tick — the world as `peer`
  saw it when it made this step's input; the world as it is for a peer
  with no input this step, the listen host, off a server, or with lag
  compensation off. `rewind_target(peer)` says the tick it chose,
  `rewound_to(world, tick)` rewinds to a tick of the game's own within the
  same bound, `pose_history()` reads the ring. The shooter is where it is
  now: it predicted itself, so the server's copy is where it fired from.
- **The arena zaps**: a player zaps the nearest other player in reach
  (`games/arena/src/zap.rs`; `Steer` grew `zap: Option<(i8, i8)>`, the
  keys' `zap` action (Space) or the bot always, a second's cooldown on the server); a
  zap that lands is worth a point. The server fires it from where the
  shooter stood before the step's walk, as its client aimed, into
  `tick.net.rewound`, and logs how many ticks back and whether the same
  ray at the live world would have missed. Players gained a `Collider` and
  `LagCompensated` in their prefab (no body: statics never pair).

Measured in release (`fanalor-bench`, `lag/…`, 100 lag-compensated boxes
over a second of history, ten unmarked walls; two runs): a **rewound
ray is 13–18 µs**, the same ray at the live world 5–7 µs — the table of
a hundred past poses (two binary searches and an interpolation each, one
hash insert) is most of the difference, and is made once per
`rewound`, so a game testing several shots of one input asks once and
casts many. Recording the hundred each tick is 2.6–4 µs. A zap a player
a second at 60 Hz is noise beside a frame; a server testing every
client's every input against a hundred targets (8 × 60 a second) spends
under 1 % of its time there.

- **Not yet**: rewinding anything but colliders (an animation's hitboxes
  per bone, a sprite's frame); a rewound physics *step* (projectiles flown
  in the past); relevance at the view time rather than at the last
  snapshot (an entity that entered interest within the rewind is hittable
  a few ticks early); a newly spawned entity is drawn at its spawn pose
  for one interpolation delay before the server's history says it
  existed, so a shot aimed at it in that time misses (the spawn sample
  could be taken as valid from the moment it is first drawn); the editor
  drawing a rewound pose.

Pinned by `fanalor-core/tests/lag_compensation.rs`, 40 ms each way: a
client aiming at a target moving up to 8 units a second where it draws
it — every shot hits the rewound world, most miss the live one, rewound
5–12 ticks; at least 99 % of perfectly aimed shots hitting at 40 ms each
way with a snapshot every three ticks, 60 ms with every three, and
100 ms with every tick; a client forging the full cap's claim on a quick
link held under ten ticks by its measured lag; `max_rewind` 50 ms
holding every rewind to three ticks; no history, every query live; a
far target and a far unmarked collider out of interest both hidden.
`games/arena/tests/match.rs`: one of the two bots, its sends 60 ms
slower, lands zaps the server tested further back than the other's
(four ticks and more, the other's two or so), none past twelve (its
measured lag allows about ten); an
input made before its client drew anything carries no moment and is
tested at the present. Unit
tests of the ring (`rewind/tests.rs`: past pose hit and present missed
and the reverse, interpolation between two ticks, spawned after,
despawned, wraparound and the oldest clamp, newest-or-later and empty =
live, unmarked live, every query, hidden, the recorded shape, a tick
going back), of `ViewTime` and `LagCompensation` (in the bound, the far
past clamped at the cap, a quick link held to its measured lag and each
measurement widening it, the future clamped to now), of the input queue
(each input's own view time and wait; none without input), and of
fanalor-net's round-trip variation (measured on a jittery link).

### Before the match the server holds a lobby; on a LAN a server answers a probe

Stage 129. Two pieces in `fanalor-net`, both optional, wired through
`tick.net`, and a screen in `fanalor-core` that drives them.

- **The lobby** (`fanalor_net::lobby`): a `Lobby` — slots
  (`max_players`), a minimum to start (`min_players`), entries in join
  order (`peer`, `name`, `ready`), a host, a phase (`Waiting`,
  `Playing`) — held by the server and changed only there, by its rules:
  a join under a name (sanitised: see **Names** below; then made
  unique as `Ada 2`); ready, before the match; start, by the host, only
  with every player ready and enough of them; a leave.
  `LobbySession` pumps it with the endpoint (`receive` after the
  endpoint's, `send` before its flush — the loop does both): the server
  sends every player the whole lobby whenever it changed, a client
  mirrors it and asks (`Hello { name }`, `Ready`, `Start`). Both ends see
  the same `LobbyEvent`s (`Joined`, `Left`, `Renamed`, `ReadyChanged`,
  `HostChanged`, `Started`, `Finished`, and to a client `Refused`,
  `Closed`), derived on both by diffing the lobby before and after —
  leaves first, then joins and changes, then the phase, so `Started`
  comes after every `Joined`. What this end's player does is an event
  of the next frame, as everyone else's is. What "start" does is the
  game's: the engine says when (the arena spawns a player per entry).
- **Names** (`lobby/name.rs`) are untrusted text drawn beside others,
  so Unicode's own tools decide, not a hand-written list: every format
  character (general category Cf — zero-width ones, bidi overrides and
  isolates, a BOM, tags) goes, but a ZWJ between two emoji and VS16
  after an emoji or a keycap digit; control, private-use and
  unassigned code points too; NFC before the cut, so a name is cut
  between characters as typed; at most `MAX_MARKS_PER_BASE` (3)
  combining marks on a base (Vietnamese needs two; Zalgo is capped);
  uniqueness by the compatibility caseless match (D145: NFKC with full
  case folding — `ＡＤＡ`, `ADA`, `ada`, `STRASSE`/`straße` are one
  name). `unique_name` never answers longer than its cap, and
  `max_name_chars` is always at least the digits of `max_players`, so a
  full lobby's names can all be told apart. Leaf crates:
  `unicode-normalization`, `unicode-general-category`, `caseless`.
- **Bounded snapshot.** The whole lobby goes in one message, so its
  worst case — every slot, every name at its longest in four-byte
  characters — must fit: `max_name_chars` gives way in a lobby so large
  it would pass `MAX_LOBBY_SNAPSHOT` (60 KiB, under the default 64 KiB
  message limit; 255 slots take 58-character names), and
  `LobbyConfig::net_config` raises a smaller `max_message_size` to that
  constant — not to this config's own worst case: the limit is in the
  fingerprint, and a client and a server with other slots or name
  lengths must make the same session.
- **Peers are counted out by the session, not by events.** A server
  ignores lobby messages from a peer no longer connected (a hello and a
  goodbye read in one receive would otherwise leave an entry nobody
  takes out, a slot lost for good), and at the end of every receive
  drops the entry of any non-host peer not connected. A connected peer
  that has not said hello within `LobbyConfig::join_deadline` is cut
  off, so silent connections cannot hold every session slot. The
  deadline is the session's `NetConfig::timeout` plus `JOIN_GRACE`
  (2 s): 12 s by default, and `join_timeout` may lengthen it, never
  shorten it below that — a client the session keeps through an outage
  must not lose its join to the same outage. With the lobby on, `tick.net`'s replication
  server replicates only to lobby members
  (`ReplicationServer::set_audience`): a peer not in it — not yet
  joined, or refused and waiting out its grace — is sent nothing of
  the match, which keeps `LateJoin::Refuse` true.
- **A lobby made on a session under way catches up**: a listen host's
  own player is in at once, a client already connected asks in at the
  next send, and a server gives connected peers the join deadline from
  then. `tick.net.enable_lobby` while a session's lobby runs leaves it
  be (rebuilding it would empty the room and cut every client at the
  join deadline), warns, and keeps the config for the next session.
- **A match started and finished between two snapshots** is still both
  events: the lobby counts the matches it started (`Lobby::matches`,
  on the wire), the diff emits `Started` then `Finished` when the count
  moved, and a client diffs each snapshot it reads in turn (and none
  read after its goodbye).
- **Its own channel**, reliable-ordered (`LobbyConfig::channel`, 6:
  after the game's three and replication's three), not the game's
  reliable channel — a lobby message must never be in the game's
  `received()`, as a snapshot is not. Its wire is versioned
  (`LOBBY_WIRE_VERSION` 1) in a field of its own,
  `NetConfig::lobby_version`, hashed into the handshake fingerprint
  behind a tag so it cannot collide with replication's
  `layer_version`: a client with another build's lobby, or none, is
  refused as `ProtocolMismatch` at the door. `NetConfig::fingerprint()`
  is public now: discovery advertises it.
- **Decided**: a full lobby, and a join while the match is played with
  `LateJoin::Refuse` (the default), are told why
  (`LobbyRefusal::{Full, MatchUnderway}`) on the lobby channel and cut
  off after `refusal_grace` (2 s) unless they leave first — a reason
  sent with a kick would be lost with the connection. `LateJoin::Play`
  lets them into the match (the arena's: drop-in, drop-out); a spectator
  queue is not built. The host is a listen server's own player — its
  leaving is the session ending, which closes every client's lobby
  (`Closed`); no migration. On a dedicated server it is the first
  player in, passed to the next in join order when they leave; the
  server's game may also start the match itself (`start()` there needs
  readiness, not a host's word) — the "admin flag", which a game's
  server binary owns. `finish()` (server) ends the match: back to
  waiting, nobody ready. A message that does not decode gets its
  sender kicked; a snapshot no server would send (a peer twice, more
  entries than slots, a host not in it) is dropped by the client, and
  its names are sanitised again.
- **Where it sits.** UNET's `NetworkLobbyManager` (slots, ready flags,
  `minPlayers`, the match started when all are ready) is the shape;
  Godot's multiplayer demos and renet's examples write the same thing
  as game code with RPCs, and Unity's Lobby and Steam's lobbies are
  online services (a non-goal: no matchmaking, no relay). Engine code
  because every networked game needs the same bounded, versioned
  protocol, and the names it shows are untrusted input; the game's part
  — what start loads, who spawns — stays the game's.
- **LAN discovery** (`fanalor_net::discovery`, native only): a host with
  `HostOptions::discovery: Some(Advertise { port, name, game, limits })`
  answers probes on a socket of its own (`DEFAULT_DISCOVERY_PORT` 7779,
  one above the WebSocket port), polled with the session; a client's
  `LanSearch` (or `tick.net.discover`) broadcasts a probe to
  `255.255.255.255` and any `targets`, again every `resend` (500 ms),
  and lists who answered — `ServerInfo { name, game, players,
  max_players, in_match, compatible, udp, websocket }` — until its
  `timeout` (1.5 s). `compatible` is the protocol version and the
  fingerprint the client would join with (`Net::session_fingerprint`:
  replication's channels and the lobby's in); another build is listed,
  greyed by the screen, and would be refused at the handshake. A probe
  names its game, and a server of another game does not answer.
  Mirror's and UNET's `NetworkDiscovery` (a broadcast on a known port,
  unicast answers, a key/version) is the shape; the fingerprint is our
  key, so "same game, other build" is shown rather than hidden.
- **Untrusted, bounded, no amplification.** A probe is exactly
  `PROBE_SIZE` (192) bytes, padded; an answer is at most
  `MAX_ANSWER_SIZE` (131: fixed fields, a 32-byte game id, a 64-byte
  name), asserted at compile time to be no larger — a forged source
  gets back no more than it sent. Answers are token-bucketed per source
  IP (a burst of 4, then 2 a second) and in all (128, then 64 a second),
  over a table of at most 1024 sources (idle ones forgotten to make
  room; with none idle, a new source is not answered); at most 64
  datagrams are read a poll. Anything of another size, magic, version or
  kind is dropped unread and counted (`DiscoveryStats`). A client takes
  only answers carrying its own probe's nonce, at most 64 servers, and
  sanitises the names it shows. A server is listed once per address and
  game ports, not per answering socket, so an answer for other ports
  never replaces it. Read errors about another datagram (Windows'
  `WSAEMSGSIZE` for one too long) neither end a search nor warn every
  tick — `udp.rs`'s `is_transient` decides for both ends — and a game
  id past `MAX_GAME_ID` is matched as cut, as its probe carried it.
- **The local network only, by default** (`DiscoveryScope::Local`, in
  `Advertise::scope`): a responder answers private, link-local and
  loopback sources (`10/8`, `172.16/12`, `192.168/16`, `169.254/16`,
  `127/8`, `100.64/10` — shared address space, carrier NAT and mesh
  VPNs such as Tailscale's, never publicly routed — `fc00::/7`,
  `fe80::/10`, `::1`, and IPv4-mapped ones) and
  drops the rest unread (`DiscoveryStats::out_of_scope`). A broadcast
  never crosses a router, so every probe a LAN game wants comes from
  those ranges; a public responder serves only strangers — scanners,
  and forged sources the rate limit alone would still answer a
  trickle. `DiscoveryScope::Anyone` (`fanalor-server
  --discovery-public`) answers everyone, for a server probed by
  address across networks; listen hosts from the lobby screen keep the
  default.
- **The probe socket is a warning, not a failed host**: a second server
  on one machine cannot bind 7779 (std has no `SO_REUSEADDR`), and is
  hosted, off the lists, with the reason logged. Container networks
  and some VPNs drop broadcasts: `SearchOptions::targets` probes named
  addresses (a subnet's broadcast address, `127.0.0.1`), which is how
  every test here probes.
- **The web**: no UDP, so `LanSearch::start` and
  `DiscoveryResponder::bind` are `DiscoveryError::Unsupported` there
  (the API compiles for `wasm32`); a page joins by address. The lobby
  works over the page's WebSocket as natively.
- **The lobby screen** (`fanalor_core::lobby`, the options screen's
  pattern): `assets/prefabs/lobby.prefab.ron` — a menu page (Name, Host,
  Find on LAN and its `Servers` list, Address, Join) and a room page
  (`Players`, Ready, Start, Leave), parts found by name
  (`prefab_parts::Parts`, now shared with the options screen).
  `LobbyScreen::open(tick, &LobbyScreenConfig)` turns the lobby on if
  the game has not; `update` hosts (a listen server, advertised as
  "<name>'s game"), searches, joins from a row or the address, readies
  and starts, shows the page the session calls for, greys Start for all
  but a host who may start, and answers `LobbyOutcome::Started` in the
  frame the match begins. A row is two texts, the name (`Server
  label`, `Player label`) and the screen's words about it (`Server
  detail`, `Player detail`: "1/4 · full", "you · host · ready"),
  right-aligned in another colour, so a name like "Eve host" reads as a
  name only. Those and `Status` are not rich (`rich: false`), and the
  screen escapes the words where a game's own prefab makes them rich
  (`markup::escape`): a peer's name is never read as `[size=…]`,
  `[color=…]`, `[font=…]` or `[icon=…]`. The parser itself shows a
  `[size=]` past `markup::MAX_SIZE` (4096) as written. The list rows are copies of the prefab's
  template rows, kept hidden and stamped again when what they show
  changes. On the web Host and Find are greyed. `cargo xtask new-game`
  copies the prefab, with a test (`tests/lobby.rs`) that hosts, readies
  and starts from it.
- **`fanalor-server`**: answers probes by default (`--discovery
  PORT|off`, `--discovery-public`, `--name`, `--game`), holds a lobby
  with `--lobby`, `--min-players`, `--max-players`; both sets of flags
  are read in any order and laid over what a game's server sets
  (`ServerOptions::lobby`, `HostOptions::discovery`) by
  `Args::apply_flags`, so the command line wins. It writes `discovery
  PORT` to its port file. **`games/arena`** starts on the lobby screen (`--solo` to
  play alone): two to four players, drop-in; its bots ready up and,
  hosting, start; the server spawns a player per entry at `Started` and
  per late join, and falls back to spawning on connect for a session
  with no lobby (the editor's network play).
- **Not yet**: host migration; a spectator queue for late joiners;
  kicking or banning from the lobby screen; a password; teams or slots
  with roles; chat; matchmaking, NAT punch-through, relays (0.4's
  non-goals); IPv6 discovery (the probe socket is IPv4, multicast would
  be the IPv6 way); several servers on one machine sharing the probe
  port; a server id in the answer (one server answering on two
  interfaces — broadcast and a loopback target — is listed twice, once
  per address, and a forged answer for a server's own address and ports
  replaces its entry: a nonce seen on the LAN is enough to forge one);
  confusable scripts in names (Cyrillic `а` for Latin `a`: UTS #39's
  skeletons would be the tool).

Pinned by `fanalor-net/tests/lobby.rs` over a lossy memory network: two
players joining (names cleaned and made unique), readying, the
non-host's start refused, the host's started everywhere with every
`Joined` before `Started`, `finish` back to waiting; a full lobby
refusing a third with its reason, which leaves; a late joiner refused
or playing by `LateJoin`; a dedicated server's host passing on; a listen
host hosting and its shutdown closing a client's lobby; a client of
another lobby version, and one with none, refused as `ProtocolMismatch`;
a malformed lobby message getting its sender kicked; a match started
and finished between two snapshots seen as both events.
`fanalor-net/tests/lobby_peers.rs`: a hello and a goodbye in one server
receive, four times over a two-slot lobby, leaving no entry; a peer that
never says hello cut off at its join deadline, its slot free.
`fanalor-net/tests/discovery.rs` over loopback (a directed probe — the
same packet a broadcast carries): a server found with how to join it;
another build listed incompatible and another game not listed; 200
probes from one source answered 4–6 times, none larger than a probe;
junk of every size dropped unanswered while a real probe gets through; a
search with nobody there finishing empty at its timeout. Unit tests of
the names, the state machine, the wire (round trip, impossible lobbies
refused, random bytes), the config (fingerprint moved, channel taken
over, limits), the packets (round trip, the largest answer no larger
than a probe, names cut on a character boundary, wrong size, magic,
version, kind, random bytes) and the limiter (burst then rate, the
total shared, the table bounded). `fanalor-core/tests/lobby.rs`: a
listen host and a client readying and starting through their ticks,
no lobby message in the game's `received()`, the host's stop closing
the client's lobby; a host found on the LAN by a client that can join
it and listed incompatible to one without the lobby, whose join is then
refused; with a lobby, replication only to its player, not to a
connected peer that never joined, which is then cut off at the join
deadline. `lobby/screen/tests.rs`: the shipped prefab's pages and
templates; hosting alone, Ready, Start → `Started`, Leave back to the
menu; a second screen finding the first on loopback and joining from
its row. `fanalor-server/tests/session.rs`: the binary found by a probe
under its `--name`. `games/arena/tests/match.rs`: the arena's server
found on the LAN as a compatible arena with no one in, two bots readying
up and the first in starting the match, then playing it as before.

### The 0.4 stages played together (stage 130)

Each 0.4 stage (119–129) was reviewed alone; this pass ran the whole: every
suite as CI does, the games played headless and shot, and the stages made
to meet in throwaway probes — kept as tests where they found something.

- **Found and fixed.** A networked build's opening level had fresh ids, so
  no client entity was the server's (*Both ends hold the level under the
  file's ids*, under replication above) — the arena's coin invisible and
  its bot idle on native and web. A region unloading let go of every swept
  level entity, not its own (interest, above). An MCP run's screenshot drew
  HUD buttons unlaid out, in their sprites' white (the screenshot section).
  Test scratch folders were never removed and filled the disk (testkit
  section). The new benchmarks of a few microseconds or less
  (`keyframes/sample`, `keyframes/blend`, `lag/*`, `interest/grid` ×2)
  spread 24–74 % over three runs taken while another build shared the
  machine; they now take three times the samples (`Config::steady`: a
  median of more is not moved by a few bursts slowed whole) and keep
  their limits. An A/A over six runs with nothing else running (the
  one-minute load average 4.1, 2.7 and 2.0 at the first three runs as the
  build before it wound down, under 1.5 from the fourth; `fanalor-bench
  noise`, best of three against best of three) found every benchmark's A/A under 10 %, each within its limit
  but `interest/server-frame-without` (7.5 %), raised from 15 to
  `noise::suggest`'s 20.
- **Met and held** (probes; the first two kept as tests in
  `fanalor-editor`): a base's instance and its variant's multi-edited
  together, each overriding against its own prefab and the base's edit
  still reaching what neither overrides; a variant instance duplicated —
  numbered, still the variant's, its overrides copied; a lag-compensated
  `CharacterBody2D` moved by `move_and_slide`, hit where its shooter saw
  it; the character example's blend tree, crossfades, landing squash,
  crate push and a rotated camera, shot headless; the editor and the
  platformer built together, the editor loading the game under its stamp;
  the hot reload test with every new component type in the stamp.
- **Needs no code.** A rotated camera and interest: relevance is a radius,
  which a view's turn does not change. Multi-editing an animator's layers
  or trees: they live in the `.animator.ron`; the component's runtime
  state is not serialized, so nothing of it is written across.
- **Not yet**: a joint's break replicating (the joints section); camera
  shake in the editor's three-client network play was read, not run — a
  shake is per camera entity and view-only, each client's world its own.

### 2D types are named for their dimension, and scene files are version 2 (stage 132)

The first 0.5 stage: no 3D yet, only the names that leave room for it and
the format change that carries existing files across. The shape is the
"Naming" and "The migration" parts of "3D: a parallel subsystem"; this is
what was built and where it differs.

- **One spelling per registered name.** Every component type the engine
  registers has `pub const NAME` (the sample games' and the `new-game`
  template's do too), and the registry, the prefab compare/apply/fragment/
  adopt code, `format/texture_paths.rs`, the inspector, the MCP server and
  the replication client's stash name components through it.
  `tests/registered_names.rs` scans every crate's and game's `src/`,
  `examples/`, `benches/` and the template (test modules aside) for a
  registered name quoted — or quoted inside a string, `\"Sprite2D\"` —
  outside its const, a game's own `NAME`s held to that game's code; the few
  that are not the component — a new text's content, the editor's default
  entity names, the lobby's "Name" field — are listed in the test with why.
  The migration table (`RENAMES`, and only it) is the one other place,
  on purpose: it is history.
- **The renames** (ARCHITECTURE "Naming", the table): `Transform2D`,
  `Camera2D`, `Sprite2D`, `RigidBody2D`, `Collider2D`, `WorldTransforms2D`,
  `world_matrix_2d`/`world_transform_2d`/`set_world_transform_2d`/
  `parent_matrix_2d`; in `fanalor-render` `View2D`, `Vertex2D`, `Mesh2D`;
  clip properties `Translation2D`/`Rotation2D`/`Scale2D` and
  `PointLight2DColor`/`Intensity`/`Radius` with `#[serde(alias)]` for the
  old names. Done by a token-aware rename (code, backticked doc mentions
  and doc links; never strings, never another enum's variant —
  `CasterShape::Sprite`, `SceneDraw::Mesh` and egui's `Mesh`/`Vertex` keep
  theirs), in commits of their own. The 0.4 names are `#[deprecated]`
  aliases for 0.5 only — types in `fanalor_scene::renamed`, re-exported at
  the crate root, the hierarchy functions as thin wrappers — and
  `fanalor_render::{Vertex, Mesh}`, each also on the module path 0.4 code
  wrote (`fanalor_scene::transform::Transform`, `sprite::Sprite`,
  `camera::Camera`, `body::RigidBody`, `collider::Collider`,
  `hierarchy::WorldTransforms`, `hierarchy::world_transform::*`,
  `fanalor_render::mesh::{Mesh, Vertex}`; pinned by `tests/renamed.rs`), all
  noting their removal in 0.6; `Camera2D` in `fanalor-render` has none.
  Enum variants named after a component (`CasterShape::Sprite`) and the
  editor's default entity names ("Sprite", "Camera") are not component
  names and did not change.
- **`format/migrate.rs`**: `VERSION = 2`, `OLDEST = 1`, and `RENAMES:
  &[(u32, &[(&str, &str)])]`, one row per version. `upgrade` renames each
  record's keys and each `PrefabPart::overridden` — the one place a
  component name is a value; a variant's overrides are parts too, and a
  clip's track `target` is an entity path, not a component — then bumps
  the version, step by step. A version outside `OLDEST..=VERSION` is
  `UnsupportedVersion` (0 included: no release wrote it). An old file
  holding a key or an override that equals a step's *target* — no engine
  component of that version had the name, so it is a game's own that took
  it first — is refused, naming the entity and saying to rename the
  component, rather than read as the engine's or one of two dropped. A
  part whose overrides name nothing renamed keeps its text.
- **A name registered twice is refused.** `ComponentRegistry::register`
  keeps the first type under a name; a second is not registered, is
  logged as an error naming both Rust types, and is listed by
  `ComponentRegistry::refused` (the call still returns a builder, writing
  into a discarded entry, so a game's chain of `with_template()` compiles
  either way). Before, both were kept and every lookup found the first.
- **Replication wire version 4.** `Control::Schema` sends registered
  names; with `Transform` now `Transform2D` a 0.4 peer would connect and
  match none of a 0.5 server's transforms, so the version is bumped and the
  handshake refuses it (`REPLICATION_WIRE_VERSION`'s doc: a change of
  registered names is a wire change).
  `format::parse` (read + upgrade) is the only way the tree turns text into
  a `SceneFile`: `load`, the prefab store, `StagedScene::read`, the MCP
  server's `scene_read` and asset check, and the editor's clipboard (a
  copy from an older editor); `from_scene_file`, `Prefab::new` and
  `StagedScene::new` upgrade whatever they are handed, so a `SceneFile`
  built in memory at version 1 works too.
- **The editor** opens through `load_versioned` and, for a version 1 file,
  logs once to the Console (Info) that its next save writes version 2; the
  document is not marked dirty.
- **`cargo xtask migrate [FOLDER]... [--check]`** (`crates/xtask/src/migrate.rs`):
  with no folder, the asset root of every `build.ron`/`*.build.ron` at the
  root and each game's. A file is a scene or prefab when its name is a
  scene's (`watch::is_scene`) and it has `version` and `entities` (so a
  theme or a material is skipped, and a broken scene is an error); a clip
  by `.anim.ron`. A scene is loaded into a world and saved
  (`to_scene_file` → `format::to_text`), a clip read and written with the
  clip store's `ron_store::to_text` — what an editor save writes. Two
  differences, both deliberate: the file's leading comment block is kept
  (the shipped samples explain themselves there, and a rewrite must not
  delete that), and a component the engine does not register — a game's —
  is written back as the file had it, since xtask does not link the game.
  "Out of date" is any difference from that save — an older version, or a
  version 2 file not in the editor's canonical form (hand-trimmed fields,
  keys out of order); a rewrite keeps the leading comments and drops any
  other. Line endings: compared as LF (the writer's), written back in the
  file's own — a CRLF checkout (Git for Windows' `core.autocrlf`) is not
  out of date, and a mixed file comes out in the ending most of its lines
  had; `.gitattributes` keeps `*.ron` and `*.ron.tpl` LF on every
  checkout. The new-game template's scene is in canonical form, and a game
  just made passes `--check` (`new_game.rs` tests).
  `--check` prints each out-of-date file and fails; CI runs it. Ran over
  `assets/` and `games/` in a commit of its own: every scene, prefab and
  clip is version 2 / new names, comments kept.
- **Tests**: `format/migrate/tests.rs` (renames reach registered names, a
  row per version, unknown components and untouched overrides survive,
  v0/v3 refused, both names refused); `tests/format_v1.rs` over
  `tests/fixtures/v1` and its `v2` twin (a scene with every renamed
  component, instances of a prefab and its variant overriding them, a clip
  with every old property): each v1 file loads into the world its twin
  does, saves byte-identical to it, syncs its instances with the old
  prefabs as with the new, staged-loads, and a v3 copy is refused;
  `tests/shipped_files.rs`: every shipped scene and prefab is current on
  disk, every key and override names something registered (the engine or
  a game's `NAME`), and a load-and-save loses no component; every shipped
  clip keeps every track and key. xtask's `migrate/tests.rs`: `--check`
  fails on the v1 fixtures and passes after a migration, whose output is
  the v2 twins byte for byte. Replication of `Transform2D` round-trips in
  `fanalor-core/tests/replication.rs` under the new name.
- **Why Godot's names**: its users can guess ours, and its two-tree split
  is the shape 0.5 takes; Unity's `Rigidbody`/`Rigidbody2D` leaves the
  unsuffixed name to 3D, which would have made every 0.4 file's
  `RigidBody` silently mean a different component. Bevy's one `Transform`
  is the shape rejected in "When 3D arrives".
- **The editor's `t:` search** takes a registered name, or — when no
  component is called exactly that — the name without its `2D`/`3D`
  suffix: `t:sprite` finds every `Sprite2D` (and, once it exists, every
  `Sprite3D`), so a habit from 0.4 still works and "every sprite" stays one
  term; a part of a name (`t:Sprit`) is still no type.
- **Not yet**: a game's own component renamed has no migration hook (the table is the
  engine's; a game renaming one edits its files); the bridge and MCP take
  only the new names in tool arguments (a v1 file is read in new names);
  `migrate` cannot normalise a game's components without linking the game.

### `Transform3D` and the hierarchy in two dimensions; a prefab's placement is either transform (stage 133)

The first 3D component, and every place the 2D transform was the only one
named. The shape is "Conventions of the 3D world" and the prefab part of
"Animation, prefabs and replication over both transforms"; it mirrors the
2D entries "A transform is local, and the composed one is computed per
frame", "The hierarchy is a link on the child" and "An instance follows its
file". This is what was built.

- **`Transform3D { translation: Vec3, rotation: Quat, scale: Vec3 }`**
  (`fanalor_scene::transform3d`): default identity with scale one;
  `matrix() -> Affine3A` (scale, rotate, translate, as 2D); `from_matrix`,
  lossy for shear as 2D's is — the rotation comes back normalised, and a
  matrix collapsed flat comes back unrotated with its axes' lengths as the
  scale instead of NaN (glam's `to_scale_rotation_translation` divides by the
  scale). **Collapsed is relative in 3D** (`Transform3D::is_collapsed`):
  |det| over the product of the axis lengths below `FLATNESS` (10⁻⁶), or an
  axis product `f32` cannot hold. An absolute determinant threshold is one on
  scale³ — a centimetre glTF at 0.01 under a parent at 0.01 would have
  counted as flat, and `set_world_transform_3d` refused under a parent at
  10⁻⁴. 2D keeps picking's absolute 10⁻¹² on the area: it bites below 10⁻⁶ a
  unit per axis, under a pixel at any zoom; `looking_at(target, up)` (forward −Z at the target;
  left as it is when the target is where it stands, any perpendicular taken
  as up when `up` is along the view); `forward()`/`right()`/`up()`;
  `from_euler_degrees`/`euler_degrees`, `(x, y, z)` in Godot's YXZ order
  (`Ry · Rx · Rz`, glam's intrinsic `EulerRot::YXZ`). **Gimbal lock is
  handled explicitly**: read from an `f32` quaternion, cos pitch at ±90° is
  noise of about 10⁻³, so glam's own lock test (`16 · EPSILON` of the type)
  misses it — in `f64` it never fires and yaw and roll come out of `atan2`
  of noise (up to 180° wrong composed back); in `f32` it fires at the lock
  but not just off it (5.6° wrong at a pitch of 89.9999°). `euler_degrees`
  reads in `f64` with a band of its own, `1 − |sin pitch| < EULER_LOCK`
  (10⁻⁶, within about 0.08° of ±90°), where the pitch reads ±90°, the roll
  0 and the turn is folded into the yaw. Measured worst cases, composed
  back, over yaw and roll in 10° steps: 1.3 × 10⁻⁵° at the lock, 0.085° at
  the band's edge, under 0.02° outside it — against `f32`'s 5.6° and
  1.4° at 89.9999° and 89.999°. **Read from a file
  through a repair** (`transform3d/file.rs`, `#[serde(from)]` a mirror
  whose fields default): a quaternion outside glam's `is_normalized`
  tolerance (2 × 10⁻⁴ on the length squared) is normalised, a zero or
  non-finite one is the identity, a non-finite translation or scale is
  reset — warned once per run. Within the tolerance the quaternion is kept
  to the bit, so a file this build wrote reads back exactly. Registered
  with a template; **not replicated** yet (interpolation and interest are
  134, the wire form 156).
- **One composition, two dimensions** (`hierarchy/compose.rs`). A crate-
  private trait `Local` (`Transform2D` → `Mat3`, `Transform3D` →
  `Affine3A`: the identity, the local matrix, `from_matrix`, determinant,
  inverse) and, generic over it, the walk up a chain (`parent_matrix`,
  `world_matrix`, `set_world`) and the memoised pass (`Composed<M>`, the
  dense by-index store the 2D pass had, moved here whole). The
  public names are thin and per dimension: `WorldTransforms2D` (with its
  parallax displacement) and **`WorldTransforms3D`**; `world_matrix_2d`
  and **`world_matrix_3d`**, `parent_matrix_3d`, `world_transform_3d`,
  `set_world_transform_3d`. A chain composes only its own dimension's
  transforms: an ancestor with none, or with the other one, adds no frame.
  The 2D pass is the same code it was, monomorphised for `Mat3` (the
  `batch/sprites/*` suites compose it; not re-measured here). Rejected: a second copy of the
  pass for 3D (the spec's rule — a system both dimensions use is generic
  over both), and a `GlobalTransform` component (the 2D decision's reasons
  stand).
- **`Parent` stays shared; a chain keeps to one dimension**
  (`hierarchy/dimension.rs`, Godot's `Node2D`/`Node3D` trees, kept by rule
  rather than by type). `Dimension::{D2, D3}` is which transform an entity
  carries. `set_parent` refuses `HierarchyError::MixedDimensions` when the
  nearest transform at or above the parent and the nearest at or below the
  child, on every branch, are of different dimensions — an entity with no
  transform passes the rule through, so a bare group under a 2D root takes
  2D children and refuses 3D ones. `can_take_transform` answers the same
  for *adding* a transform, and `HierarchyError::SecondTransform` for one
  that would be the entity's second: `edit::set_component` (the bridge and
  the MCP server) and the inspector's "add to the rest" ask it. A file that
  breaks either rule is **warned about on load and left alone**
  (`dimension::problems`, from `resolve_parents`, free for a world with no
  `Transform3D`; each entity named once, a both-transforms entity's children
  not flagged again; said once per problem per run, keyed by `SceneId`,
  since `resolve_parents` runs per record of an undo): each dimension composes the entity by its own transform,
  as if the other's link were not there. Physics parenting is unchanged
  until stage 148 (`takes_part_in_physics` still names the 2D components).
- **`Placement`** (`prefab/placement.rs`): `AsAuthored | D2(Transform2D) |
  D3(Transform3D)`, `From` either transform and a reference to one, so
  `prefab::spawn(…, &Transform2D::from_translation(at))` and
  `Tick::spawn`/`App::spawn` read as before and a 3D caller passes a
  `&Transform3D`. Every place that named the root `Transform2D` names it
  through `Placement`: `spawn` places a root by its transform of the
  placement's dimension (a root of the other dimension stays where its
  file put it, warned unless the placement is the identity; a placement
  that only moves adds, and one that turns without scaling composes the
  quaternions, so authored values keep their bits); `sync` and `compare`
  never track a root's transform of either dimension (`Placement::NAMES`),
  so a moved 3D root records no override; `apply` keeps the file's root
  transform per dimension the root carries, the root's own at the origin
  where the file has none — and **no longer drops the root's record** when
  neither had a 2D transform (a `continue` in the 0.4 code; a 3D or bare
  root would have vanished from its file); `fragment` zeroes the root's
  translation in either dimension; `variant` and the replication client
  spawn `AsAuthored`, as does `Tick::duplicate`. Unity's prefab root
  placement and Godot's instanced-scene root, for both dimensions at once.
  **An instance whose root's dimension differs from its file's root** (an
  Apply from an instance whose root changed dimension leaves the others so)
  is not synced at all — its parts taking the file's other-dimension
  transforms under a root that keeps its own would mix the two — and is
  named in `SyncReport::other_dimension` and warned about, which the
  editor's Console shows.
- **Editor**: the inspector's `Transform3D` section — position and scale
  as three numbers each (mixed `—` per axis), rotation as Euler degrees
  through `EulerHints` (`euler_hint.rs`): per entity the last eight (angles,
  quaternion) pairs, so a typed 180° stays 180° while the rotation is one it
  made — through undo and redo — and a rotation changed elsewhere (a
  script) is read from the quaternion. An edit writes the **whole**
  quaternion across a multi-selection (a touch on `rotation`): field by
  field it would mix two rotations into neither. The three angles are the
  shared mixed number on that path: `—` while the rotations differ, and a
  number typed and left is written to all even when it is the primary's. The other values written
  per component (a translation or scale axis, a colour channel) are
  independent, so per component is right for them — Unity's
  `m_LocalEulerAnglesHint`, in the editor and not the file. The hierarchy's
  **Create ▸ 3D ▸ Empty** makes a named `Transform3D` at the origin, one
  undo entry. No 3D view yet: the 2D view draws and picks 2D entities only,
  and the toolbar says how many 3D ones the scene holds that it does not
  show.
- **Tests**: `transform3d/tests.rs` (order, axes, YXZ against composed
  quaternions, matrix round trip to 10⁻⁵, collapsed and sheared matrices,
  `looking_at` incl. straight down, a value written and read back byte for
  byte); `transform3d/file.rs` (unit kept to the bit, 0.7s normalised to
  10⁻⁶, zero/NaN/∞ repaired, defaults); `world_transform_3d.rs` (a chain
  rotates the offset then translates: (10, 5, −1) to 10⁻⁵, a group passes
  through, world round trip through a turned parent to 10⁻⁴, a collapsed
  parent refused); `world_transforms_3d.rs` (the pass equals the walk to
  10⁻⁶ over a six-deep turned chain and a fork, a cycle terminates, a 2D
  ancestor adds no frame); `dimension/tests.rs` (mixed links refused both
  ways and through a group, a mixed file and a both-transforms entity
  found and kept, second transforms refused); `prefab/tests/three_d.rs`
  (a 3D placement places the root and turns it, a 2D placement leaves a
  3D root, a moved 3D root records no override and a sync leaves it, Apply
  keeps the file's root transform and writes the child's edit, a fragment
  zeroed at its root, a variant spawning as its base and following its
  edits); `tests/transform3d_scene.rs` (a 3D scene saves to its fixture
  and reads back byte for byte); `edit` refusing a second transform and
  2D under 3D; `euler_hint.rs` (180° round trip, a stale hint re-read, 450°
  kept); the replication client's 3D prefab spawned as authored; a tick
  spawning a 3D prefab where it is told.
- **Not yet**: a 3D view, its camera, picking and gizmos (145–147, built); the
  bridge's `drag` command is 2D only (it refuses an entity with no
  `Transform2D`) — 3D since 147; `Transform3D` is not replicated, interpolated, animated
  or interest-managed (134, 156) — all but the wire form are built in 134;
  physics parenting for 3D (148); dropping a
  3D prefab on the 2D view spawns it as authored, warned, rather than at
  the cursor; the Euler hint is per editor session, not saved; Apply does
  not offer to bring other instances across when a root changes dimension
  (they are reported, not converted).

### A 3D transform is keyed, drawn between snapshots and placed for interest (stage 134)

The systems both dimensions use, made to carry `Transform3D` — the rest of
"Animation, prefabs and replication over both transforms" but its wire
form (156). It mirrors the 2D entries "Property animation is clips of eased
keys", "A remote entity is drawn a measured staleness behind", "The owned
entity is predicted…" and "Each client is sent what is near what it
watches". This is what was built.

- **Keyframes.** `Value::{Vec3, Quat}` and `ValueKind::{Vec3, Quat}`;
  `Property::{Translation3D, Rotation3D, Scale3D}` after the 2D three (in
  `ALL`, so the Timeline's "add track" and record mode see them). A key's
  rotation is the quaternion a `Transform3D` stores, `Quat((x, y, z, w))`;
  a clip's load runs every key through `Value::usable` — a quaternion off
  unit length beyond glam's `is_normalized` tolerance is normalised (a
  hand-typed `(0, 0.7, 0, 0.7)`), one whose squared length is not a
  normal `f32` (zero, or a component near 10²⁰ — finite, but squared past
  `f32`) dropped with the non-finite keys, one within the tolerance kept
  to the bit — and `Property::write` refuses such a rotation and
  normalises a long one.
  **Between two keys a rotation turns the short way** (slerp): a
  quaternion cannot say "a whole turn" the way the 2D angle's unwrapped
  number can, so a spin is keyed every quarter turn or so — glTF's
  `LINEAR` rotation rule, which stage 154's importer maps onto. **In a
  mix** (`Mixing::Quaternion`): two inputs are exactly `slerp` by the
  second's share; more are folded in from the first, each slerped in by
  its share of the weight met so far (equal thirds of 0°, 30°, 60° end at
  30° — pinned) — order-dependent but continuous. Unreal's blend spaces
  accumulate the same way but by summing hemisphere-aligned quaternions
  and normalising (an nlerp); slerping keeps two inputs exact at every
  weight, and a true weighted average (Markley's eigenvector) buys nothing
  a blend tree of nearby poses shows. One input
  alone is its value to the bit, so a fade's last frame writes the new
  clip exactly. **Additive** composes rather than adds: the change is
  `value · reference⁻¹` (the turn from the clip's first frame), applied on
  the left by the layer's weight, `slerp(1, change, w) · under` — Unreal's
  local-space additive; weight 0 is the identity times `under`, exactly
  `under`, which is why composite does not renormalise (unit times unit is
  unit to rounding, and `Property::write` repairs anything beyond). What a
  game turns under a layer goes under it as `under · written⁻¹ · now`
  (`underneath::moved`): the layers' turn `d` is on the left (`written =
  d · under`), so what is under them is `d⁻¹ · now` whatever the game did
  — a yaw on the entity's own axes (`now = written · g`) stays a yaw under
  a tilting layer, and with the layer holding, a value set outright is
  shown exactly the next frame (an override below one settles on it as 2D
  does, by halves at 0.5). The first version carried `now · written⁻¹` on
  the left, as numbers are carried, and turned a local yaw about the
  layer's axis: 53° off after ninety 1° steps under a 40° additive tilt,
  29° under an override at 0.5 (pinned now to 10⁻⁴ rad). The stage-121
  no-creep rule holds for rotations. `Vec3` is linear everywhere, as
  `Vec2` is. The Timeline's key row edits a `Vec3` as three numbers and a
  quaternion as YXZ Euler degrees, read from the key each frame; record
  mode keys a rotation that turned more than 2 × 10⁻⁵ rad (the sine of
  half the turn between them, so `q` and `−q` are no move).
- **Interpolation.** `Interpolate for Vec3`, `for Quat` (glam's `slerp`,
  which takes the short way by negating the far end, made exact at the
  ends: `t ≤ 0` or equal ends is `self`, `t ≥ 1` is `to` — glam's own is a
  hair off at both, and an entity at rest was drawn turning by an ulp) and
  `for Transform3D` (lerp, slerp, lerp). The value keys use the same
  `Quat` impl, so a clip and a snapshot turn alike. `Transform3D` is
  registered `replicated_interpolated` by default beside `Transform2D`,
  plain postcard (40 bytes) until its wire form; the stage-133 repair runs
  on every decoded value too, so a NaN from the network is a reset, not a
  vanished entity. **`REPLICATION_WIRE_VERSION` 5**: every schema now
  lists it, and a stage-133 peer would connect and leave 3D entities where
  they spawned.
- **Prediction.** `PredictionStats::last_error`/`max_error` are
  `Placement::of(world, entity).distance(…)` before and after a correction
  — the translation's distance in the entity's own dimension, `None`
  across dimensions or with no transform. `Placement` is where "either
  transform of an entity" already lives (stage 133), so the metric did not
  need a third enum. Reconciliation itself never named a transform.
- **Interest.** `InterestPoint::{D2(Vec2), D3(Vec3)}`, `From` either
  vector: `set_interest_points(peer, points)` takes any iterator of
  either (so a 0.4 call with a non-empty `vec![Vec2]` compiles unchanged;
  an empty `vec![]` names no type, and `clear_interest_points(peer)` is the
  way to drop a peer's points), at most `MAX_INTEREST_POINTS` taken from
  it, and `interest_points` answers them. The server's `Place` holds an
  `InterestPoint`: a `Transform2D`'s world translation, else a
  `Transform3D`'s (an entity carrying both — warned at load — by its 2D
  one), so a 3D entity is no longer "positionless, relevant to everyone".
  An owned 3D entity's point is a 3D point. **One grid, a layer of cells
  per dimension** (`interest/grid.rs`): a 2D entity on its (x, y), a 3D one
  on its ground-plane **(x, z)** with its height kept beside, and the
  check the squared plane distance plus the squared height difference —
  exactly the 2D distance in 2D, where both heights are 0 — so a tall
  level costs no more cells and a flier overhead is out of range by the
  3D distance. Unreal's `GridSpatialization2D` for its 3D worlds; Godot
  and Unity Netcode leave the shape to a visibility callback. A point
  reads only its own dimension's layer: a 2D point never sees a 3D entity
  (and pays nothing for the 3D ones in its cells), which a shared cell map
  with a dimension check per entry would have cost every 2D query.
  Rejected: a 3D grid of cubes (a height axis of cells for levels that are
  mostly flat, and a 3×3×3 query instead of 3×3), and placing a 3D entity
  at (x, y) like a 2D one (a level along Z would be one column of cells).
- **Editor**: the Network window's map draws 2D entities and so only the
  2D interest points; the counters (`relevant`, `net relevant`) count 3D
  entities with the rest.
- **Measured** (release, `fanalor-bench`, the median of 21 samples, best of
  three runs a side against a fresh build of `662bc66`):

  | benchmark | base (`662bc66`) | head |
  | --- | --- | --- |
  | `keyframes/blend/3x24` | 1.56 µs | 1.47 µs |
  | `keyframes/blend/3x24-3d` (new) | — | 2.15 µs |
  | `keyframes/advance/100-playing` | 165 µs | 163 µs |
  | `keyframes/advance/100-playing-3d` (new) | — | 194 µs |
  | `keyframes/advance/100-crossfading` | 326 µs | 332 µs |
  | `keyframes/advance/100-crossfading-3d` (new) | — | 413 µs |
  | `keyframes/advance/100-layered` | 961 µs | 944 µs |
  | `interest/grid/1k-entities-8-clients` | 19.4 µs | 19.4 µs |
  | `interest/grid-3d/1k-entities-8-clients` (new) | — | 20.5 µs |
  | `interest/grid/1k-entities-64-clients` | 57.6 µs | 60.2 µs |
  | `interest/server-frame/1k-entities-8-clients` | 704 µs | 737 µs (see below) |

  Every 2D suite within its threshold (`fanalor-bench compare`: no
  regressions). `Value` holding a `Quat` grew from 24 to 32 bytes (glam's
  `Quat` is 16-byte aligned on SIMD targets), which the 2D paths do not
  show. The 3D crowd costs a fifth more than the 2D one to play and a
  quarter more to fade — a slerp and a quaternion product where 2D adds
  numbers. The 3D grid costs what the 2D one does plus the height
  difference. **The server frame**, measured again after review, best of
  ten interleaved runs a side over four builds (base `662bc66`; the stage
  as first committed, `70f1788`; the stage as it stands; and that with
  `Transform3D` not replicated): 704 µs, 769 µs (+9.2 %), 737 µs
  (+4.6 %), 724 µs (+2.8 %). So of the first +9.2 %, about 4.4 points
  were a `world.get::<Transform3D>` miss per entity per snapshot, which
  `ComponentRegistry::any_replicated` now skips for a type no entity
  has (a storage's length, once a snapshot); 1.8 points are what a
  second replicated type still costs with none present (a second
  component slot per entity to fill and every view to compare); and 2.8
  points are the rest of the stage — places as `InterestPoint`s and the
  grid's layers and heights, of which the grid alone measures +0.6–1.3 %.
  All within the suite's 15 %; the A/A spread stage 130 measured for its
  twin is 7.5 %, so the last two splits are near the noise.

- **Tests**: `interpolate.rs` (170° to −170° through 180°, a quarter is
  5° to 10⁻³°, the ends bit for bit, `−q` no turn, equal ends exact);
  `value.rs` (a key segment the short way, a near-unit key normalised to
  10⁻⁶ and its unit twin kept, zero, NaN, 10²⁰ and 10⁻³⁰ components
  dropped); `blend/tests.rs`
  (a 0.75/0.25 mix 5° from the first to 10⁻³°, through `−q`; three
  thirds at 30° to 10⁻⁴ rad); `underneath.rs` (a 5° turn under a layer
  carried: 15° to 10⁻⁵); `property/tests.rs` (every property reads back
  what it wrote, a long rotation written unit and a zero one refused);
  `keyframes/tests/three_d.rs` (a clip turning the short way and ending
  bit for bit, a typed key played unit, a crossfade a quarter and half way
  and ending on the new clip's bits, an additive turn of 40° at half over
  30° at 50° with no creep over fifty frames and weight 0 the base to the
  bit; a game's 1° local yaw ninety times under a 40° additive tilt ending
  at tilt · yaw 90° to 10⁻⁴ rad, a rotation set outright under that layer
  shown the next frame to 10⁻⁵, and under an override at 0.5 settled on
  to 10⁻⁴ over forty frames); `placement.rs` (5 m in 2D, 7 m in 3D,
  `None` across);
  `replicate/tests.rs` (`Transform3D` replicated, 40 bytes, bit-for-bit
  round trip, half way slerped; `any_replicated` false for a type no
  entity has); `interest/grid/tests.rs` (8 m across in,
  12 m along Z out, 10.8 m up out then kept inside 11 m, a point 30 m up
  sees only the one overhead; a 2D point sees no 3D entity and a 3D point
  no 2D one, wide ones included); `fanalor-core/tests/interpolation3d.rs`,
  `interest3d.rs` and `prediction3d.rs` (a 3D mover with a snapshot every
  third tick drawn moving every frame between 0.5 and 1.12 server steps,
  on its path to 10⁻⁴ m and turned with its position to 10⁻⁴ rad, at rest
  equal to the server's; entering at
  5 m, leaving at 12 m along Z, back at 9.5 m, leaving by height at
  12.4 m and back at 9.5 m; a 2D point sending the 2D entity and not a 3D
  one at the same (x, y), a 3D point the reverse, and
  `clear_interest_points` leaving nothing placed sent; a predicted 3D
  player
  corrected with no error in the steady state and a 2 m push measured as
  2 m to 10⁻³).
- **Not yet**: `Transform3D`'s wire form — smallest-three rotations,
  uniform scale as one float (156); authoring 3D clips in the Timeline
  with an Euler hint, a rotation curve and a 3D gizmo's record (154; the
  key row has no hint, so a typed 180° may read back as its equivalent);
  3D light and mesh properties (154); a turn of more than half a turn in
  one key segment (key it in steps); the Network window's map of 3D
  entities and points; lag compensation in 3D (156).

### A 3D camera draws meshes through a reversed-Z depth pass, instanced and culled on the CPU (stage 135)

The part of "The 3D pass" that draws anything: a camera, meshes, a depth
buffer, unlit. It mirrors the 2D entries *Sprites are drawn as instanced
quads* (one instanced draw per run, its layout measured) and *The batch
draws what the camera sees* (culling on the CPU, before the GPU is
asked).

- **`fanalor-render/src/render3d/`**, nothing of the 2D pass touched:
  `View3D` (view and projection; `perspective` — infinite through
  `perspective_infinite_reverse`, finite by handing glam's `perspective`
  the planes swapped — and `orthographic`, reversed the same way; never a
  non-finite matrix: a near plane that is not positive becomes the 0.1 m
  default, both planes are kept within 10¹⁸ m (a perspective matrix
  multiplies the two), a far plane not past the near one is dropped or
  moved past it by a metre or a thousandth, whichever is more (`near + 1`
  is `near` again from 10⁸ m), the field of view kept inside (0°, 180°),
  the placement's scale ignored); `Frustum`
  (Gribb–Hartmann from the view-projection, written for `0 ≤ z ≤ w`
  reversed: `w − z` is the near plane, `z` the far one, which an infinite
  projection leaves degenerate and so out — five planes); `Aabb3` (a mesh's
  local box, carried through a model matrix by Arvo's method); `Vertex3D`
  (position, normal, UV, tangent: 48 bytes); `Instance3D`; `MeshData3D`
  (checked — whole triangles, indices in range, finite positions — before
  `Mesh3D` uploads it); a `Depth32Float` `DepthTarget` cleared to 0 and
  compared `GreaterEqual`, remade at the colour target's size on every
  record; `UnlitPipeline3D` (flat tint, back faces culled, depth written;
  two variants, counter-clockwise and clockwise fronts — below);
  `Pass3D`, which owns the pipeline, the view uniform, the instance buffer
  (grown to the next power of two, never shrunk) and the depth target.
  `Renderer::render_3d` draws a `Scene3D` to the window and
  `render_3d_into` into a target, the HUD over both; the pass is made with
  the first 3D frame, so a 2D game never builds it.
- **The instance layout is pinned against WebGL2 now**: the model matrix
  as three rows of an affine `3×vec4`, its normal matrix as another
  `3×vec4`, a linear tint — 7 attributes, 112
  bytes. With `Vertex3D`'s 4 that is 11; the light list's one `Uint32x3`
  (139: the directional bits and eight indices, 124 bytes) and the skin's
  two (155) make 14 of WebGL2's 16, every stride under 255 bytes. `instance.rs`'s test asserts the counts, the strides
  and unique locations against `Limits::downlevel_webgl2_defaults()`.
- **The normal matrix is the cofactor matrix**, `[b × c, c × a, a × b]` of
  the model's columns — the inverse transpose times the determinant —
  signed by the determinant so a mirrored model's normals point out. It is
  defined for a singular model, so a model flattened to a plane
  (`builtin:plane` at scale `(10, 0, 10)`, a cube with no height) is drawn,
  its normals along the one axis left; so is a tiny one (a uniform 10⁻⁴).
  It is not unit length, and a shader that reads normals (137) normalises
  after multiplying. `Instance3D::new` refuses only what draws nothing:
  `Degenerate` — rank below 2, a line or a point, no pixel, left out
  quietly — and `NotFinite` — a broken model, or one whose cofactors
  overflow (a scale near 10²⁰), warned once per entity by the draw list.
  The first version inverted the matrix and refused a determinant under
  10⁻¹², which dropped flat planes and a 10⁻⁴ scale (10⁻¹² exactly)
  without a word.
- **A mirrored instance draws with clockwise fronts.** A negative
  determinant (an odd number of negative scales) turns a mesh's triangles
  over on screen, and one counter-clockwise, back-culling pipeline then
  draws its inside: a square vanished at scale x = −1. The draw list keys
  `Instance3D::mirrored` first, so mirrored instances of a mesh are a run
  and a `Draw3D` of their own (`mirrored: true`), and `UnlitPipeline3D`
  holds a second pipeline with `FrontFace::Cw` that the pass binds for
  them — Unity and Godot flip the front face for a negatively scaled
  renderer the same way. **Every later 3D pipeline keys on the flag too**:
  the material bank's variants (137), the shadow pass (140) and the ID
  pass (146) each need both windings, or a mirrored model draws, casts or
  picks inside out.
  **Since the stage-135 review, three windings** (`render3d::Winding`):
  counter-clockwise, clockwise, and **flat** — a model flattened along a
  turned axis (outer rotation · scale (1, 1, 0) · inner rotation) has a
  determinant of rounding noise, some ±10⁻⁹, whose sign flipped the
  winding between neighbouring angles: the reviewer measured a square at
  577 pixels, then 0, then 654. `Winding::of` counts a determinant under
  10⁻⁵ · ‖cofactor‖ · ‖M‖ (Frobenius norms: blind to scale, a uniform
  10⁻⁴ cube still solid) as flat, drawn by a third pipeline variant with
  no face culled — which also draws the flattened-and-mirrored open plane
  at (−1, 1, 0). Pinned by a sweep over 720 angles (`winding.rs`) and
  one of 36 on the GPU (`headless_3d_mirrored.rs`, 0 pixels at some
  angles under the sign rule). The draw list keys on the winding, so
  `Draw3D::winding` replaced `mirrored`.
- **A run is bound at its offset, not drawn with a first instance.** The
  pass sets the instance buffer at `start × 112` and draws instances from
  0, which is the same on every backend: WebGL2 has no base instance
  (wgpu-hal emulates it by rebinding) and no `base_vertex`
  (`DownlevelFlags::BASE_VERTEX` needs GLES 3.2), so each mesh draws from
  its own buffers with `base_vertex` 0.
- **Reversed Z, and what WebGL2 keeps of it.** Natively and on WebGPU a
  float depth with reversed Z resolves two planes 1 cm apart at 500 m
  (`headless_3d.rs`, tilted 50° so the depth varies across every pixel; the
  same test fails at 3 µm, so it can fail). On WebGL2 wgpu-hal always
  writes `gl_Position.z = 2z − w` and there is no clip control, so the
  value lands near −1 for anything far and loses the even spread: about
  ULP(1)·d²/near, 3 mm at 50 m. `scenes/shapes3d.ron` holds two walls
  1 cm apart at 50 m (leaning back 30°), and `web/test/shapes3d.mjs`
  requires that the one behind shows in no pixel on WebGPU and WebGL2;
  `scene3d.rs` checks the same natively. `docs/WEB.md` says to raise
  `near` for far scenes on WebGL2.
- **`Camera3D { projection, priority, active, clear }`** looking down its
  entity's −Z, placed by `world_matrix_3d` (an entity with no
  `Transform3D` sits in its parent's frame, as a `Camera2D` with no
  transform sits at the origin), scale ignored. `Projection3D::
  Perspective { fov_y_degrees, near, far: Option }` — 60° (Unity's; Godot
  75°, Bevy 45°), 0.1 m, no far plane (Bevy's) — or `Orthographic { size,
  near, far }`, `size` half the height as `Camera2D::size` and Unity's
  `orthographicSize` are. `Projection3D::problem` names what cannot be
  drawn as written; the frame warns once per camera and problem in its
  session (`World3D`, so a second session in one process is told too),
  the inspector shows the sentence, and `View3D` draws it corrected.
  `clear: Background | Color(rgba)` — `Background` is the renderer's
  colour; 136 makes it transparent for an overlay and `Color` opaque.
  `camera3d::active` is `camera::active`'s rule: highest priority, ties to
  the lowest index.
- **`MeshInstance3D { mesh: MeshPath, color }`** (white not written).
  **`mesh` is a `MeshPath`, not an `AssetPath`** as the spec wrote:
  `AssetPath` refuses every `:` (a Windows volume, an NTFS stream) as part
  of being the asset root's security boundary, so `builtin:cube` cannot be
  one. A `MeshPath` is one string either way — `"builtin:cube"`, or a
  path that goes through `AssetPath::new` and its checks. A misspelt
  built-in name refuses the file with the list of names, as a misspelt
  enum variant does; a file that will not load — every file, until glTF
  (143) — draws a magenta cube warned once (`Meshes::resolve`,
  `MISSING_TINT`).
- **`Meshes`** (`fanalor-assets`) holds the five built-ins, generated on
  the CPU when the store is made and uploaded by `Meshes::upload` with the
  first 3D frame; culling reads bounds without a device. They are a metre
  across so a scale is a size (Bevy's `Cuboid`, `Sphere`, `Cylinder` and
  `Plane3d` sizes, Unity's cube and sphere): the cube, the sphere (32 × 16)
  and the cylinder (32 sides, capped) fill the unit box, the plane is a
  1 m square facing +Y; the capsule is 2 m tall and 1 m wide — Unity's,
  Godot's and Bevy's default all agree on a person. Normals point out, UV
  (0, 0) is the image's top-left, tangents run along increasing U with
  `w = 1` and the bitangent `cross(n, t)` up the image (glTF's), worked
  out analytically — the sphere, capsule and cylinder side as one surface
  of revolution with no degenerate pole triangles. Their tests check
  winding against the normals, tangents against each triangle's UV
  derivatives, and the enclosed volume (1 for the cube, within 3 % of the
  sphere's and the capsule's).
- **`draw3d::DrawList3D`** (`fanalor-scene`, the twin of `batch/`): every
  `MeshInstance3D` gathered with its composed matrix
  (`WorldTransforms3D`), its world box tested against the frustum —
  across a `JobPool` from 4096 instances (`PARALLEL_FROM`), on the frame
  thread below — sorted by winding and mesh, then front to back by the box
  centre's view depth, then entity index (so the list does not depend on
  spawn order), one `Draw3D` per mesh and winding, the draws ordered by
  their nearest
  instance: opaque front to back so the depth test rejects early.
  Rebuilt in place each frame, its candidates, sort keys and runs kept for
  their storage. The mesh is resolved from its `MeshPath` per instance per
  frame — an array index for a built-in mesh, a hash of the path for a
  file — rather than cached as a handle on the component: a handle cached
  beside a path is stale the moment an edit changes the path without
  re-resolving, and the bench below says the lookup is affordable. A non-finite transform is left out
  and warned once per entity.
- **A lone 3D camera drew through the direct path**: an active
  `Camera3D` and no active `Camera2D`; with both active the 2D one drew,
  warned once. **Stage 136 replaced the rule** with one frame of both
  worlds (*2D and 3D cameras draw one frame by priority*): a lone
  full-screen 3D camera still draws straight into the output, now through
  its HDR target and tone curve, and the editor's Game view asks for the
  whole frame through `UiFrame::show_game_frame`.
- **Editor**: inspector sections for both components (the projection's
  kind and fields, priority, active, clear; a built-in mesh from a
  dropdown or a file by path, the colour), and Create ▸ 3D ▸ Camera (5 m
  back, 2 m up, looking at the origin) and every built-in mesh, standing
  on the ground. Both components are registered, so the bridge and the
  MCP server set them with no code of their own.
- **What the engines do**: Godot's `Camera3D` (75°, 0.05 m, far 4000 m)
  and `MeshInstance3D` with `BoxMesh`/`SphereMesh`/`CapsuleMesh`/… as
  resources; Unity's `Camera` (60°, 0.3 m, 1000 m) and a `MeshFilter` and
  `MeshRenderer` pair; Bevy's `Camera3d` with a reversed infinite
  perspective and `Mesh3d`. We take Godot's component shape (one component
  naming a mesh), Bevy's projection and near plane, and Unity's field of
  view. A mesh named by a string rather than a resource sub-object keeps
  the scene file text and the asset funnel the only way in, as every
  other asset is.
- **Bench** (`draw3d`, stage 135; release, this container):

  | Benchmark | Median |
  | --- | --- |
  | `draw3d/cull-group/10k` | 1.32 ms |
  | `draw3d/cull-group-jobs/10k` | 1.21 ms |

  10 000 instances over the five built-in meshes (the spec asked for 20;
  only five meshes exist until mesh files, and the group count barely
  moves the cost, which is per instance), about half outside the view.
  First measured at 2.17 ms: the sort moved whole candidates (some 256
  bytes each) and each built-in was found through a hashed map. Sorting
  20-byte keys and an array of built-in handles halved it, to 1.12 ms;
  the review's fixes — the winding in the key (24 bytes), a determinant
  per instance, the refusal reason kept — brought it to the 1.32 ms
  above. Split by phase
  (best of 40, optimised test build): composing the world's matrices
  0.30 ms, gathering 0.24, culling 0.35, sorting and grouping 0.36 — so
  culling across the pool saves little at 10 000, and the pool is there
  for the cull growing with lists and, later, per-instance light lists.
  The 2D suites are untouched: no 2D path changed.
- **Tests**: `render3d` unit tests (near at depth 1 and far at 0 for the
  three projections to 10⁻⁶; a box past each of the six planes culled and
  one straddling each kept; an orthographic frustum's walls to 0.1 m;
  broken numbers make a finite matrix, near planes of 10⁸ and 10³⁸ m
  included; the WebGL2 budget 11 + 3 = 14 ≤ 16, strides 48 and 112 ≤ 255;
  a stretched normal stays perpendicular to 10⁻⁵; flat and 10⁻⁴ models
  drawn, a flat plane's normal along Y to 10⁻⁶, lines, points, NaN and
  10²⁰ refused; a mirrored model's normal points out; a mesh's four ways
  of being undrawable); `headless_3d.rs` (two
  cubes in either order, as two draws or one instanced, the same picture,
  the nearer at the overlap; 1 cm at 500 m, 0 pixels of the far plane;
  the depth target at 64², 96 × 48 and 17 × 130 with the colour; a 1 m cube
  256 ± 16 pixels at 3 m and 60 m orthographic, none past the far plane;
  an empty scene clears, a bad range is skipped; a mirrored square and
  cube draw their fronts — the square as many pixels as unmirrored, 0
  before the fix — and hide the wall behind them); `draw3d/tests.rs`
  (behind the camera and past a 100 m far plane culled; grouping front to
  back and the same list from another spawn order; zero-scale, despawned
  and NaN instances; a plane flattened to (10, 0, 10) and a 10⁻⁴ cube
  drawn, a line not, a 10²⁰ scale warned; a mirrored cube a draw of its
  own; a missing mesh magenta; a child placed through its
  parent; the 5 184-instance list identical across three workers); the
  built-in mesh tests above; `fanalor-core/tests/scene3d.rs` (the shapes
  scene: each mesh at least 800 pixels and its colour where its projected
  centre lands; the walls at 50 m, 0 pixels behind; the same picture with
  the entities respawned in reverse; a 60 × 30 HUD panel over the 3D
  world to ±60 pixels; a `Camera2D` beside the `Camera3D` drawing the 2D
  world). Web: `shapes3d.mjs` on WebGPU and WebGL2.
- **Not yet**: ~~one frame of 3D and 2D cameras, several 3D cameras, a
  `Camera3D` viewport or render texture, HDR, MSAA and the tonemap~~
  (built in 136); ~~materials, double-sided faces~~ (built in 137) and
  ~~lighting beyond one sun~~ (built in 139) — a single-sided mesh's back faces are
  culled, so a camera inside it sees nothing of it; mesh files (143); a 3D view in the editor, its
  picking and gizmos (145–147); the Network window's map of 3D entities;
  a twenty-mesh bench once there are twenty meshes.

### 2D and 3D cameras draw one frame by priority; a 3D shot is HDR, multisampled and tone mapped (stage 136)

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

### A mesh draws through a standard surface material, lit by one sun and an ambient (stage 137)

"Materials", built for the standard block, with the light a material
needs to be seen. It mirrors *A sprite material is a WGSL fragment
function and its uniforms* (stage 83): one file format, checked when it
loads, a handle that never fails, a bank of pipelines by what varies.

- **The format** (`fanalor-assets` `material.rs`, `material/surface.rs`):
  `MaterialFile` gains `domain: Sprite | Surface` (default `Sprite`, not
  written) and `standard: StandardFile` (not written at its default);
  `shader` and `uniforms` became optional (not written empty). A 0.4 file
  — `domain` absent — loads as the sprite material it was, pinned by the
  shipped `hit_flash.material.ron` read byte for byte. `StandardFile` is
  glTF 2.0's metallic-roughness material field for field — base colour and
  texture, metallic, roughness and their texture (G roughness, B
  metallic), normal map and scale, occlusion and strength, emissive colour,
  texture and strength (`KHR_materials_emissive_strength`), `alpha: Opaque
  | Mask(cutoff) | Blend`, `double_sided`, `unlit` (`KHR_materials_unlit`),
  `uv_transform` (`KHR_texture_transform`: scale, rotation, offset, its
  rotation turning `u' = cos·u + sin·v` as Bevy and three.js read it) —
  every field `#[serde(default)]`, a texture a path string, empty for
  none. `Material` gains `domain` and `surface: Option<SurfaceSource>`
  (the numbers and the texture paths, checked as asset paths); a surface
  material naming a `shader` is refused until custom surfaces (138) rather
  than drawn as something it does not say. `MaterialFile::to_ron` is the
  editor's writer. **A number that is not finite** — RON reads `NaN` and
  `inf` — reads as its default (`StandardFile::finite`; a sprite
  material's uniform default as 0, as its block already wrote it), and a
  block the domain does not read (`uniforms` in a surface file, `standard`
  in a sprite's) is ignored: each said once a read
  (`Material::warnings`). A NaN never equals itself, so left in it made
  every cache comparing materials — the GPU material, the preview, the
  inspector's draft against the file — see a new one each frame.
- **Render** (`render3d/surface/`): `StandardSurface` (the numbers; its
  `DEFAULT` white, metallic 0, roughness 0.5 — Bevy's; Godot's roughness is
  1, Unity's smoothness 0.5 — and `UNLIT`), `SurfaceUniform` (96 bytes,
  NaN refused field by field, the UV transform as a 2 × 3 affine),
  `SurfaceLayouts` (group 0: the frame's view and light, `FrameUniform3D`,
  144 bytes; group 1: the material's block, one linear repeating sampler,
  five textures; a 1 × 1 white for an empty slot — white reads 1 through
  either view), `SurfaceMaterial3D` (the uploaded block and the bind group;
  `is_current` compares the numbers and the five views — wgpu 30 compares
  a `TextureView` by identity, so a texture hot reloaded under its handle
  is seen as new), `SurfaceBank` (the pipelines by `SurfaceKey { alpha:
  Opaque | Mask | Blend, double_sided, winding, pass: Main }`, made on first
  use, within a bank per target format and sample count — at most 18).
  The spec's key named a revision and a vertex layout too: a standard
  material's shader never changes, so the revision arrives with custom
  shaders (138), the skinned layout with skinning (155). **`UnlitPipeline3D`
  and `unlit3d.wgsl` are gone**: `unlit` is a flag in the block, so every
  mesh draws through one shader and an unlit material gets masks, blending
  and both faces for nothing. `Scene3D` gains `lighting`, `MeshDraw3D` its
  `material`; `Renderer::surface_material` makes one.
- **The shading** (`shaders/surface3d.wgsl`, `surface/brdf.rs` its CPU
  twin, number for number): Filament's — GGX in its `|n × h|²` form,
  height-correlated Smith visibility, Schlick Fresnel to white, Lambert
  diffuse `base · (1 − metallic) / π`, `f0 = mix(0.04, base, metallic)`
  (glTF's, Filament's reflectance 0.5), perceptual roughness squared and
  floored at 0.045 (Filament's, under which a highlight is narrower than a
  half float holds), `n·v = |n·v| + 10⁻⁵`. The ambient is a uniform sky of
  that radiance: specular `E · L` with `E = f0·A + B`, A and B from Karis's
  analytic fit of the split sum's table — a constant environment's exact
  specular, near enough — and diffuse `albedo · (1 − E) · L` (its
  irradiance π·L over Lambert's π, less what the specular took, Filament's
  energy split), so a white rough dielectric under a white sky reflects 1
  to 10⁻². **Stage 141 inherits the `(1 − E)`**: its prefiltered cube and
  BRDF table replace L and the fit, not the split. Occlusion darkens the
  ambient only, as in Filament. Emissive adds; unlit is the base colour.
  **The sum is capped at `MAX_LIGHT` = 4096 a channel** (`brdf::MAX_LIGHT`
  on the CPU): a mirror-smooth highlight near grazing reaches some 10⁵ at
  energy 1 and emissive is unbounded, and past 65504 an `Rgba16Float`
  texel is infinite — bloom's threshold (inf / inf) and Reinhard's and
  ACES's ratios then turned it to NaN, which spread over the glow. 4096 is
  low enough that bloom's levels, summed, stay finite; bloom's taps are
  clamped to it too, and the curves' input to 65504 (`Tonemap::MAX_INPUT`),
  so an infinite texel from anywhere upstream cannot make a NaN.
  The view direction is the eye's in perspective and the view's own in
  orthographic (the uniform's `eye.w`). **Every texture is sampled before
  any choice**, `select` for the rest: Tint's uniformity rule, which cost
  stage 136 a whole module. Pinned: the GPU within 1/255 of `brdf::shade`
  at 169 pixels each of a rough dielectric and a smooth metal (2 allowed).
- **Normals and tangents.** The cofactor normal is normalised in the
  fragment stage, as stage 135 left it to. The bitangent is
  `cross(n, t) · w · sign(det M)` — Bevy's `sign_determinant_model_3x3m` —
  the sign riding in the first normal row's unused `w` (−1 mirrored, 1
  otherwise, flat included), so `Instance3D` keeps its 7 attributes; the
  tangent is the model's 3 × 3 times the mesh's, made perpendicular to the
  normal before the cross. **A back face is lit as the front turned
  round** — the whole frame, as Filament turns its tangent frame —
  `select(−1, 1, front_facing)` on the final normal: a double-sided
  surface's inside, and every face of a flat model (stage 136's note: its
  cofactor is unnegated, so it points to whichever side the flattening
  left). The side faces of a flattened cube have no normal at all and face
  the eye. Pinned: a normal map leaning along the tangent and one along the
  bitangent, each under a light grazing from its side, within 2/255 of the
  CPU with the map's bytes as data — and not within 2 of the CPU reading
  them as sRGB; a mirrored wall lit as the unmirrored one; a double-sided
  plane's back as its front.
- **Alpha.** Opaque writes alpha 1 (an overlay is see-through only where
  nothing drew). Mask discards under the cutoff at one sample; under MSAA
  it is **alpha to coverage** (`fs_mask_coverage`), alpha sharpened to a
  pixel-wide ramp about the cutoff (`(α − cutoff) / fwidth(α) + ½`, Ben
  Golus's) so the samples step across the edge instead of half the pixel
  turning to mush. **The colour is written whole**: the covered samples
  already weigh it by the coverage when they resolve, and premultiplying
  it as well (as the first review fix did) darkened every cut-out's edge
  to coverage² — a white edge over black read 137 at half coverage, not
  188. The alpha output is the coverage (alpha to coverage reads it), and
  the mask pipeline blends alpha by `Max` (factors One, colour replaced),
  so over an opaque clear a covered sample stays opaque. Over a
  transparent overlay a covered sample keeps the coverage as its alpha,
  so the resolved edge lets up to `coverage − coverage²` of what is behind
  through (a quarter at half coverage): WebGL2 has no sample-mask output,
  so there is no exact answer for both. Pinned by
  `headless_surface_inputs.rs`: a white edge over black at 1, 2 and 3 of 4
  samples reads 137, 188 and 225 ±2, opaque. Blend writes premultiplied colour through
  `PREMULTIPLIED_ALPHA_BLENDING`, the 3D target's and the composite's
  convention, depth-tested and not written.
- **Draw order** (`draw3d/group.rs`): a 24-byte key — the order, one
  `u64`: for the opaque and masked the pipeline packed `class << 3 | sides
  << 2 | winding` above the material's slot, for the blended their class
  alone — then the mesh's slot, the view depth, the entity index. Opaque and masked: one draw per pipeline, material and mesh, the
  meshes of one pipeline and material by their nearest instance (stage
  135's early depth rejection, kept within a material). Blended: after all
  of them, **back to front by each instance's box centre**, consecutive
  instances of one pipeline, material and mesh merged into a draw. Sorting
  by centre is Unity's and Godot's; two transparent meshes that pass
  through each other can still sort wrong, which only order-independent
  transparency solves (not in 0.5).
- **Light** (`fanalor-scene` `directional_light3d.rs`, `environment3d.rs`,
  `lighting3d.rs`): **`DirectionalLight3D { color, energy }`** (white and 1
  not written), shining down its entity's −Z. One lights a view: the one on
  the lowest entity index — a list is 139's — the rest warned about once,
  as is a light with a negative or non-finite colour or energy (skipped for
  the next, and not counted among the lights "more" than the one used).
  **`energy` is the light units' stored value**: illuminance
  over K, so `color · energy` is what the shader multiplies by, Simple
  units' fixed EV100 15 exposure maps K to 1, and Physical units (142) show
  the same number as lux. **`Environment3D { ambient }`** (linear RGB, the
  sky's luminance over K): on the camera's entity it is that camera's,
  otherwise the world's — the lowest-index one on an entity with no camera,
  the rest warned about once. **With none, the ambient is a dim 0.1 grey**,
  so a first scene with no light is still seen: Godot's default
  environment lights by its clear colour, Bevy's `AmbientLight` by a dim
  white; an `Environment3D` of black makes the dark. Both components are
  registered, so the bridge and the MCP server set them.
- **`MeshInstance3D::material: Option<AssetPath>`** (not written when
  `None`): none, a material not loaded yet, or one that cannot draw is
  the default white standard, the last warned about once per entity (a
  sprite material on a mesh, or the store's error). The color multiplies
  the base colour. Two shipped scenes changed: `scenes/shapes3d.ron` and
  `scenes/mixed3d.ron` name the new `materials/unlit.material.ron`, so
  their flat colours stay what their tests and web tests pin, unlit; the
  stage-136 test helpers do the same.
- **The frame** (`fanalor-core` `draw/world3d/`): before a frame,
  `resolve_materials` loads every mesh's material and the images it names
  (`mesh_instance3d::resolve_world`), so the draw list and the frame read
  the stores unchanged; `Surfaces` keeps one GPU material per handle and
  the default, remade when `is_current` says. A data slot whose image would
  not load is left empty (the checker as normals would be nonsense), a
  colour slot shows the checker; a render texture named as an image is
  left empty and warned about once — the frame's producer-before-consumer
  order does not read surface images yet, and a camera must never sample
  the texture it draws into.
- **Editor**: the mesh's inspector names its material (typed or dropped)
  and **New surface material** writes one (`materials/surface[-N]`);
  under it, **surface material** edits the file through `SurfaceDoc` —
  fields per block, path fields texture images drop on, colour pickers
  (`color_edit_button_rgba_unmultiplied` and `_rgb` take linear colour and
  show sRGB). **The file is shared**, as Unity's material inspector and
  Godot's `StandardMaterial3D` resource are: an edit is written when it
  settles (no drag, no popup, nothing typed) — or, mid-drag, when the
  inspector switches to another material's file (`SurfaceDoc::switch_to`:
  the switch ends the edit), or on any frame once nothing is busy, a mesh
  selected or not — the material reloaded so every mesh draws it that
  frame, and it is not in the scene's history. The file's leading comments
  are kept (`fanalor_assets::leading_comments`, which `cargo xtask migrate`
  now calls too); a write that fails is shown under the fields and not
  retried until the draft changes. The
  **live preview** is `UiFrame::surface_preview(key, size, source)`:
  `SurfacePreviews` draws each preview asked for after the layout — again
  only when its numbers, images or the 3D format changed — a metre sphere
  under a key light into a target egui samples through its raw view, an id
  from the next frame (the viewport's one-frame rule); one not asked for
  in 120 draws (`KEEP_DRAWS`) is let go, its target and its egui id
  (`EguiLayer::free_view`) with it. The asset browser's tile for a surface
  material is the same preview, small — which loads each material file a
  tile is drawn for into the session's `Materials`, as a texture tile
  uploads its texture: the browser's cost is what is on screen, cached for
  the session, and a broken material is warned about once when its tile
  first shows, as it would be when a mesh first named it. Create ▸ 3D ▸
  Directional Light and ▸ Environment; inspector sections for both.
- **Streamed loads prefetch surface images**:
  `format::surface_texture_paths` reads each mesh's material file on the
  loader's worker (`fanalor_assets::read_material_file`) and lists its
  images with the sprites' (`texture_paths`), so they are decoded before
  the meshes naming them spawn.
- **What the engines do**: Godot's `StandardMaterial3D` is a resource the
  inspector edits in place, shared by every mesh using it, with shading
  mode `Unshaded`, transparency `Alpha` / `Alpha Scissor` / `Alpha Hash`
  and a cull mode; Unity URP's Lit has Surface Type Opaque/Transparent,
  Alpha Clipping and Render Face; Bevy's `StandardMaterial` is glTF's
  inputs with `AlphaMode::{Opaque, Mask, Blend, …}`, `double_sided`,
  `unlit` and `perceptual_roughness` 0.5; Filament defines the maths. We
  take glTF's inputs as Bevy does (an imported model needs no translation),
  Filament's BRDF, Bevy's defaults, and Godot's and Unity's shared,
  edited-in-place material file.
- **Tests**: `surface/standard.rs` (the UV transform as KHR's to 10⁻⁶,
  broken numbers the identity; a cutoff kept in 0..1), `surface/uniform.rs`
  (the block's fields, NaN refused), `surface/brdf.rs` (GGX covers the
  surface once, ∫D(n·h)dω = 1 to 2·10⁻³ at four roughnesses; Fresnel f0
  head on and 1 grazing; G within 0..1; a white rough dielectric lit head
  on is 1/π + 0.04/4π, under a white sky 1 to 10⁻²; a metal's mirror highlight over 20× its off-angle
  value; a mirror highlight near grazing capped at 4096, every curve finite
  for inf and NaN), `surface.rs` (the shader validates with naga; 5 textures, 1
  sampler, blocks of 96 and 144 bytes, 5 of 15 inter-stage locations,
  against `downlevel_webgl2_defaults`), `lighting.rs` (toward the light,
  colour × energy, NaN ambient refused, orthographic marked),
  `headless_surface.rs` (a white unlit material reads 255 ±1; the BRDF
  within 2/255 of the CPU at 169 pixels each — measured 1; both normal maps; a UV offset of a
  quarter moves a 4-texel strip by one texel, wrapping; a mask cuts at 1
  and 4 samples; a quarter-opaque blue over red reads 225, 0, 137 ±1; a
  double-sided plane's back lit as its front; a mirrored wall lit as the
  unmirrored; the metallic × roughness sphere grid, each smooth sphere's
  peak above the rough one's), `headless_surface_overflow.rs` (a
  mirror-smooth sphere's rim lit from behind and a sphere of emissive
  10³⁰, bloom on, exposed to 10⁻⁴, through every curve: 0 saturated
  pixels — 794 before the cap and the hardening — the glow drawn),
  fanalor-assets' `materials/tests.rs` (the 0.4 file loads as `Sprite`; NaN
  and inf read as defaults, a sprite uniform's as 0, each warned; a
  `standard` block in a sprite file and `uniforms` in a surface file
  warned; a surface block loads, defaults filled; a bad
  texture path and a shader refused with why; the editor's writer reads
  back equal, writing nothing a surface does not use), `draw3d/
  material_tests.rs` (three blended instances drawn 9, 6, 4.5, 3 m back to
  front after the opaque, in either spawn order, three draws; opaque draws
  grouped by material, masks after; a sprite material on a mesh warned once,
  one not loaded quietly the default), `lighting3d.rs`, the component
  round trips, `surface_doc.rs` (an edit written only once settled, the
  material reloaded; a switch mid-edit writes the draft and keeps the
  file's comments; NaN reads as the default and writes nothing; a failed
  write kept, not retried until the draft changes),
  `draw/world3d/previews.rs` (drawn once, transparent corner, gold lit
  toward the light by 60 levels, drawn again when rougher, not when
  unchanged, let go with its id after 120 draws unasked), `fanalor-core/tests/materials3d.rs` (the shipped
  scene: the unlit sphere AgX of its colour ±2, every lit sphere 30 levels
  brighter toward the light, the gold's peak 100 over the iron's, the box
  through the glass, the grate's bars and holes; two blended quads in
  either spawn order the same picture, the middle pixel within 2/255 of
  blue over green over red and not of the reverse). Web:
  `materials3d.mjs` on WebGPU and WebGL2 — the floor, the unlit sphere and
  the glass in the native frame's colours within 6, no magenta.
- **Bench** (`draw3d`, release, this container; no materials store, so
  every instance the default):

  | Benchmark | Stage 136 | Stage 137 |
  | --- | --- | --- |
  | `draw3d/cull-group/10k` | 1.32 ms | 1.47 ms |
  | `draw3d/cull-group-jobs/10k` | 1.21 ms | 1.34 ms |

  `fanalor-bench compare`: +11 %, inside the 30 % limit. First measured at
  +19 % and +29 % with a 32-byte key carrying both handles' generations
  and a comparator that split the blended on every comparison; a handle's
  slot alone tells two live meshes or materials apart within one frame, so
  the key went back to 24 bytes — the order (pipeline above material, or
  the blended class alone) as one `u64` — and the runs read the rest off
  the candidates. What is left is the bigger candidate (the material, its
  class and sides) and a material lookup per instance.
- **Not yet**: ~~point and spot lights,
  several directional lights, light layers~~ (built in 139); ~~shadows~~ (built in 140); ~~an HDR
  sky that lights — metals reflect only the ambient's constant sky, so they
  are dark~~ (built in 141); ~~physical units and exposure~~ (built in 142); mipmaps, anisotropic
  filtering and a per-material sampler — surfaces always sample linearly
  and repeat, whatever the project's texture filter; a second texture
  coordinate set per slot (glTF's `texCoord`); a 3D surface showing a
  render texture; vertex colours; per-instance overrides of a material's
  numbers beyond the tint; material edits in an undo history of their
  own; a preview whose mesh and light can be chosen; order-independent
  transparency; the editor's 3D view (145).

### A surface material may write its own `surface()`, composed around the engine's vertex stage and lighting (stage 138)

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

### A view's lights are one array; each instance is lit by the eight that matter most to it (stage 139)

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

### One sun a view casts shadows, through cascades fitted to spheres and snapped to texels (stage 140)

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

### A sky lights by nine harmonics and a cube prefiltered per roughness, made when its panorama loads (stage 141)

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

### Light is authored in simple or physical units, and a 3D camera is exposed by EV100, fixed or adapted on the GPU (stage 142)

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

### A glTF file is parsed from bytes, refused whole or stored as parts under sub-asset paths (stage 143)

"Models: glTF", built for parsing and assets. It mirrors the 2D decision
*Hot reload swaps contents under a stable handle*: a model's parts are
handles like a texture's, and a re-import replaces what is behind them.

- **Two crates, one direction.** `fanalor-gltf` (new; the only crate
  naming `gltf` 1.4.1 and `bevy_mikktspace` 1.0.0) turns bytes into an
  engine-neutral `Model` — primitives as separate attribute arrays,
  materials as glTF's numbers with image indices, images as embedded
  bytes or a relative path, the node tree with TRS, cameras and
  `KHR_lights_punctual` lights in their own units — and depends on no
  engine crate, so it is tested with bytes alone. `fanalor-assets` owns
  the asset root, the funnel (`fs::read`: the disk, or the web build's
  mounted pack) and the three stores, so `Models` lives there and hands
  `parse` a `fetch` closure for external buffers. Images are not
  fetched by the parser: a relative image comes back as its path and
  goes through `Textures::load`, so two models naming one PNG share it.
- **`gltf` without `utils` or `import`.** `import` reads the file
  system, decodes images with its own `image` and base64 0.13, and
  would bypass the root and the funnel. `utils`' accessor reader
  computes `count - 1` and `stride * (count - 1)` unchecked from a
  number the file chose (a debug panic on `count: 0`, a wrapped range in
  release) — so it is not enabled, and `accessor.rs` reads every
  accessor with checked arithmetic, refusing a range past its view or
  its buffer with the numbers. `Glb::from_slice` subtracts 12 from the
  header's length unchecked, so the header is checked first. The
  document is parsed `from_slice_without_validation`, its
  `extensionsRequired` refused by name (Draco, meshopt, KTX2/BasisU,
  WebP, quantized vertices: what a person unticks in an exporter), then
  validated through `Document::from_json` — after which the wrapper's
  `unwrap`s (texture sources, spot parameters, default scene) hold.
- **Refused whole, with the reason.** `GltfError` names the extension,
  the URI and why, the accessor and its byte range, the index and the
  vertex count, the cap and the size; `Models` logs it once and stores a
  `ModelAsset` with `error` set and no parts, so a scene naming one of
  its primitives opens and draws the magenta cube, warned once by
  `Meshes::resolve`. Caps (`Limits::DEFAULT`) are of two kinds. Counts
  the JSON states, checked once it is deserialized — itself capped at
  64 MiB (the `.gltf`, or a `.glb`'s first chunk by its declared length)
  before `serde` runs: 16 384 primitives and meshes, 262 144 accessors
  and buffer views, 1 024 buffers, images and cameras, 4 096 textures,
  materials and lights, 65 536 nodes, 16 Mi elements an accessor. And
  running totals (`budget.rs`) charged *before* what a count asks for is
  allocated, however often the same thing is named: 16 Mi vertices (a
  primitive's `POSITION` count, charged per primitive reading it, plus
  the unwelded corners of flat normals; every other attribute must
  match `POSITION`, checked from the JSON before it is read), 48 Mi
  indices (read, made for an unindexed primitive, and a strip's or fan's
  list), 512 MiB of buffer bytes actually arriving (the binary chunk,
  `data:` URIs, each fetched file — and `fetch` is told what is left, so
  `fs::read_at_most` refuses a larger file from its size before reading
  it; a URI several buffers name is fetched once, each buffer copying
  only its declared slice), 512 MiB of embedded image copies (a thousand
  images on one view are charged a thousand times). File itself: 512 MiB,
  checked from its size before it is read. An accessor with no buffer
  view never reaches the reader: `gltf`'s validation refuses it as
  missing data unless sparse, and sparse is refused. A node
  with two parents, a self-child or a loop is refused, so a later walk
  cannot recurse forever. A URI with any scheme but `data:` (RFC 3986's
  grammar, so `C:\` is one too) or an absolute path is refused before
  `fetch` is asked; `models/beside.rs` joins a relative one to the
  model's folder, lets `..` climb within the root
  (`../textures/a.png`), refuses one past it, and checks the result
  with `AssetPath::new` again. An image that will not decode is not a
  refusal: it is the checker under its own handle, as any texture.
- **What is made**: flat normals (unwelded) when a primitive has none,
  as glTF requires; MikkTSpace tangents (`bevy_mikktspace`, default
  features: byte-identical to the C reference) when it has no `TANGENT`
  — fed V flipped (`1 − v`), because glTF's UV origin is the top-left and
  MikkTSpace measures V upward, so `cross(normal, tangent) * w` points
  up the image as the built-in meshes' do. Written per vertex index, as
  Bevy does; a vertex the algorithm leaves without one (a degenerate
  face with no neighbour) gets a perpendicular unit vector. Strips and
  fans become lists, counter-clockwise. `COLOR_0`, `TEXCOORD_1`+, a
  texture reading another UV set, morph targets, points and lines, empty
  primitives, skins and animations are each counted and said once per
  file (`Model::warnings`), and `Models` says only warnings a reload has
  not said before.
- **Sub-asset paths** (`models/label.rs`): `file#Mesh{m}/Primitive{p}`,
  `file#Material{n}`, `file#Image{n}` — the file's own indices, Bevy's
  labelled-asset shape. They are plain `AssetPath`s (`#` is allowed, `:`
  still is not), so a `MeshInstance3D`'s mesh and material fields, the
  scene format and every store take them unchanged; `ModelLabel::split`
  splits at the last `#` and only for a `.gltf`/`.glb` file, so a file
  whose own name holds `#` still works. A primitive goes into
  `Meshes::insert_file`, a material into `Materials::insert_surface` (a
  `MaterialFile::surface` whose texture fields are the image paths, so
  the existing resolve finds them), an embedded image into
  `Textures::provide` (decoded on the CPU first: `decode_image`, PNG or
  JPEG by their bytes; the workspace `image` gained `jpeg`). Everything is
  prepared and checked on the CPU (`models/prepare.rs`) before any store
  is touched, so a refusal never leaves a model half in — except the
  images, kept encoded and decoded one at a time as they are installed,
  so a model never holds every image's pixels at once (a bad one is the
  checker, not a refusal). A decode reads the header's size first and
  refuses a side of 0 or over the device's `max_texture_dimension_2d`
  (`decode_image_within`; `MAX_DECODE_SIDE` 16 384 without a device),
  then sets `image::Limits` from that size (`max_alloc` = the size at 8
  bytes a pixel, 16-bit RGBA's) — a 400 KB PNG declaring 22 000² never
  allocates — and `Texture::from_rgba8` refuses the same before wgpu
  sees it. Material factors are clamped into range (non-finite ones
  read as their defaults) and a non-finite `TEXCOORD_0` reads as 0, each
  warned; MikkTSpace's zero or non-finite tangents count as none. URIs
  are judged after percent-decoding (`%2F`, `C%3A` are refused as
  absolute and a scheme), a `%` takes exactly two hex digits, and
  whitespace inside a `data:` URI's base64 is skipped.
- **On demand, before the frame** (`fanalor-core`'s
  `world3d/models.rs`): each frame, a mesh instance's mesh or material
  path not seen before is split; a model part loads its file into the
  stores, before `resolve_surfaces` reads the materials. A path is
  judged once (a set of seen paths), so the per-instance cost is a hash
  lookup.
- **Hot reload updates every handle.** `.gltf`, `.glb` and `.bin` are
  watched, and any other file a model names beside it is passed on once
  named (`AssetWatcher::also_watch`, fed from
  `Models::take_new_dependencies` each frame). A buffer is a dependency
  from the moment it is named, before it is read, and a refused load
  keeps its dependencies — so the `.bin` whose absence refused a model
  reloads it when it appears. `Models::reload` takes a model file or a
  buffer one named,
  prepares it again and installs it under the handles the old parts had:
  `Meshes` replaces the triangles (re-uploaded next frame), `Materials`
  the file with a new revision (pipelines made again), `Textures` the
  pixels and bind groups. A primitive the file lost is removed from
  `Meshes` (its instances draw the cube); a lost material stays as it
  was. A re-import that is refused keeps everything and warns. Every
  `#ImageN` texture of a reloaded model has its editor thumbnail
  refreshed, as a reloaded texture's is. Materials and images a re-import
  no longer has stay in their stores until the next load of a scene.
- **Tests**: `fanalor-gltf` — `uri.rs` (schemes, `data:`, percent
  escapes), `tangents.rs` (a wall, a floor and its mirror, a sheared
  triangle against Lengyel's tangent, all within 1e-4; flat normals),
  `parse/mesh.rs`, `warnings.rs`, `tests/parse.rs` (fixtures written by
  the tests through `fanalor-testkit::gltf`: a triangle with a `data:`
  buffer, a `.glb` of two meshes and a tree, a textured quad with
  `KHR_texture_transform`/`KHR_materials_unlit`, generated tangents equal
  to (1, 0, 0, 1) within 1e-4; refused: a bad index, an accessor past its
  view, three caps, Draco, a scheme and a fetch refusal, a short buffer,
  a cut GLB header, a loop and two parents; warned once: colours, a
  second UV set, morph targets; cameras and lights). `fanalor-assets` —
  `models/{label,beside,tests}.rs` (two meshes by label, a `.bin` and a
  texture beside the model, a URI escaping the root for a buffer and an
  image, PNG and JPEG inside, a model read from a mounted pack with no
  disk, Draco and caps), `meshes.rs` (a file mesh replaced under its
  handle and removed), `tests/models.rs` (GPU: the stores filled by
  label, a re-import swapping all three under their handles, the lost
  primitive magenta, a refused re-import keeping everything, a `.bin`
  reloading its model). `fanalor-render` — `decode_image` tells PNG and
  JPEG apart. `fanalor-core/tests/models3d.rs` — a textured unlit quad
  through the frame with no tone curve reads back its PNG's own bytes
  (±2; sampled as linear it would be 28 brighter), then the file saved
  in another colour draws that through `Headless::reload`; the shipped
  `scenes/models3d.ron` draws `models/pair.gltf`'s panel and tile in
  their colours. Web: `models3d.mjs` on WebGPU and WebGL2.
- **What the engines do**: Bevy loads glTF as one asset with labelled
  sub-assets (`#Mesh0/Primitive0`, `#Material0`), generates MikkTSpace
  tangents with the same crate, refuses unsupported required extensions,
  and hot reloads the whole file; Godot imports a glTF into its own
  resources and a scene on import (`.import` files), Unity into a model
  prefab with sub-assets. Ours is Bevy's runtime shape — the format is
  the file, no import cache — because the editor has no import pipeline
  and a web build reads the same files; import settings beside the file
  are 144's, as Godot's `.import`.
- **Not yet**: ~~placing a model as a prefab instance~~ (built in 144); skins and
  animations (154–155); the file's samplers (wrap, filter: the project's
  filter applies); a texture on `TEXCOORD_1`; a `KHR_texture_transform`
  per texture (the base colour's applies to all, warned); sparse
  accessors (refused with that reason); morph targets; quantized vertices
  (`KHR_mesh_quantization`, refused though the reader could take it,
  because `gltf`'s validation will not); Draco, meshopt, KTX2/BasisU,
  WebP; loading a model on a worker (prepare is CPU-only and could move
  onto `fanalor-jobs` unchanged; 144 kept it on the frame, see its
  Not yet); an asset-browser entry and thumbnail for a model (built,
  144).

### A model is a prefab its file generates, its records named by node paths (stage 144)

"Models: glTF", built for the scene half. It mirrors the 2D decisions
*A prefab is a scene file, and an instance forgets it* and *An instance
follows its file, but for what it overrides*: a model is one more way to
read a prefab file, and everything stage 64 built — spawn, sync,
overrides, revert — runs on it unchanged.

- **The store reads a model as a prefab.** `Prefabs::read` sends a
  `.gltf`/`.glb` to `fanalor_scene::model::scene_file` instead of the RON
  parser: the model's root (named after the file, at the identity — it
  is an instance's placement, which a sync never touches), its one
  child the **import record** (`Import`, holding the import scale —
  Godot's import root), then under it one record per node with `Name`,
  `Transform3D` (the file's TRS),
  `MeshInstance3D` for its mesh's first primitive (each further
  primitive a child record at the identity, `#Primitive{p}` under it),
  its `KHR_lights_punctual` light (lux and candela over K = 1.2 · 2¹⁵,
  a spot's cone in degrees, its range times the import scale, no range
  the engine's 5 m, warned once a model — a range derived from the
  intensity would hang on the exposure) and its camera (degrees, planes
  and size times the import scale, a value `Projection3D::problem`
  rejects replaced by its default and warned once; **inactive**, so a
  placed model never takes the scene's view; the file's aspect ratio is
  not kept). Each value is written
  through the registry, so a sync compares exactly. Mesh instances name
  143's sub-asset paths, so the parts load on demand as before.
- **The tree is read without the buffers.** `fanalor_gltf::outline`
  runs the same front half as `parse` — size, GLB header, JSON cap,
  required extensions, validation, count caps, the forest check — and
  stops: no buffer fetched, no accessor read, no tangent made. Natively
  only JSON is read: a `.glb`'s header and then its JSON chunk
  (`glb_json_range`, `fs::read_range`), never its binary chunk, at most
  `json_bytes` (review S2: a 1 GB model cost a 1 GB read to place). A model
  instanced a hundred times is outlined once (the store caches it) and
  its vertices read once (by `Models`, when a part is first drawn). A
  file the outline accepts but `parse` refuses (a missing `.bin`) spawns
  its tree with magenta parts, warned once, as a scene naming a refused
  model's parts already did; a file the outline refuses spawns nothing,
  logged, as any prefab that will not read.
- **Record ids are node paths.** Names from the root, escaped (`/`, `[`,
  `]`, `#`, `%` percent-encoded), an index only between siblings sharing
  a name (`Wheel[0]`, `Wheel[1]`), `Node` for an unnamed **or empty**
  node; the id a UUID v8 of an FNV-1a/SplitMix hash **of the parent's id
  and the segment** (`child_id`), built a segment at a time, so no path
  string is written and a deep tree of long names costs each node its
  own name once (review B2: whole-path strings made 4000 nested
  1000-byte names take 20 s; now 0.3 s for that and 20 000 siblings).
  No segment is empty and the root's id is no segment's (review B1: an
  empty name escaped to the root's path, shared its id and renamed the
  root on a sync); a scene file whose records still share an id — only
  a 128-bit collision can — is refused. The parser caps a tree's depth
  (`Limits::node_depth`, 512) and a node's name (`node_name_bytes`,
  1024), refused with the reason. The id is pinned by a test: a change
  would orphan every saved override. **An index is a place**: a
  same-named sibling inserted before others, or two swapped, moves the
  later ones' indices, and an override stays on whichever node is now
  at its index — the file says nothing else that survives a re-export,
  and Unity and Godot key by name path alike. **Names compare byte for
  byte**, not Unicode-normalized: art tools write NFC and a re-export
  writes what it wrote, so normalizing would only merge names the file
  keeps apart. A re-export that keeps the
  tree keeps every id, so every override; a renamed node is a new
  record, and the part of the old one is despawned with what it
  overrode **reported**: `SyncReport::lost` (`LostOverride`: the record,
  its name, the components) and a warning naming them — Unity's orphaned
  overrides, said rather than silently dropped — every lost part read
  before any is despawned, so an overridden child of a renamed node is
  said too (review S1), in record order; the inspector shows what a Save
  lost, the console every sync's. Instance entities get
  `SceneId::derived(root, record)` (a new `Ids::Derived` in the spawn,
  for models), the id a sync already gives an entity a file gained, so
  they sort among their instance and a spawn and a sync agree.
- **Import settings beside the file** (`fanalor_assets::ModelImport`,
  `crate.glb.import.ron`, Godot's `.import`): `scale` (on the import
  record, so it syncs — the root's transform is the placement and is
  never synced — and an instance that moved a top node still takes a
  new scale; review S8: baked into the top nodes, an override there
  silently blocked it), `materials` (a surface
  material instead of the file's, by the file's material name: Unity's
  material remapping), `colliders: None | Convex | Mesh` (stored and
  shown; stage 149 makes them). Missing means defaults; defaults are not
  written; a scale that is not a positive finite number and an unknown
  field are refused with the reason, and the model is then imported with
  the defaults, warned — a typo must not take every instance out of the
  scene. The settings are read with the model, so `Prefabs::reload` of
  the settings file reads the model again (`ModelImport::model_of`), and
  the watcher (`is_model_import`, no longer a scene for `is_scene`)
  re-syncs every instance in a running game.
- **A model is its exporter's.** `prefab::apply` and `prefab::write`
  refuse a model (`WriteError::Model`) — writing RON over a `.glb` would
  destroy it — and the editor neither offers Apply nor opens a model in
  prefab mode (Unity's model prefab is read-only likewise). An instance
  is changed by its overrides, Revert works as for any prefab, and the
  import settings are edited on its root in the inspector: a draft (egui
  per-id storage, keyed by the model) that follows the disk — read again
  when the settings file or the model changes, its edits kept and the
  change said (review S5). Save writes the file atomically
  (`model::write_import`, the scene save's `atomic::replace`; review S7)
  and re-syncs every instance, and is **not an undo entry** (review S6),
  as Unity's Apply of import settings is not: the settings are a file
  beside the model, and an Undo that put the instances back while the
  file stays would leave them out of step with it; the frame records
  nothing (`History::skip_frame`) and earlier entries stay.
- **The editor**: the asset browser lists models (`EntryKind::Model`,
  `t:model`) with a thumbnail — the model loaded into the stores an
  instance fills, lit, framed whole (its bounds' sphere at a 30° field of
  view) into an offscreen target (`ModelPreviews`, the material
  previews' shape), at most two a frame so a folder of models spreads
  its parsing, drawn again only when one of **its own** files changes
  (`ModelPreviews::file_changed`: the model or a buffer it read), the
  model let go once drawn when no scene holds it (review S4) — and its
  import settings (`ModelImport`, an
  "IMPORT" tile). Double-click or Instantiate places an instance at the
  origin, selected, one undo entry; dragged into the 3D view, it lands
  on the surface under the pointer (146's drop, `Dropped3D::Model`).
- **Models let go across scene changes** (143's review, N6): the set of
  judged paths in `world3d/models.rs` is emptied, and every loaded model
  no `MeshInstance3D` names is unloaded (`Models::unload`: its
  primitives leave `Meshes`; materials and images stay, as any texture a
  scene stops naming does), after a scene request and at the end of a
  change over frames. A model's hot reload now swaps its parts **and**
  re-syncs its instances (before, the prefab reload's `continue` would
  have skipped the parts).
- **Parsing stays on the frame thread.** A model's first part drawn
  parses and prepares the whole file in `resolve_models`; a large model
  hitches that frame. The load budget (`update_loading`) does not fit:
  it shares a frame between divisible units, and a model's prepare is
  one indivisible call. Moving it means `Models` taking a model prepared
  on the load pool (as `Decodes` hands `Textures` a decoded image) and
  instances drawing nothing until it lands — **Not yet**, below. The
  scene half added no frame cost beyond the outline (the JSON alone).
- **What the engines do**: Unity imports a model as a read-only model
  prefab whose objects' file ids are derived from their hierarchy
  paths — a renamed node orphans its overrides — with scale factor,
  material remapping by name and "Generate Colliders" in its import
  settings; Godot imports a glTF into a scene with an `.import` file
  (root scale, per-mesh physics: static or dynamic, convex or trimesh)
  and tracks instance overrides by node path; Bevy spawns a glTF's scene
  as a `SceneRoot` and, on reload, spawns it again — no overrides kept.
  Ours is Unity's model prefab with Godot's `.import` file beside it,
  because stage 64's instance machinery already is Unity's, and
  Bevy's labelled sub-assets (143) for the parts. Unity's and Godot's
  import caches are left out: the file is read as it is, natively and
  on the web.
- **Tests** (review round: `fanalor-gltf/tests/caps.rs` a tree 8 deep
  read and 9 refused at a cap of 8, a 17-byte name over 16 refused, a
  zero, a long and a flattened rotation the identity or unit and warned;
  `tests/outline.rs` a GLB outlined from its JSON chunk alone equal to
  the whole, the JSON cap held by `glb_json_range` and `outline`;
  `fanalor-assets` `fs.rs` a range cut at a file's end in a pack and on
  disk, `models/outline.rs` a GLB whose binary chunk is cut off still
  outlined, refused over the cap and when its JSON is cut;
  `fanalor-scene` `model/tests/robust.rs` the empty-name file of five
  records with five ids, the child under its parent and the root still
  `car` after a sync, 4000 nested 1000-byte names and 20 000 siblings in
  under 5 s, a front wheel inserted shifting the override to the wheel
  now second, names posing as paths; `model/tests/compose.rs` a matrix
  node and a mirrored one, a rotated child of a parent scaled 3×1×1, each
  within 1e-5 of glTF; `model/parts.rs` a camera's planes scaled and
  undrawable values the defaults, a range scaled and the default not;
  `model/write_import.rs` a refused save leaving the file and no `.tmp`;
  the renamed lamp's test also overrides its eye, both reported;
  import settings move the import record and a moved top node keeps its
  override under the new scale, the lamp's 7 m range 3.5 m;
  `fanalor-core` a preview not redrawn for another model's file, three
  previews drawn two then one, their models let go, a scene's kept;
  `fanalor-editor` `instance/reimport/tests.rs` a Save after a rename
  leaves one entry, whose Undo takes back the rename and not the scale.)
  Stage tests: `fanalor-gltf/tests/outline.rs` — the outline equals the
  whole read's nodes, roots and primitives (a line primitive skipped by
  both, indices 0 and 2), never fetches a buffer (a missing `.bin` it
  outlines, `parse` refuses), refuses Draco, a cap (3 nodes over 2) and a
  loop. `fanalor-assets` — `models/import.rs` (beside the model, defaults
  written as `()`, a round trip, scale 0, −2, ∞ and NaN refused, a typo
  refused, a missing file the defaults), `browse` (a `.glb`, a `.GLTF`,
  an `.import.ron`). `fanalor-scene` — `model/record_path.rs` (a pinned
  id, `Wheel[0]`/`Wheel[1]`/`Node`, escaped names), `model/parts.rs`
  (2·K candela → energy 2 within 1e-6, 100 000 lux, a 45° cone, the 5 m
  default range, an inactive camera at 0.8 rad → 45.84°), `model/tests.rs`
  (a car of five nodes: each spawned world matrix equal to glTF's
  composition within 1e-5; sub-asset paths and the second primitive a
  child; eight parts (the import record with them); ids `derived(root, record)` sharing the root's 48
  time bits; a re-export moving one wheel changes one component and
  keeps the other wheel's colour override; two `Wheel`s keep their ids
  and overrides; a renamed lamp despawns, its energy override reported
  in `lost`, and `Torch` spawns at the file's energy; import settings
  at scale 0.5 re-sync an open instance — the import record at 0.5,
  the wheel's world matrix within 1e-5, Wood replaced, the override and
  the placement kept; a model that will not read spawns nothing and
  broken settings fall back; Apply and write refused, the glTF byte for
  byte unchanged). `fanalor-core` — `world3d/model_previews/tests.rs`
  (eight corners of boxes 0.02, 2 and 500 m across inside the frame;
  a quad's preview drawn once, not again unchanged, again after a
  reload, its middle's alpha ≥ 250 and its corner 0),
  `world3d/models/tests.rs` (of two models, the one no instance names
  unloaded — its mesh missing, the paths forgotten — and read again
  when named).
- **Not yet**: loading a model on the load pool (above); ~~a drop onto a
  surface~~ (built: 146's drop places a model as an instance); a variant of a model, or Apply into one (a `.ron`
  prefab holding a model instance works, as any nested instance);
  replacing an unnamed material (by name only); per-node import options
  (Godot's) and a choice of the file's scenes (the default scene's roots,
  as 143 reads them); a glTF light's infinite range (5 m) and a camera's
  fixed aspect ratio; unloading a model's materials and images (a
  thumbnail's too); an identity for same-named siblings that survives
  reordering (the file has none); Unicode-normalized names; undoing a
  Save of import settings (not an entry, above); derived ids for every prefab's spawn (models only:
  a `.ron` prefab's entities keep fresh ids); the colliders themselves
  (149); skins and animations (154–155).

### The editor's 3D view is a pivot, a turn and a distance, drawn through no entity (stage 145)

"The editor in 3D", built for its first three bullets: the switch, the
navigation and the preview light. It mirrors *The editor owns the editor
camera* (the camera is the tool's, not the world's, and its input is
scoped to the viewport by us, not egui) and *The editor snaps to a grid*
(the grid's step, doubled as the view backs off).

- **The switch** (`view3d/dimension.rs`): a `2D | 3D` pair in the
  toolbar, beside `Scene | Game`, and the View menu's radio. A scene opens
  in the view it was last shown in, else in 3D when it holds a
  `Transform3D`, else in `editor.ron`'s `default_view` (`D2 | D3`, the
  names `AnyShot` and `InterestPoint` already use; 2D with no file).
  `editor.ron` is read beside `build.ron` the first time a scene opens;
  the per-scene memory is the user's, in `.fanalor/editor-state.ron`
  beside `build.ron` (git-ignored — Godot's `.godot/editor/`, Unity's
  `UserSettings/`), written when the view is switched and when the scene
  is saved under a new path (`view3d/user_state.rs`: written to a
  `.tmp` and renamed over, scenes whose file is gone forgotten on read).
  A file that will not read is said and treated as empty — the user's
  moved aside to `editor-state.ron.bak` first, so the next write cannot
  destroy what may be mendable. **Prefab mode** parks the view and the
  3D camera with the scene and gives them back on the way out; the
  prefab opens in its own view by the same rule as a scene (remembered,
  3D content, `default_view`), its camera reset to the origin where its
  root is, as the 2D camera is. A toggle while editing the prefab is
  remembered under the prefab's own path, deliberately: it is a file
  opened like a scene, and its key cannot touch the scene's. The 2D
  camera is renamed `ViewportCamera2D` (`camera2d.rs`); the toolbar's
  "N 3D entities not shown" has its twin in the 3D view, which does not
  count 2D cameras (they frame the 2D world, they are not drawn in it). Play and the game view are untouched: the game view
  still shows the game's whole frame.
- **`ViewportCamera3D`** (`view3d/camera.rs`) stores a **pivot, a yaw, a
  pitch and a distance**; the eye is `pivot − forward · distance`. Orbit
  turns about the pivot (the distance cannot drift: it is stored once),
  pan slides the pivot by the pointer's travel at the pivot's depth (the
  eye with it), dolly scales the distance by 0.85 a notch, fly moves the
  pivot along the turned axes at the fly speed (×4 with Shift; the wheel
  scales the speed by 1.25 a notch while the right button is held), look
  turns about the eye and swings the pivot round. A look-at target would
  go singular straight down — numpad 7 — and an eye-and-target pair drifts
  under repeated orbits. Clamps where each number is set: distance
  0.05 m–50 km, fly speed 0.1–1000 m/s, pitch ±90° (exactly, so top and
  bottom are reachable), the pivot within 10⁷ m; a non-finite input
  changes nothing. Orthographic shows what the perspective view shows at
  the pivot (`size = distance · tan(fov/2)`), its eye 5 km behind the
  pivot with 10 km of depth, so what is between the eye and the pivot is
  not clipped. Perspective has a 0.05 m near plane and no far one
  (reversed Z, stage 135).
- **Bindings** (`view3d/navigate.rs`): right mouse + WASD/QE flies (Unity,
  Unreal), middle orbits, Shift + middle pans, the wheel dollies (Godot),
  Alt + left orbits (Unity), F frames, 1/3/7 look from the front, right
  and top, Ctrl for the opposite side, 5 toggles orthographic (Blender,
  Godot) — F, 5 and the digits as bare keys only (Ctrl allowed on the
  digits), so Ctrl+F or Shift+1 stay free. egui folds the numpad into the digit row (API table), so both
  rows work. `NavInput::read` scopes as the 2D camera does: drags from the
  view's own response, the wheel while the pointer is over it, the keys
  only while it is hovered *and* `egui_wants_keyboard_input` is false.
  The 2D tools (gizmo, marquee, paint, drop) are not reached in the 3D
  view; W/E/R are free for 147.
- **F frames** (`view3d/bounds.rs`) the selection's 3D entities and
  their descendants — every 3D entity with none selected — as the sphere
  round their world boxes (built-in meshes' shapes; a mesh file a 1 m
  cube, an empty a point framed as a 0.25 m sphere), at a distance where
  the sphere touches the narrower pair of edges: `r / sin(half angle)` in
  perspective, `r / tan` orthographic.
- **The axis widget** (`view3d/axis_widget.rs`) is egui over the picture,
  costing the renderer nothing: the six tips projected by the camera's
  right and up, drawn back to front, each a button giving its view.
- **Drawn through no entity.** The viewport asks every frame with
  `UiFrame::show_view_3d(EditorView3D)` — a placement, a `Projection3D`, a
  `Preview3D`, an `Overlay3D` — honoured the next frame as
  `show_game_frame` is; the core draws the 3D world through it into the
  viewport (`World3D::draw_view`, the same shot path as a camera's with
  `camera: None`: `lighting3d::gather_for` takes an optional camera, so an
  environment on a camera is not the view's) through the scene's active
  3D camera's curve and grade, so the view looks as the game will. The 2D
  world is not drawn in the 3D view (Godot's 3D editor shows 3D nodes
  only); the game view composites both.
- **The grid** (`render3d/grid.rs`, `grid3d.wgsl`) is per pixel, as
  Blender's and Godot's are: a square on y = 0 drawn in the main pass
  after the opaque and the sky and before the blended, depth-tested and
  not written; lines a pixel wide by `fwidth`, minor lines fading where
  they come closer than about three pixels and majors (every ten) where
  they do, near the horizon; the X axis red and Z blue, faded over the
  outer half. The lines are found from a major crossing near the centre
  (`Grid3D`'s uniform carries it beside the centre), so a fragment's
  coordinate is small and keeps its precision kilometres out. The editor sets its spacing
  — the snap step, doubled until the eye is at most 25 spacings up — its
  centre (under the eye; the pivot when orthographic) and its reach
  (60 heights, 40 spacings at least). "Show grid" in Edit hides it, as in
  2D — but unlike 2D's it does not wait for snapping to be on: the 2D
  grid is a snapping aid over a picture that has its own frame, while
  the 3D one is the ground the view stands on, without which a view of
  one mesh has no up, no scale and no horizon — Godot, Unity and Blender
  all draw theirs whatever snapping does.
- **The preview sun and sky** (`lighting3d/preview.rs`) are never an
  entity: `Gathered3D::with_preview` adds a sun (down at some 55°, energy
  1, every layer, casting the view's shadow with the default cascades) and
  the daylight gradient with a 0.3 ambient to what was gathered, so no
  save, snapshot, undo entry or bridge read sees them. `Preview3D::for_world`
  turns the sun off when the world holds any 3D light and the sky when it
  holds an `Environment3D` the view would draw — not one on a camera,
  which `gather_for` with no camera does not give the view either, so a
  scene whose only environment is its camera's keeps the preview sky
  rather than losing both (Godot's editor viewport likewise keeps its
  preview environment beside a `Camera3D.environment` and gives way only
  to a `WorldEnvironment`). Godot 4 disables its preview sun only for a
  `DirectionalLight3D`; a lone point light in a black world reads as
  broken, so any light counts here. The toolbar's ☀ and View ▸ Preview
  turn both off.
- **The cascade debug view** (140's **Not yet**): View ▸ Cascade debug
  view sets `Overlay3D::cascade_tint`, carried in `ShadowGpu`'s spare
  `params.z`, and the lit shader multiplies each surface by its cascade's
  colour — red, green, blue, yellow, nearest first — by the same split
  test `sun_shadow` uses. No uniform grows; nothing changes with it off.
- **Bridge**: `view_camera_3d { position, target, projection }` shows the
  3D view and places the camera (each kept when absent; an unknown
  projection refused), answering the camera; `status` says `view`;
  `screenshot` reads whatever the viewport drew, so the 3D view's after
  `view_camera_3d`. MCP: `editor_view_camera_3d`.
- **What the engines do**: Godot's `Node3DEditorViewport` keeps a cursor
  (pivot, x/y rotation, distance) and derives the eye, freelook on the
  right button, numpad views and orthographic on 5, a view gizmo, and a
  preview sun and environment that switch off with the scene's own; Unity's
  `SceneView` keeps a pivot, rotation and size, flies on the right button
  with WASD and the wheel as speed, frames with F and offers an axis gizmo
  that toggles orthographic; Blender keeps the same three numbers, emulates
  the numpad on request and draws its grid in a shader. Ours is their
  common shape — the pivot-turn-distance state, every engine's; Unity's
  fly chord because it is the one shared by Unity and Unreal; Godot's and
  Blender's orbit, pan and numpad, because the middle button is free in
  our 2D view too — and Blender's per-pixel grid, the only kind that stays
  a pixel wide in perspective.
- **Tests**: `view3d/camera/tests.rs` — orbit keeps the pivot and its
  distance to 1e-5 over four orbits up to 10⁴ points, pan moves pivot and
  eye together (1e-5) by 30 × 2h/600 along right, dolly ×0.85² and back,
  look keeps the eye (1e-4), fly the speed × 0.5 s, Shift's diagonal ×4,
  frame fits a 3 m sphere — every sampled point inside ±1 NDC, the narrow
  axis past 0.99 — at four aspects in both projections, non-finite input
  refused, clamps at both ends of distance and speed, the pitch within
  ±90°, the pivot within 10⁷ m after 10⁹-point pans, the six axis views'
  forward to 1e-6, look-at standing at the position (1e-4),
  orthographic's edge at NDC 1 as perspective's, the field of view kept
  within 1°–179°; `navigate.rs` — through `NavInput::read` on a real
  egui response: with a text field focused egui still reports W down and
  the view flies 0 m, with none W flies forward, with the pointer off the
  view neither W nor F reaches it, F and the digits only as bare keys
  (Ctrl turning the digits round), the wheel dollies or (flying) sets
  the speed;
  `grid.rs` — 0.5 m at 1 m up, 4 m at 100 m, a power of two higher, the
  centre under the eye or on the pivot; `bounds.rs`; `axis_widget.rs` —
  from the front Z is end-on and drawn last, X right and Y up by the
  radius; `dimension.rs` — remembered, then 3D content, then
  `default_view`, across sessions in a scratch project, a broken file
  empty and moved aside to `.bak`, a gone scene forgotten; `view3d.rs` —
  the preview off where the scene has a light; `lighting3d/preview.rs` —
  a camera's environment does not turn the sky off; `toolbar.rs` — the
  count of what the 3D view leaves out skips 2D cameras;
  `render3d/grid.rs` (the shader through naga and WebGL2's GLSL; broken
  numbers draw nothing; the origin a major crossing at or below the
  centre, the offset under one major cell at 10⁶ m); `headless_grid3d.rs` — the grid's lines on the ground plane
  where its spacing says, hidden behind a cube; and the cascade tint's
  first cascade red where it falls; `fanalor-editor/tests/view3d.rs` (Xvfb)
  — a scene with a 3D entity opens in 3D, `view_camera_3d` stands the eye
  within 1 mm of where it is asked, the screenshot is the cube (over
  1.5 % red), its top brighter than its sides by the preview sun, before
  the preview sky (over 140 a channel in the corner, which the flat
  background's 90 is not), and in
  orthographic once the cube has moved across the picture to a new
  target; Save As writes the cube and no light, environment or preview;
  a 2D prefab opens in 2D and Back gives the 3D view and its camera back,
  remembering nothing for the prefab.
- **Not yet**: picking, placing and the marquee in 3D (146, built); gizmos and
  snapping in 3D (147, built); the 2D world drawn in the 3D view (a `Camera2D`'s
  picture as a plane, or both layered); a camera speed shown on screen
  while it changes; an orbit about the point under the pointer (Blender's
  "orbit around selection" / "auto depth") — it needs 146's depth
  readback; smooth transitions between axis views; auto-perspective
  (Blender's switch to orthographic on an axis view and back on orbit);
  the grid is on y = 0 only, so in the front and right orthographic
  views it is seen edge-on, a line (a grid on the view's plane there,
  as Blender's, is to come); per-scene camera memory (the camera is the
  session's, the view is per scene); a camera's environment shown in
  the view while its camera is selected; mesh
  files' bounds for F (built: a model primitive's own box, from the mesh
  store, at the 0.5 integration); a
  "preview sun" direction the author can turn.

### The 3D view picks through an ID pass, read back a frame later, and boxes on the CPU (stage 146)

"The editor in 3D", its "Picking" bullet. It mirrors *The selection is
an ordered set, the last picked its primary* (a click selects one, Ctrl
toggles, Shift adds; a box takes in what lies wholly inside, Shift or
Ctrl at the release adds; outlines in the selection colour, the
primary brighter) and *The asset browser is a dock, and a drop is the
placement*.

- **The ID pass** (`render3d/pick/`): `SurfacePass::Id` is the third
  variant of the surface pipelines, so every material — standard or
  custom — picks through its own `surface()`: `vs_id` places the vertex
  as `vs_main` does and carries the instance's id from a third vertex
  buffer (location 15, the last of WebGL2's sixteen, leaving 12–14 to
  skinning); `fs_id` writes an opaque surface's id and depth wherever it
  covers, `fs_id_cutout` runs `surface()` and writes a masked surface
  only above its cutoff and a blended one only above an alpha of 0.05 —
  a click through a leaf's hole or a glass's clear part picks what is
  behind. Depth tested and written (reversed Z), one sample, culled as
  the main pass culls. The pick's target is **`Rgba32Uint`: the id in
  red, the fragment depth's bits in green**, blue and alpha unused —
  not `R32Uint` plus the depth attachment, because WebGL2 cannot copy a
  depth texture to a buffer and an `R32Float` colour target needs
  `EXT_color_buffer_float` there; and not `Rg32Uint`, because GLES 3.0
  and WebGL2 guarantee `glReadPixels` of an unsigned integer buffer only
  as `RGBA_INTEGER` / `UNSIGNED_INT`, and wgpu's GL backend reads
  `Rg32Uint` as `RG_INTEGER` (`wgpu-hal` gles/conv.rs), which a driver
  may refuse. The outline's mask, sampled and never read back, is
  `R8Uint`: the fragment output is `vec4<u32>` and a format with fewer
  channels keeps the first. The pipelines are banked by target format
  (`SurfaceBank::id(.., format)`, one bank each). The group-0 layout is
  the shadow frame's (the frame uniform alone).
- **The pick** (`PickPass3D`) draws the view's own draw list — the
  frame's `DrawList3D`, its instances, materials and `MeshDraw3D`s —
  into a **7 × 7 target** through the view's projection **cropped** to
  the pixels round the pointer (`PickWindow::crop`: x and y scaled by
  the view's size over 7 about the pointer's pixel, depth untouched), so
  the target never follows the view's size and a pick at 4K costs what
  it costs at 720p. It is drawn after the view's picture on the frame
  the layout asked for it, copied to a buffer, mapped without waiting,
  and answered when a later frame's poll finds it mapped — one in
  flight; asks while one flies wait their turn in order. A map that
  fails, or a poll that errors, gives the pick up as `PickLost`: the
  pass makes its readback anew (so the old map's callback touches
  nothing) and the core answers that ask as landing on nothing, along
  its ray. The answer is the drawn pixel nearest the pointer's — its
  own first, then the nearest within three pixels, ties to the nearer
  depth — so a thin or far thing is clickable; its id is the instance's
  place in the draw list plus one, its entity the list's
  `entities[id − 1]` (the draw list keeps each instance's entity beside
  it), refused when that entity is no longer alive (despawned between
  the pass and the readback; a slot reused since is a new generation);
  the depth unprojected through the view-projection the pass drew with
  gives the world point, and the pointer's ray — through the exact
  pointer, not its pixel's centre — rides along.
- **The flow** (`fanalor-core` `world3d/picking.rs`): the editor asks
  through `EditorView3D::picks` (`PickRequest3D`s: the pointer as a
  share of the view — a resize before the draw still picks under it —
  and a tag; a click and a drop may come in one frame), reads
  `UiFrame::take_picked_3d` (every `Picked3D` come back: tag, entity,
  point, ray) in later layouts, and remembers under each tag what the
  pick was for (`view3d/picking.rs`: a click and its keys, or a drop and
  what it places). The core queues every ask, draws them one at a time
  and answers each once — past 16 waiting, the oldest as nothing, said;
  the editor stops waiting for an older click when a newer one comes,
  but never for a drop: every drop lands. The queue and the flight are
  behind a `PickGpu` seam, tested with a fake GPU.
- **Icons first** (`view3d/icons.rs`): each 3D light, camera and sound
  source has a screen-space mark (☀, 💡, 📷, 🔊 in a disc, 11 points),
  drawn by egui over the picture at a constant size and tested before
  the ID pass — the nearest the eye on top — so a light inside a wall is
  still clicked (Unity's and Godot's gizmo icons). They cost the GPU
  nothing and are not in the ID pass.
- **The marquee** (`view3d/marquee.rs`) is a screen box drawn by egui;
  on release every 3D entity with a `SceneId` whose mesh box's eight
  corners (the mesh store's bounds, `UiFrame::mesh_bounds`; a mesh not
  read — a model's primitive not loaded — its stand-in's: the 1 m cube
  it is drawn as), placed in the world, all lie inside the box's **sub-frustum**
  (the view-projection cropped to the box, its planes by Gribb and
  Hartmann — `Frustum`), or with no mesh whose origin does, is taken,
  furthest first so the nearest is the primary. The 2D "wholly inside"
  rule, on the CPU: a box takes in what is inside it whether or not
  something in front hides it, as in 2D — Godot's `_select_region`
  likewise builds a frustum from the box and culls instances against it
  (where it takes what *touches*; ours keeps 2D's "wholly"). Alt + left
  stays the orbit.
- **The drop** (`view3d/drop.rs`): what a drop places is decided by the
  asset's kind (`Dropped3D`): a prefab (a scene file) spawns its copy
  with the root there (`spawn::prefab`, shared with the 2D drop, generic
  over the placement); a glTF model (`.glb`, `.gltf`) spawns an
  instance of it with its root there (`spawn::model`, 144's Instantiate,
  generic over the placement too) — a bare `MeshInstance3D` naming the
  file, as 146 first placed, would name no primitive once 143 reads
  models. Released
  over the view it asks a pick; its answer lands it on the surface point
  picked, else where the ray meets the ground plane y = 0 within 1 km,
  else at the pivot's distance along the ray — one undo entry, selected,
  refused outside editing (checked again when the answer comes). Other
  assets are said and refused: images, sounds and fonts place in the 2D
  view.
- **The outline** (`OutlinePass3D`): the selected entities and their 3D
  descendants — the primary's in the full selection colour, the rest at
  0.55 alpha, the 2D outline's colours — are drawn through the same ID
  pipelines into a mask the size of the view (ids 2 and 1) with a depth
  of its own, then a full-screen pass draws the selection colour on
  every pixel outside the mask within 2 pixels of it, over the view's
  graded picture. The colours are the editor's 2D selection constants,
  handed in (`Selection3D::empty`). Its own depth: a selected mesh behind another is
  outlined whole, as Unity and Godot outline it. The mask is let go
  after 120 frames with nothing selected. The lone selection is outlined
  too: the 3D view has no gizmo to show it until 147.
- **What the engines do**: Unity's scene view picks by rendering object
  IDs (`HandleUtility.PickGameObject`, a selection ID pass) and outlines
  from a selection mask; Godot 4 casts a ray against each node's
  `AABB` then its triangles on the CPU (`Node3DEditorViewport::_select_ray`)
  and box-selects through a frustum made from the box; Blender renders
  a select-ID buffer. Ours is Unity's and Blender's GPU ID pass for the
  click — the one answer that is right for skinned meshes (155),
  alpha-masked leaves and billboards (157) without a CPU copy of every
  vertex and every shader's `surface()`, which Godot's ray cannot see
  through — and Godot's screen-space icons and frustum box select.
- **Tests**: `headless_pick3d.rs` — the front of two overlapping cubes is
  picked, its point on the face within 1 cm, the back cube in the corner
  the front one misses, nothing in an empty window; a masked quad is
  picked on its opaque half and the cube behind through its cut half;
  the outline's pixels are all outside the selected cube and within its
  2 pixels, more than 40 of them, and everything else untouched; the
  rest of the selection edged in its own colour round a cube hidden in
  part behind an unselected one, the edge drawn over the one in front;
  `pick/window.rs` — the crop puts the window's texels on the target's
  (1e-4, through a perspective divide), the nearest drawn texel wins and
  off-view ones never, depth unprojects to the point drawn (1 mm) in
  both projections; `pick_pass.rs` — texels read out of padded rows;
  `pick.rs` — the pick's format is four 32-bit unsigned channels, what
  GLES's `RGBA_INTEGER` / `UNSIGNED_INT` readback guarantees, the mask
  renders and samples, location 15 under its 16 attributes; `outline.rs` — the
  edge shader validates and writes as WebGL2's GLSL, widths whole
  pixels within 1–8; `world3d/picking/answer.rs` — a despawn between the
  pass and the readback is ignored (and a reused slot), the ray from the
  near plane through the exact pointer; `world3d/picking/tests.rs` (a
  fake GPU) — a pick asked while one flies is drawn once it is back, in
  order; a lost readback frees the flight and answers nothing along the
  ray; one off the view is answered and the next drawn; past the bound
  the oldest is answered; `view3d/marquee.rs` — the sub-frustum holds what projects
  inside the box only (1e-4 at its edge), a box takes what lies wholly
  inside furthest first and not a mesh it cuts, in an orthographic view
  by screen place whatever the depth; `view3d/bounds.rs` — a mesh's
  read bounds win over its stand-in's; `view3d/icons.rs` — icons where
  they project (1e-3 points), none behind the eye or for an entity that
  is not the scene's, the nearest on top, ordered by distance in an
  orthographic view too; `view3d/drop.rs` — a drop lands within 1 cm of
  a surface point from the f32 depth the ID pass stores, up to 70 m out,
  else the ground or ahead; the kind decides what is placed;
  `view3d/picking.rs` — only the latest
  click is answered, once, and a click never replaces a drop;
  `meshes.rs` — a built-in's bounds by path, a stored primitive's, none
  for a file not stored; `view3d.rs` — the outline holds the
  primary and the rest with what hangs under them, not a 2D entity;
  `draw3d/tests.rs` — each instance's entity beside it.
- **Not yet**: ~~mesh files' real bounds~~ (built: `Meshes::bounds_of`
  answers a stored model primitive's box, at the 0.5 integration);
  ~~dropping a glTF model as a whole~~ (built: `Dropped3D::Model`, at
  the 0.5 integration); the ID pipelines are banked
  per target format, so a material both picked and outlined compiles
  two; the skinned and billboard cases of the ID pass (155,
  157); a bridge command to click or box-select in the 3D view (the
  hierarchy and `select` cover a tool's needs); an orbit about the
  point under the pointer (145's Not yet, now possible with the pick's
  depth); a click-cycle through what overlaps under the pointer
  (Blender's repeated click, Unity's Alt-click); a drop preview showing
  where the prefab will land while dragging (a pick per hovered frame);
  the WebGL2 readback through a browser — the editor is native only, so
  the format and the shaders are checked against WebGL2's rules but no
  web harness runs a pick.

### The 3D gizmo is the 2D one's screen-space handles, laid out in points and dragged in world space (stage 147)

"The editor in 3D", its "Gizmos" bullet, and the inset of its last
bullet. It carries *the gizmo is hit-tested in screen space* (2D) into
3D: one `Gizmo` still serves the three tools; the 3D half lives in
`gizmo/*3d.rs` beside the 2D half, and the view calls `update_3d` /
`draw_3d` as the 2D view calls `update` / `draw`.

**What the others do.** Unity: arrows, plane squares on the quadrant
facing the camera, rings with a view ring and a free trackball, a
uniform-scale centre cube; a constant screen size; an axis seen end-on
fades out; Pivot/Center and Local/Global toolbar toggles; Ctrl inverts
the snap setting; a multi-selection moves as a group about the pivot.
Godot: the same set (it draws the far half of a ring too), "local space"
on a toggle, and the centre as the mean of the selection's origins.
Blender: modal G/R/S with typed axes, constraint by plane, and a
trackball rotate; its gizmos are an add-on to the modal tools. We take
Unity's layout and toggles (they fit the 2D gizmo already built), Godot's
mean-of-origins centre (no bounds needed), Blender's trackball maths
(turn about `delta × forward` by the drag's length over the ring's
radius). Blender's modal keys are not built: the 2D editor has none to
share them with.

- **Laid out in points, then projected** (`layout3d.rs`). Every size is
  the 2D gizmo's (`AXIS_LENGTH`, `RING_RADIUS`, `GRAB_MARGIN` …), turned
  into metres at the gizmo's depth by `Screen3D::metres_per_point`
  (perspective: `2·depth / (P[1][1]·height)`; orthographic: the view's
  height over the window's), and projected back: the layout is the same
  pixel size at 0.5 m and 500 m. The hit test runs on the projected
  points with the 2D grab margin, nearest handle first, so a click
  grabs what is drawn under it.
- **End-on fades and refuses.** An arm's projected length as a share of
  its full length fades it from 0.35 to 0.15 and makes it grabbable only
  from 0.25 (its tip would sit on the centre). A plane square fades by
  how face-on its plane is (`|n·toward_eye|`: whole from 0.3, grabbable
  from 0.2, gone under 0.1) and sits on the quadrant facing the camera,
  as Unity's do. A ring's far half (behind the centre, seen from the
  eye) is drawn faint and never grabbed: Godot draws it, Unity hides it;
  faint is both.
- **The move tool**: three arms, three plane squares, a screen-plane
  centre. **Rotate**: three rings (64 segments), a view ring at 1.25×
  the radius, and the inside a free trackball. **Scale**: three arms
  with square tips, a uniform centre.
- **Dragged in world space** (`drag3d.rs`, `constraint3d.rs`). A grab
  keeps the press's ray, the gizmo frame (origin, rotation) and the
  start transforms; each frame the pointer's ray meets the handle's
  constraint — a line, a plane (the ray's hit), the view plane — and
  the change is measured from the grab point. A line is met on the
  plane holding it that most faces the view, then brought onto it
  (Godot's and Unity's): the nearest point of the arm and the ray leaps
  behind the camera once the ray passes the arm's vanishing point,
  where the plane is met behind the eye — no point, and the last holds. A rotation is the angle between grab and current about the
  ring's axis, accumulated through `wrap` as the 2D rotate does, so a
  drag past 180° keeps turning; a ring seen edge-on (`|ray·axis| < 0.2`,
  where the plane hit runs off to infinity) falls back to the pointer's
  travel along the ring's tangent over its radius. A scale is the ratio
  of distances along the arm; the uniform centre is
  `1 + (Δ·right + Δ·up) / AXIS_LENGTH` in points (Unity's).
- **A `Change3D` applied about the gizmo origin to every entity it
  carries** (`change3d.rs`, `held3d.rs`): the selection's tops — a child
  of a selected parent is carried by its parent, and so is a primary
  under a selected parent: it places the gizmo and is not moved twice —
  each from its start transforms. **Written in the parent's space**
  (`Change3D::local`): a move adds the delta through the parent's
  inverse to the local translation; a turn swings the translation the
  same way and turns the local rotation by `parent⁻¹ · turn · parent`;
  only a stretch goes through the world matrix. A world transform
  round-tripped through an unevenly scaled parent comes back sheared,
  and `Transform3D::from_matrix` throws the shear away as a new
  rotation and scale — a zero move under a (1, 3, 1) parent rescaled
  the child. Unity and Godot write local values the same way. The
  primary despawned (or its write refused) mid-drag ends the drag; a
  carried non-primary despawned is skipped. One `history.claim` per
  drag: one undo entry for N entities. **Escape** writes every carried
  entity's start transform back and claims nothing that frame, so the
  history sees no change; the other ends of a drag — the view switched
  to 2D, prefab mode, the world replaced — keep what was done, as a
  release does (restoring into a world that may not be the one dragged
  in is worse). The release frame's pointer is written before the drag
  ends. Play mode drags as the 2D view does (the play world, no undo).
- **Local/Global, Pivot/Centre** (`handle3d.rs`; toolbar). Move and
  rotate follow the switch: global axes, or the primary's rotation.
  Scale is always along the primary's own axes (a world-axis scale of a
  rotated entity is a shear a `Transform3D` cannot hold — Unity and
  Godot both do this). Pivot puts the gizmo on the primary's origin,
  Centre at the mean of the carried origins.
- **Snapping through `snap.rs`**, Ctrl flipping it, as in 2D
  (`Snap::increment`: the grid step, the angle in radians, the scale
  step). A global move lands on the absolute grid on the axes it moves
  (the others are left alone, off grid or not); the centre's move then
  drops what the grid put into or out of the screen, so it stays on the
  view plane (exactly on the grid on the axes across a view along one);
  a local move goes in whole steps along the local axes, there being no
  local grid. A turn snaps the turned angle; a scale snaps the
  primary's own (local) scale, what the inspector shows, and never
  reaches zero; the uniform centre never scales through zero to a
  mirror.
- **The Euler hint is shared** with the inspector (`euler_hint.rs`):
  each frame of a turn replaces the drag's own last hint (so the angles
  typed before it survive the hint list's eight places for an undo) by
  `nearest_degrees`, the YXZ spelling — of the two, `(x, y, z)` and `(180−x, y+180, z+180)`,
  each angle shifted by whole turns — closest to the hint before, so a
  ring dragged 400° reads 400° in the inspector, not 40°.
- **Overlays** for the selected (`view3d/overlays.rs`, `lines3d.rs`):
  a camera's frustum (to 25 m, the up triangle on top), a point light's
  and an audio source's range as three great circles, a spot's outer and
  faint inner cones, a sun's five parallel arrows. Lines are clipped at
  the projection's near plane in clip space before the divide (`z ≤ w`
  under reversed Z, so orthographic, whose `w` is 1, too), so a frustum
  the camera stands in does not shoot across the view. Drawn with the egui
  painter, as the gizmo is: no depth test, the 2D overlay's rule.
- **The camera inset** (`fanalor-core` `world3d/inset.rs`,
  `view3d/inset.rs`): the view asks, through `EditorView3D::inset`, for
  the selected `Camera3D`'s picture at a quarter of the view; core draws
  that camera's shot — as the game would — into a `RenderTarget` it
  registers with egui, resizes when asked, and frees the first frame it
  is not asked for. The view draws it bottom right, only while it names
  the camera asked for (a picture of the last camera is not shown under
  the new one's name).
- **The bridge `drag` in 3D**: `from` and `to` take three numbers for a
  3D entity, `axis` names the handle (`x`/`y`/`z`, `xy`/`yz`/`xz`,
  `view`) and `space` the switch; the points are laid onto the handle's
  line or plane and go through the same `Drag3D` and snapping as the
  pointer; a turn goes the shorter way from `from` to `to` (under half a
  turn a call), and a point of another length is refused by name.
  `camera_inset` answers the inset's picture as PNG.
- **Inspector multi-edit** of 3D components (stage 125's mixed state):
  `Transform3D`'s rows, the lights' colour, energy, range and cone
  angles show "—" when the selection differs (a colour swatch a dash
  across it), and a drag of one sets that field on all.
- **Tests**: `layout3d.rs` (the arms and rings at 0.5 m and 500 m the
  same size ±1 px; an arm and a plane end-on fade and are not grabbed;
  a face-on ring's radius; each handle grabs where drawn; a ring's far
  half is not grabbed; nothing behind the eye); `drag3d/tests.rs` (a
  move along an arm and a plane lands where the ray maths says, 1e-4; a
  ring about the local vs the global axis; a 270° drag; an edge-on ring;
  the view ring; the trackball; axis and uniform scale; snapping of each
  tool, Ctrl's flip); `held3d.rs` (a group move with a parented child
  written through its local values; a turn about the centre; a despawn
  mid-drag ends it; `tests/parents.rs`: a move and a turn under a
  (1, 3, 1) parent keep the child's scale, a turn under a turned parent
  is about the world axis, a primary under a selected parent moves once,
  20 frames of turn leave a typed 180° for the undo, a restore; and
  `tests/undo.rs`: a two-entity drag is one history entry an undo takes
  back, an escaped drag none); `constraint3d.rs` (a ray past the
  vanishing point meets nothing); `update3d/tests.rs` (driven by egui
  events: a despawn mid-drag ends the drag, Escape puts it back, the
  release frame's pointer is written); `euler_hint.rs`;
  `view3d/overlays.rs`, `lines3d.rs` (orthographic near-plane cut),
  `inset.rs`; `bridge/drag3d.rs`; `multi_edit/tests/three_d.rs`; the
  ignored `tests/gizmo3d.rs` (a bridge drag along an arm and a plane,
  snapped, one undo each; a selected camera's inset shows the cube, a
  quarter of the view, and is let go on deselection).
- **Not yet**: the bridge's `drag` drags the entity it names alone, not
  the selection; uniform scale in the view is additive (Unity's), not a
  ratio of distances (Godot's); Centre is the mean of the origins, not
  the selection's bounds' centre; Local rotate of a multi-selection turns
  all about the primary's axis, not each about its own; no MCP tool for
  `drag` or `camera_inset` (the MCP server's editor tools file is at its
  size limit — split first); Blender's modal G/R/S keys and typed
  values; a surface material's live lit preview in the inspector (the
  last bullet's second half); vertex or surface snapping (Unity's V,
  Godot's snap to floor); the gizmo occluded by nothing (drawn over
  everything, as the 2D one is); the 2D gizmo still writes a parented
  entity through its world transform, so under an unevenly scaled 2D
  parent a turn can shear into a new scale (the 3D fix, ported, is a
  change to `follow.rs` and the primary's write); an Escape restores in
  the 2D view too, but switching views or prefab mode mid-drag keeps the
  drag's values in both.

### 3D bodies step through parry's manifolds and our TGS Soft (stage 148)

The first part of "Physics: `parry3d` geometry, our dynamics": bodies,
colliders, the step and the solver, behind the benchmark gate that entry
set. Contacts are found by parry; everything that is engine — what a body
is, which pairs are looked at, how impulses are found and remembered — is
`fanalor-physics3d`'s.

- **The rename first** (`refactor(physics2d): rename from
  fanalor-physics`, move-only): the crate, its path and its dimensioned
  types (`PhysicsWorld2D`, `CollisionEvent2D`, `Contact2D`, `RayHit2D`,
  `ShapeHit2D`, `PoseHistory2D`, `Rewound2D`, `Slide2D`). The old names
  are `#[deprecated]` aliases in `fanalor_physics2d` and `fanalor_core`
  for 0.5, as stage 132's were.
- **The components** (`fanalor-scene`): `RigidBody3D` — `body_type`
  (2D's `BodyType`), `mass: BodyMass3D` (`Total` kilograms, the default
  1, or `Density` kg/m³ over the collider's volume), velocities, gravity
  scale, damping, `lock_translation`/`lock_rotation` per world axis;
  every field but the type has a serde default. `Collider3D` — `shape`
  (`Sphere`, `Box`, `Capsule` and `Cylinder` along Y, `ConvexHull` of
  points, `Mesh` of a `MeshPath`) and an `offset` in the entity's space.
  `Collider3D::problem` refuses a mesh on a dynamic body (a triangle soup
  has no inside to weigh or to push out of — Unity's and Godot's rule);
  the inspector shows it under the shape and the step warns once and
  leaves the collider out. `PhysicsMaterial` is the 2D one, unchanged.
  Both are registered with templates; the file format stays at version 2,
  new components needing none.
- **Parenting** (`hierarchy::can_parent`): a body may now have children,
  in both dimensions, as long as they take no part in physics — they
  follow it through the hierarchy, and the solver never reads them. A
  body or a collider (2D or 3D) is still refused as a child:
  `takes_part_in_physics` knows all four components. Colliders on a
  body's descendants (compounds) and static colliders under a level root
  are 149: until then a collider is a root, so its transform is its world
  pose.
- **Shapes** (`shape.rs`, `colliders.rs`): built from `Collider3D` and the
  transform's scale (absolute: a mirror does not turn a box inside out),
  cached per entity until either changes. A capsule shorter than its
  caps is a ball; a hull of fewer than four points or of no volume is
  refused (`ShapeError::FlatHull`), as are non-finite and sub-0.1 mm
  sizes. A mesh collider reads a built-in mesh's triangles from
  `Meshes`; a file mesh is refused, said once — glTF is read since 143,
  but a model primitive's triangles are not taken as a collider yet. Meshes are built with `FIX_INTERNAL_EDGES`, which is
  what keeps a hull sliding across two triangles' shared edge from
  catching on it.
- **The step** (`step.rs`), from `PhysicsWorld3D::step_once`: place every
  collider (world pose, bounds grown by `speculative_distance`) → sweep
  and prune → parry's manifolds → gather the bodies → prepare → four
  sub-steps → restitution → store the impulses → write the world once.
  The broad phase sweeps along the axis the bounds' centres spread most
  along this step, reading a compact sorted copy of the bounds; a pair
  needs a dynamic side. The narrow phase keeps each pair's manifolds and
  parry's workspace for as long as the bounds overlap, in the sweep's
  order, so this step's pairs meet last step's in one merge. A manifold
  of more than four points is cut to four (deepest, farthest from it,
  then the two that span most area), the reduction Box2D and Bullet use.
- **Gather and the inertia tensor** (`body.rs`, `mass.rs`): mass and
  inertia come from parry's mass properties of the scaled shape —
  scaled to a total mass or taken from a density — and the inverse
  tensor is put in world space once, from the step's starting pose
  (`R I⁻¹ Rᵀ`, locked axes removed). The sub-steps share it: the turn
  within one 60 Hz step is small, and Box2D's 2D scalar inertia makes the
  same assumption for free. The solver moves the centre of mass; the
  entity's origin follows.
- **The solver** (`constraint.rs`, `solve.rs`): 2D's TGS Soft with
  vectors for scalars. A contact's normal points from `a` to `b`; each
  point carries its anchors, the separation with the anchors' part taken
  out, and per direction (normal, two tangents) the spin a unit impulse
  gives each body, `I⁻¹ (r × axis)`, worked out at prepare, so the solve
  never touches a tensor (Rapier keeps the same products). Friction is
  two tangents clamped *together* to a disc of `μ·λn` — a body sliding
  diagonally is not given √2 the grip — and the friction impulse is
  remembered as a world vector, so a normal that wobbles between steps
  projects it onto the new tangents instead of dropping it. Restitution
  is 2D's: after the sub-steps, at points that closed faster than
  `restitution_threshold` and touched.
- **The loop is Box2D v3's**: every sub-step integrates velocities, warm
  starts, solves with the soft bias, integrates positions, then relaxes
  without the bias. 2D does both once per step for its contacts. In 3D
  that was measured wrong: with the impulse carried across a whole step,
  the soft spring's `impulse_scale` leaks four sub-steps' worth, and a
  ten-box stack sank a centimetre per contact (11.6 cm of drift at the
  top); per sub-step it held to 3.8 cm before the two changes below.
- **Warm starting by feature, then by place** (`cache.rs`): a point is
  keyed by its pair and `[subshape1, subshape2, fid1, fid2]` — parry's
  feature ids — as "Warm starting, and the pair is what persists" plans.
  Two equal faces resting on each other clip to corners of *both* boxes a
  hair apart, and which of each coincident pair parry keeps flips with
  rounding: same place, new ids, and every flip was a cold start — a kick
  the stack swayed under. So a point whose id is new takes the impulse of
  last step's point of the same pair nearest it within 2 cm
  (`MATCH_DISTANCE`) — the matching Bullet and PhysX do by position, kept
  behind the feature match. One old point goes to one new point at most
  — the one with its id, else the nearest — so two new points never carry
  one impulse twice. The cache is by pair, points side by side: a short
  scan finds an id, and a pile costs a map entry per pair.
- **`contact_damping_ratio` is 2, not 2D's 10** — the one default the
  dimensions do not share (`SolverParams` keeps 2D's names and every
  other default). At 10 the bias is slow (9 m/s per metre of overlap at
  30 Hz), and a 3D stack rocks about its boxes' edges, a mode a 2D stack
  does not have; the ten-box stack's top drifted, at ζ = 10, 5, 2 and 1:
  0.92, 0.27, 0.020 and 0.11 cm (8 sub-steps at ζ = 10: 0.51 cm). Box2D's
  own joint damping ratio is 2.
- **Threads** (`fanalor-jobs`): the sweep, the narrow phase and prepare
  are spread over a pool once a step has 256 colliders or pairs
  (`PARALLEL_COLLIDERS`, `PARALLEL_PAIRS`, `PARALLEL_CONTACTS`). In the
  engine it is the 3D draw list's pool, handed in through
  `PhysicsWorld3D::step_on` (core's `physics_inputs`): one pool for the
  frame, not one per world. A world stepped alone (`step_once`, tests,
  tools) makes its own the first time, at most `OWN_WORKERS` (3) workers
  and never every core, and keeps it for the scene. Each writes only its own slots and
  the results are joined in order, so one thread and twelve give the
  same contacts and constraints (`tests/parallel.rs`). The sub-steps stay
  on one thread: a pile is one island, and splitting it needs graph
  colouring. On the web the pool has no workers and runs it all in place.
- **Core** (`simulation.rs`): 2D steps, then 3D, in the same fixed tick,
  with `App::gravity_3d` (−9.81 m/s² along Y). The 3D world steps only
  while some entity has a `RigidBody3D` — colliders alone cannot move.
  **2D still steps every tick**, as it did: its world owns the fixed
  clock both use, and its step reports the `Touch::Ended` of the last
  body to go, which skipping would lose.
  A scene load and stopping play reset the 3D world with the 2D one.
  `PhysicsWorld3D::steps()` counts the steps taken since the last reset
  (`Headless::physics_3d` reads it), so a test can tell "not stepped" from
  "stepped and nothing moved".
- **What is refused, and said once** (`usable.rs`): the collider pass and
  the body pass read `Transform3D` as the world pose, so both leave out —
  warning once per entity and reason, never writing it back — an entity
  with no `Transform3D`, one with a `Parent` (given one at run time; the
  editor already refuses it), a translation or scale that is not finite,
  and a rotation that is not finite or has no length. A rotation merely
  off unit length is simulated and written back normalised. A body whose
  velocity or spin is not finite starts from rest, said once: a NaN read
  would be a NaN written back, and from then on every body it touches
  (`tests/refused.rs` drops one on a stack).
- **The gate**, 60 Hz, default `SolverParams`, release. CI's
  `physics3d-gate` job runs it on `ubuntu-latest` (`cargo test --release
  -p fanalor-physics3d --test gate -- --include-ignored --nocapture`,
  which prints the median and the drift). **The CI runner's number is
  pending** — the first push of this branch gives it, and keep-vs-rapier3d
  is decided on it. Measured so far on the development machine (Windows,
  Ryzen 5 5600X, 6 cores / 12 threads):
  - ten-box stack (1 m boxes, each off the axis by under half a
    millimetre, 10 s): the top drifted at most **0.120 cm and 0.010°**
    from where it settled, the worst over every step rather than the last
    sample (gate 1 cm, 1°) — `tests/gate.rs`, run in every `cargo test`.
  - 1000-body pile (a 10 × 10 × 10 lattice of boxes and every fourth a
    ball, falling and settling for 10 s; ~1 760 contacts, ~5 000 points):
    **3.49–3.57 ms median per step** (gate 4 ms) — `tests/gate.rs`, ignored
    unless `--release -- --ignored`. Measured with the machine otherwise
    quiet (CPU load under 20 %); with other builds holding it at 100 %
    the same binary gives 4.4–4.5 ms — the threaded phases have no idle
    cores, and the solve shares its core with an SMT twin. With the
    world's own pool capped at three workers: **3.57 ms median** (worst
    step 4.24 ms, 1 815 contacts) at low load, 3.68 ms at about half load.
  - Getting there, from 9.9 ms: reusing the constraint storage (a fresh
    megabyte a step was most of the solve), the per-direction products
    above in 16-byte vectors, a pair cache instead of a point map, the
    narrow phase's merge instead of a rebuilt map, the compact sweep,
    then the threads.
  - `cargo xtask bench`: `physics3d/stack/10` 29.9 µs a step;
    `physics3d/pile/1k-bodies` 3.55 ms a step — the pile is settled for
    four simulated seconds before the clock starts, so neither the free
    fall nor the pool's spawn is timed: the gate's resting pile.
- **Web**: `cargo xtask dist --web` builds it; the player's wasm grew from 18.8 MB
  to 19.9 MB (5.56 to 5.91 MB gzipped; `docs/WEB.md`), parry included.
- **What the engines do**: Box2D v3 — the soft step, the loop, the
  relax and restitution passes, the speculative distance; Rapier — the
  same parry, feature-id warm starting and the precomputed `I⁻¹(r×n)`,
  but its own world of bodies we decided against; Avian — parry under
  in-house dynamics, the shape chosen; Bullet and PhysX — matching
  contacts by position, kept here as the fallback; Jolt (Godot 4.6's
  default) — friction at the manifold's centre, not adopted: per point is
  2D's and what the slope test pins.
- **Not yet**: sleeping, collision layers, sensors and contact events
  (149); compound colliders on a body's children and static colliders
  under a level root (149); mesh colliders from files (glTF is read since 143: what is left is
  taking a model primitive's triangles from `Meshes`, rebuilt when the
  model loads or is re-imported); ray and shape
  queries, continuous collision, the character body (152); joints
  (153); rewind for lag compensation; gyroscopic torque (a long thin body
  spinning about an unstable axis does not tumble); rolling resistance
  (a ball on a flat floor rolls until friction elsewhere stops it); the
  debug overlay of 3D shapes and contacts; a parallel solve (graph
  colouring). 2D has the gap 3D closed above: a 2D body with a NaN
  velocity is simulated as it is, and spreads it to what it touches.

### Particles look things up over their life, and the GPU reads the same answers from a table

Stage 99. A `ParticleEmitter` gained, all `#[serde(default)]` and unwritten
at their defaults, so every scene written before still loads as it was:

- **`shape: EmitShape`** — `Point` (the old behaviour), `Circle`, `Ring`,
  `Box`, `Edge` (a line on the emitter's x) and `Outline`, the entity's own
  `Collider` as it sits at the origin (read each advance, 32 segments a
  turn; the origin when there is none). Uniform by area (`r = √lerp(r₀²,
  r₁², u)`) and by perimeter length. Unity's Shape module and Godot's
  emission shapes; the direction and spread still say which way.
- **`size_curve`, `speed_curve`, `alpha_curve: Option<Curve>`** — multipliers
  over a life (`t` = age / lifetime). The size curve multiplies the old
  start/end blend; the speed curve scales the *distance covered* each step
  (`p += v · speed(t) · dt`), not the stored velocity, so acceleration and
  collisions are untouched; alpha multiplies the colour's.
- **`gradient: Option<Gradient>`** — replaces `color_start..color_end` when it
  has a stop.
- **`rotation`, `angular_velocity`** — ranges picked per newborn; the quad
  turns about its centre.
- **`flipbook: Option<Flipbook>`** — an atlas (stage 25's `*.atlas.ron`, read
  through `Atlas::frame` / `Frame::uv` only), an optional list of frame
  indices (empty = all, in order; out of range left out; at most 64), and
  `FlipbookTiming::OverLife { cycles }` or `PerSecond { fps }` — Unity's
  Texture Sheet Animation. The emitter's `texture` stays the sheet, as a
  sprite's does. Resolved with the sprites' atlases (`resolve_world_atlases`,
  `resolve_entity`).

`Curve` (`fanalor_scene::curve`) and `Gradient` (`fanalor_scene::gradient`)
are general: keys at `t ∈ 0..=1`, read in order, broken ones skipped, flat
past the ends; a curve's key carries the clip's `Ease` for the segment that
leaves it (stage 66's vocabulary, so a curve and a clip read alike); an
empty curve is `1`, an empty gradient "none". A line's width curve
(stage 101) is the same type.

**One look, two readers.** `particles::look` is the single answer —
`size_at`, `speed_at`, `color_at` — that the CPU's quads use exactly and
that `look::tables` samples into `fanalor_render::ParticleTables`: four rows
of 64 RGBA32F texels (colour; size, speed, alpha; flipbook UV rects; the
outline's corners with the fraction of the perimeter before each), one
small texture per GPU ring, written only when it changes
(`GpuParticles::set_tables`). The compute shader reads the speed row and
the outline; the vertex shader the rest, blending the two nearest samples
(`textureLoad`, so an unfilterable float texture needs no feature). This is
how Godot's `GPUParticles2D` bakes its curves (`CurveTexture`,
`GradientTexture1D`); Unity's VFX Graph does the same with baked curves.
Evaluating keys in WGSL would mean a storage buffer of keys and a loop per
vertex for no visible gain. `ParticleLook` lost its size and colours —
they live in the table — and gained the flipbook timing; the 32-byte GPU
particle's padding became its rotation and spin.

Shapes and spin are drawn from the CPU's xorshift on one side and the PCG
hash on the other, so the two place newborns differently but alike;
everything else is deterministic and the same formula on both sides
(`EmitShape::offset` ↔ `spawn_offset`, `shape::on_outline` ↔ `on_outline`,
`FlipbookTiming::index` ↔ `frame_of`). The culling reach grew by the
shape's extent, the speed curve's peak and the size curve's peak (×√2 for a
turned square).

`Headless::screenshot` now dispatches the GPU emitters' owed steps before
drawing, as the window's draw does — a headless shot of a GPU emitter showed
its particles where they were born.

Pinned by `fanalor-core/tests/particles_cpu_gpu.rs` — each feature
screenshotted with the emitter on the CPU and on the GPU (lavapipe in CI):
size curve, speed curve, alpha curve with a gradient, rotation with spin and
flipbook frames (both timings) match pixel for pixel within an edge and
measure what they should; each shape covers the same box about as densely
and nothing outside itself. Unit tests: `curve`, `gradient`,
`particles::{shape, flipbook, look, format_tests}` (a stage-51 emitter
loads as the default; every new field round-trips; a plain one writes
none), `fanalor-render` `particles::{tables, uniforms}`.

Not done: sub-emitters, sorting by age, a curve per axis (non-square
particles), random-between-two-curves, and a flipbook's random start frame.

### The selected emitter previews while authoring, and its curves are edited as graphs

Stage 100. The inspector's particle section (`panels/inspector/particles.rs`
and one file per part under `particles/`) is laid out in the order an effect
is built — a preset, then rate and motion, the emission shape, the look over
a life (texture, size, size and speed curves, colours or a gradient, alpha
curve, rotation and spin), the flipbook, then simulation, collisions and
sorting.

- **Curve widget** (`curve_edit.rs`): the curve drawn over `0..=1` against
  a value axis from `0` to the caller's top (2 for size and speed, 1 for
  alpha) raised to the highest key and held for a drag, so the graph does
  not rescale under the pointer. Drag a key, double-click to add, right-click
  to remove; the selected key's `t`, value and ease underneath. A dragged key
  keeps its place in the list (sampling reads keys in `t` order, so nothing
  needs sorting under the pointer). Turning a curve on starts it at a flat
  `1` — nothing jumps.
- **Gradient widget** (`gradient_edit.rs`): the same gestures along a bar
  painted as a colour-per-vertex mesh; a stop added takes the colour already
  there; the selected stop's place and colour picker underneath (an open
  picker holds one entry, as the colour fields already did).
- **Undo**: every widget reports a label while it is being changed, and the
  history's claim rule (stage 21) makes one held drag, or one open picker,
  one entry.
- **Live preview** (`particle_preview.rs`): while editing (not playing or
  paused), the primary selection's emitter advances by egui's `stable_dt`
  through `particles::advance_where` — `advance` for a chosen set, here one
  entity, on the GPU when the renderer can (`UiFrame::gpu_particles`) —
  after the history's after side, so only live particles change, which no
  record holds: a preview is never an edit. Moving the selection off it, or
  entering play, restarts it, so nothing is left frozen in the air; a
  finished one-shot is kept, not despawned. Unity previews only the selected
  system in the Scene view for the same reason: a level of fountains does
  not all run while one is tuned.
- **Restart / Burst *n*** act on live particles only (`ParticleEmitter::
  restart`, `burst`), so they are not edits either. **Presets**
  (`particles::presets::Preset` — smoke, sparks, rain, data a game can use
  too) replace the motion and look and keep the texture, sorting, light
  layers, simulation, collision, one-shot flag and flipbook: one entry.
- The emitter's texture is now a path field (it had none in the inspector),
  and the flipbook an atlas path field, a frame list typed as `0 1 2 5`
  (refused, and reverted, if a word is not an index) and its timing.

Pinned by the bridge test (`fanalor-editor/tests/bridge.rs`, under Xvfb in
CI's bridge step): an emitter selected but not playing fills the viewport's
screenshot with particles; its size curve set through the bridge more than
triples the covered pixels in the next screenshot; the status shows one
undo entry, one undo empties the history and brings the curve back, and the
preview draws small again. Unit tests: `particle_preview` (only the
selection plays, a deselected one is cleared, a finished one-shot kept),
`curve_edit` (the axis grows to the highest key), `flipbook_edit` (the frame
list's parsing), `particles::presets` (a preset keeps where it draws).

### Lines, polygons and trails are triangles in the sprite batch, widened and cut on the CPU

Stage 101. Three components, each turned into a `batch::TriangleMesh` every
frame and appended by `SpriteBatch::push_triangles` — the quad path's runs,
culling and painter's order for geometry that is not a quad — so they are
lit (light layers, the light map), sorted (`sort_order`, sorting layer) and
batched like sprites, with no pipeline of their own.

- **`Line2D`** (Godot's `Line2D`, Unity's `LineRenderer`): points in the
  entity's space, `closed`, `width` × an optional `width_curve` along its
  length (the stage-99 `Curve`), colour, `joint` (`Miter` with a
  `miter_limit` in half-widths, default 2 as Godot's sharp limit; `Bevel`;
  `Round`), `begin_cap` / `end_cap` (`Butt`, `Square`, `Round`), a texture
  `Stretch`ed once or `Tile`d every width. `line2d::stroke` widens it: one
  quad strip per segment, cut where the width curve is sampled (32 pieces a
  line) and where a tile ends; the outer side of each corner gets the
  joint; caps at an open line's ends. **Tiling is cut on the CPU**, each
  tile its own `u` 0..1, because the sprites' sampler clamps — a repeating
  sampler would be a second texture bind group for every texture, and would
  not work for a frame of an atlas. The inner side of a corner overlaps
  (a translucent line is denser there), as Godot's simple mode does; an
  exact inner join is the miter's mirror and can come when it shows.
- **`Polygon2D`**: an outline in the entity's space, either way round,
  concave allowed, filled by `triangulate::triangulate` — ear clipping
  (Eberly), repeats and collinear corners dropped first, O(n²) for authored
  sizes; a self-crossing outline has no ears left at some point, and the
  rest is fanned and warned about rather than dropped. A texture is
  stretched over the outline's bounds (the same clamped sampler; Godot's
  repeat would need the second bind group above).
- **`Trail2D`** (Unity's `TrailRenderer`): while the world runs, its
  entity's world position is dropped as a point each `min_distance`, every
  point ages, one past `lifetime` (or beyond `max_points`) goes. Drawn in
  the world (identity matrix, once, not per parallax copy) from where the
  entity is now through the points, by the same stroke — width and colour
  by *age* (the stroke's `t` along the length mapped back to an age), round
  joints and a round head; without a curve it tapers to nothing, without a
  gradient its colour fades to clear. The points are `#[serde(skip)]` state.
  Advanced with the particles in `App::advance_particles`, under the same
  simulation gate.
- **Editor**: inspector sections (`shapes2d.rs`) with every field, the
  width curve through the particle editor's curve widget; **Edit points**
  uses stage 55's polygon handles — `ShapeEdit` now edits any of an entity's
  point lists (`shape_edit::Points::{Caster, Line, Polygon}`), the drag,
  add-at-midpoint and right-click-remove and the one-entry-per-drag rule
  unchanged. *Scene ▸ Spawn line / polygon / trail*. Registered with
  templates, so the bridge and the MCP server can add them by name.

Not done: picking a line or polygon by clicking its pixels (select it in
the hierarchy), an exact inner join, a repeating texture on a polygon, a
trail's texture tiled.

Pinned by `fanalor-core/tests/lines.rs` (headless screenshots: each joint
covers its corner as it should — the miter its point, the bevel not, the
round between; each cap past an end; a ten-point star filled with its
notches empty; a line over and under a sprite by sort order; a trail
behind a kinematic body moving at three units a second, bright behind it,
fading, nothing past its lifetime or ahead), `line2d/tests.rs` (the same
geometry by point-in-triangle, the miter limit, the width curve, tiled `u`
within 0..1 ending on 1, a closed outline, nothing from too few or broken
points, round trips), `triangulate` (an L both ways round, a star, repeats
and collinear corners, a bow tie still drawn), `trail2d`, `polygon2d`,
`batch::triangles` and `shape_edit` (a line's and a polygon's points as
targets).

### A bone is an entity; its pose is its transform, its rest and length a component

Stage 102. `fanalor_scene::skeleton`: **`Skeleton2D`** marks a root;
**`Bone2D { length, rest }`** goes on an entity in the hierarchy whose own
`Transform` *is* the bone's pose relative to its parent bone, pointing along
its +x; **`TwoBoneIk { target, flip, enabled }`** bends a limb. Godot's
`Skeleton2D`/`Bone2D` nodes and Unity's 2D Animation (bones are
`Transform`s) have this shape, and it is what made the rest free:

- **Cut-out animation** is a sprite parented to a bone — the hierarchy
  already composes the matrices (stage 21).
- **Keyed by the timeline like any property**: a clip's `Rotation` track on
  `"thigh_l"` (stage 66's name path from the player) turns that bone; the
  Timeline offers bones in its add-track list because they are named
  entities. No bone-specific property, no second animation system.
- **Posed in the viewport** with the rotate tool on a selected bone; bones
  are drawn over the art as kites (`view/bones.rs`, the selected one lit),
  and a click within six pixels of one selects it before the sprites hung
  on it (`picking`, `skeleton::bone_at`).
- **Rest pose** (`Bone2D::rest`, a `Transform`): *Set rest* in the inspector
  takes the current pose; *Reset to rest* / the skeleton's *Reset pose*
  (`skeleton::reset_to_rest`) puts it back. A skinned mesh (stage 103) is
  bound in it.
- **Two-bone IK** (Unity's `LimbSolver2D`, Godot's `TwoBoneIK`
  modification): on the *lower* bone, its parent the upper; the target an
  entity named by path from the skeleton root, as clip tracks are, so every
  copy of a prefab reaches for its own. `ik::solve_two_bone` places the
  elbow by the law of cosines (left of the reach, or right with `flip`;
  straight towards a target out of reach), then each bone is turned by the
  world angle between where it points and where it should — so a lower bone
  hung off its parent's axis, or a skeleton scaled or mirrored (a negative
  determinant turns the other way), still lands. Upper length is measured
  origin to origin, lower by `length`. Applied in `advance_animations` after
  the clips (IK has the last word) while the world runs. A limb that cannot
  be solved is left alone and `ik::problem` says why (the inspector shows
  it) rather than warning every frame.
- **Editor**: inspector sections (bone length, set/reset rest, *Add child
  bone* at the tip; IK target, flip, on, its problem; the skeleton's bone
  count and *Reset pose*); *Scene ▸ Spawn skeleton* (a root and one bone,
  one undo entry). Registered with templates.

**Sample**: `scenes/bones.ron` — a cut-out walker (torso, head and legs as
sprites hung on bones, `sprites/walker/`), walking by
`animations/walk.anim.ron` (thighs swing, knees bend, the hip bobs), its
arm bent by IK towards a goal the clip swings.

Rejected: **bones as data inside one component** (Spine's and Unity's
`SpriteSkin` keep a bone list) — every system that already knows entities
(clips, gizmo, hierarchy, the inspector, the bridge) would need a second
addressing scheme; **IK every frame in the editor** — writing bone
transforms while authoring would be an edit each frame; Unity's IK manager
runs in edit mode only when asked, and so would this, with a preview like
the particles'.

Pinned by `skeleton/tests.rs` (the tip reaching a target in reach to 1e-4,
left by default and right flipped; out of reach straight towards it; a
mirrored skeleton still reaching; a limb with no target or no upper bone
left alone with its reason; bones found, placed, picked and reset; round
trips), and `fanalor-core/tests/bones.rs` through the sample (the left foot
strides more than 0.4 units and is back after the one-second loop, each
sprite riding its bone; the hand on the IK goal within 1e-3 every frame;
the picture changes as it walks).

### A skinned sprite stores its mesh and weights; the GPU blends its bones

Stage 103. **`SkinnedSprite`** (`fanalor_scene::skinned`) is a sprite cut
into a mesh whose vertices are held by bones — Unity's `SpriteSkin` over a
sprite mesh, Godot's `Polygon2D` bound to a `Skeleton2D`. The component
holds everything the file needs: texture, tint, `pixels_per_unit`, the
bones **by path from the skeleton root** (as clip tracks and IK targets
name entities, so prefab copies bind to their own), and the `SkinMesh` —
each vertex's bind-pose position, texture point and up to four
`(bone, weight)` pairs, plus the triangles. So painted weights are scene
data and round-trip through the file like any field.

- **Mesh from the outline** (`skinned::generate`): the texture's traced
  silhouette (stage 59's `Silhouettes`, the largest loop) in the entity's
  units (centred, texels ÷ ppu, as a sprite of it is drawn), cut on a grid
  (a quarter of the narrow side, at most 48 cells a side) with each cell's
  piece clipped (Sutherland–Hodgman) and ear-clipped (stage 101's
  `triangulate`); vertices on cell edges are shared, so the mesh has no
  T-junctions to crack open. A grid stands in for the interior points
  Unity's tessellator adds, without a constrained Delaunay triangulator.
- **Weights**: `weights::automatic` — each vertex held by its nearest bones
  (rest-pose segments in the mesh's space, `pose::bone_segments`) by
  `1/d²`, among those within three times the nearest's distance, at most
  four, normalised: a vertex on a bone is that bone's, a joint is shared,
  a shoulder does not follow the hand. `weights::paint` /
  `paint_vertex` — a soft brush adding or taking one bone's weight, then
  renormalising and keeping the four strongest.
- **Pose** (`skinned::pose`): per bone `world(bone) · rest(bone)⁻¹ ·
  rest(mesh)`, with `rest(x)` the chain of rest poses (`Bone2D::rest`, a
  plain transform for a non-bone) from the skeleton root — at rest every
  bone's matrix is the mesh's own. A bone path that names nothing, or a
  rest that cannot be inverted, holds its vertices rigidly with the mesh;
  a vertex held by nothing is the mesh's own (`RIGID_SLOT`). `deformed`
  computes the same blend on the CPU for the batch's cull box and the
  editor's weight dots.
- **GPU** (`fanalor_render::skinning`): `SkinnedMesh` — a vertex buffer of
  `SkinVertex { position, uv, bones: [u32; 4], weights: [f32; 4] }`
  (sanitised: indices clamped, weights finite and summing to one), an index
  buffer, and a uniform block of a tint plus 64 + 1 bone matrices (two
  `vec4`s each, 2 KiB), rewritten each frame; `skinned.wgsl` blends the
  four terms written out (no runtime vector index, for FXC). A **uniform
  array** rather than a storage buffer, so it runs on WebGL2 too — no
  fallback path needed; 64 bones is more than a 2D character has. Linear
  blend skinning; dual quaternions would fix the candy-wrapper twist that
  2D limbs rarely show.
- **Painter's order**: the batch records a `SkinnedDraw` where the sort key
  falls (with how many GPU emitters came first, so an emitter and a mesh at
  the same place keep their order) and seals the range before it, as GPU
  emitters do (`SpriteBatch::sealed` now covers both); `scene_draws`
  merges them into `SceneDraw::Skinned`, drawn by `draw_scene` through the
  renderer's `SkinPipeline` (shared by clone into the app's
  `SkinnedMeshes`, which re-uploads a mesh when its vertices or weights
  change and poses every mesh before each drawn frame, the window's and a
  headless screenshot's).
- **Editor**: the inspector's section — texture, ppu, tint, *Use the
  skeleton's bones*, *Generate mesh* (trace + grid + automatic weights),
  *Auto weights*, and **Paint weights**: a viewport mode (`weight_paint.rs`,
  as the shape editor is) where a drag adds the chosen bone's weight under a
  soft round brush on the mesh *as posed*, Shift takes it away, each vertex
  drawn as a dot from blue to red by that bone's weight; one undo entry a
  stroke. *Scene ▸ Spawn skinned sprite*.

Not done: skinned meshes in the light-layer and normal-map passes (lit as
if on every layer, flat); a skinned mesh repeated by parallax (drawn once);
picking one by its pixels; editing the mesh's vertices by hand.

Pinned by `fanalor-core/tests/skinned.rs` (headless: an arm whose mesh is
traced from a 32 × 64 texture with cut corners and weighted automatically
hangs straight at rest; with the lower bone turned a quarter, the hand lands
a unit to the right of the elbow, nothing hangs below, and the outside of
the bend — where two hinged cut-out rectangles cover nothing — is filled
out most of the way to its apex, further than a hard-weighted mesh),
`skinned/tests.rs` (at rest every bone matrix is the mesh's own; a turned
lower bone carries the hand and shares the elbow; a missing bone holds
rigid; the GPU mesh drops bad weights and broken triangles; **painted
weights saved to a scene file and loaded back unchanged**),
`skinned::{generate, weights}` and `fanalor-render` `skinning::mesh`
(sanitising, the uniform's layout).
### Benchmarks are an in-house harness, compared base against head in one CI job

Stage 107. `crates/fanalor-bench`: the hot paths timed headless, the results
written as JSON, and a comparer that fails CI when one slows past its
threshold. Nothing was optimized: the numbers below are what stage 108
starts from.

**The suite** (`suite/*.rs`, one file a group). Every benchmark builds its
own world in code, not from a scene file someone may edit, so its number
moves only when the code it times does:

| Benchmark | Times |
| --- | --- |
| `batch/sprites/{10k,50k,100k}` | `SpriteBatch::rebuild` of N sprites in a grid, all in view, over 8 textures — the draw path's per-frame build |
| `batch/upload/100k` | the 100k-quad batch written to the device (lavapipe) as the draw path writes it — since stage 108 into kept buffers (`SpriteBatch::upload_into`) and submitted; stage 107 timed fresh buffers (`SpriteBatch::upload`) |
| `tilemap/mesh/256x256` | `tilemap::mesh::push`: a 65 536-tile layer meshed from nothing |
| `tilemap/cached/256x256` | the same layer through `TileMeshCache`, nothing changed: a steady frame |
| `physics/step/1k-bodies` | 50 columns of 20 boxes, every body awake and touching; 10 steps from placement, reported per step |
| `physics/pile/settle-210` | a 20-row pyramid, 120 steps (2 s) from placement, per step |
| `ui/layout/1k-elements` | `UiLayout::from_world` on a column of 50 row stacks of 19 cells |
| `text/layout/{paragraph-1k,labels-100}` | `Fonts::layout_uncached`: 1 000 characters shaped and wrapped at 400 px; 100 HUD labels — what a changed text costs |
| `text/layout/{paragraph-1k,labels-100}-cached` | the same through `Fonts::layout`'s cache, warm (stage 108) — what a frame showing the same text again costs |
| `scene/parse/{250,500}-entities`, `scene/load/250-entities` | `ron::from_str::<SceneFile>`, and that plus `from_scene_file` |
| `prefab/sync-all/3000-instances-20000-entities` | `prefab::sync_all` over a level already in step: 3000 two-entity coin instances among 20 000 other entities (stage 126) |
| `frame/headless/sandbox-640x360` | `Headless::screenshot` of `sandbox.ron`: record, submit, lavapipe, read back |

GPU benchmarks are recorded as skipped, and never compared, where there is
no adapter. The older timing examples (`fanalor-scene`'s `batch_stress`,
`fanalor-physics2d`'s `stress`) stay as exploratory tools; the suite is what
is compared. Scenes are small (250 and 500 entities) because a large one
takes seconds to parse — see the budgets.

**Harness, not `criterion`.** `criterion` is a leaf library and allowed, but
what CI needs from it is what it does least well: its results are an
undocumented tree under `target/criterion`, its baselines live there too
(a base built in another checkout has to be pointed at the same
directory), and its change test reports "within noise threshold" from one
global setting rather than a threshold per benchmark. The part we need is
small (`harness.rs`, `stats.rs`): warm up for 300 ms, doubling the
iterations while one run is shorter than a sample; size a sample to 25 ms
by the *wall* clock, setup included (a nanosecond routine behind a
millisecond setup would otherwise ask for millions of setups per sample);
take 21 samples; keep the median and the median absolute deviation, which
one preempted sample cannot drag the way it drags a mean and a standard
deviation. `iter` times a routine that needs nothing fresh; `iter_batched`
makes each iteration's input before the clock starts and drops each output
after it stops (a physics world stepped cannot be stepped from the same
place again). Unity's Performance Testing package is the prior art that
fits: samples, a median, JSON out, a threshold per test against a stored
baseline. Bevy runs `criterion` and reads regressions off a dashboard after
merge; Godot's benchmarks run nightly in a repository of their own. Both
inform rather than gate, which is not what was asked here.

**JSON** (`report.rs`, `FORMAT` = 1): the machine (OS, arch, CPUs,
optimized or not) and per benchmark its name, threshold, stats or the
reason it skipped, how many runs it is the best of and their spread. A
report of another format is refused by number, not half-read. Several runs
combine as the **best** of them per benchmark (`Report::best_of`): what
slows a run on a shared machine — another process, a migrated thread —
only ever adds time, so the fastest run is the closest to what the code
costs.

**Comparer** (`compare.rs`): reports are matched by name; a benchmark
regresses when `head > base × (1 + threshold)`, improves past the same
margin the other way, and is unchanged in between. Added, removed and
skipped ones are listed and never fail. Reports of two machines, or of a
debug build, are refused (exit 2): they differ for reasons that are not the
change. `--threshold P` overrides every benchmark's own.

**CLI.** `cargo xtask bench [--save FILE] [--compare FILE]… [--threshold P]
[--filter TEXT] [--runs N] [--quick]` builds the suite in release, runs it
(`target/bench/latest.json` by default) and compares. It fronts the
`fanalor-bench` binary (`run`, `compare`, `noise`, `list`), which CI calls
directly because it builds two of them.

**CI** (the `bench` job): the base is the PR's merge base (for a push, the
commit the branch moved from), checked out as a worktree. Both suites build
in release in one target directory, so the dependencies build once, and
run **on the same runner, interleaved three rounds** (base, head, base,
head, …) so a slow minute of the machine lands on both sides; each side's
best run is compared. The six JSON files are uploaded as the `benchmarks`
artifact, which `fanalor-bench noise` reads to re-measure the runner's own
noise. A base from before the suite existed is noted and skipped; the head
still runs. A PR that changes a benchmark's own definition is compared
against the old definition — read its verdict with that in mind.

**Noise, measured first.** `fanalor-bench noise` over two sessions of 12
runs of identical code on the development machine (4-core Xeon @ 2.3 GHz,
shared with other builds, load average 6–8). The *spread* is one run
against one run (slowest median over fastest); the *A/A change* is what the
check itself sees comparing the code with itself — best of 3 interleaved
against best of 3, the worst over every window of 6 consecutive runs.
Taking the best of three shrinks the noise from 10–47 % to 1–20 % (the
frame, on a rasterizer that uses every core, from 105 % to 30 %). Each
threshold is twice the worst A/A change of either session, at least 15 %,
rounded up to 5 (`noise::suggest`):

| Benchmark | Spread | A/A | Threshold |
| --- | --- | --- | --- |
| `batch/sprites/10k` | 29–35 % | 9–20 % | 40 % |
| `batch/sprites/50k` | 9–23 % | 4–10 % | 25 % |
| `batch/sprites/100k` | 24–47 % | 9–13 % | 30 % |
| `batch/upload/100k` | 37 % | 6–9 % | 20 % |
| `tilemap/mesh/256x256` | 10–14 % | 2–6 % | 15 % |
| `tilemap/cached/256x256` | 28–33 % | 12–15 % | 30 % |
| `physics/step/1k-bodies` | 19–32 % | 2–5 % | 15 % |
| `physics/pile/settle-210` | 15–17 % | 2–7 % | 15 % |
| `ui/layout/1k-elements` | 19–28 % | 2–4 % | 15 % |
| `text/layout/paragraph-1k` | 21–24 % | 4–6 % | 15 % |
| `text/layout/labels-100` | 27–28 % | 3–10 % | 25 % |
| `scene/parse/250-entities` | 14–28 % | 1–7 % | 15 % |
| `scene/parse/500-entities` | 14–17 % | 4–8 % | 20 % |
| `scene/load/250-entities` | 15–23 % | 3–5 % | 15 % |
| `frame/headless/sandbox-640x360` | 105–111 % | 29–30 % | 65 % |

A hosted runner is another machine; its noise is in every run's artifact,
and a threshold that proves too tight or too loose there is re-set from
`fanalor-bench noise` over those files, not guessed.

**Budgets** — the targets stage 108 worked toward, on this machine's CPU
(lavapipe for the GPU rows). "107" is the best of stage 107's second
session; "108" is the best of three runs after stage 108 (see "Sprites are
drawn as instanced quads" below for what changed each number). The text
rows were re-set in stage 108: stage 91's shaped layouts replaced the
glyph-by-glyph layout the first budgets were written against.

| Benchmark | 107 | 108 | Budget | Why that number |
| --- | --- | --- | --- | --- |
| `batch/sprites/100k` | 11.5 ms | 6.3 ms | 4 ms | **not met.** 100k sprites at 60 fps leaves 16.7 ms for everything, and the batch may take a quarter. What is left is memory: 100k sprites' components read, matrices composed and instances written, ~60 ns a sprite on this 2.3 GHz shared Xeon. The next step is building the batch on the job pool in chunks (the sorted list splits cleanly; `Sheets` and the ECS storages are not `Sync` yet) |
| `batch/sprites/10k` | 1.35 ms | 0.57 ms | 0.4 ms | not met, for the same reason at a tenth of the size |
| `batch/upload/100k` | 8.2 ms | 0.64 ms | 2 ms | met: kept buffers written with `write_buffer`, and 64 bytes a quad rather than 152 |
| `tilemap/mesh/256x256` | 2.4 ms | 1.5 ms | 2 ms | met; an edit rebuilds one chunk, a full rebuild happens on load |
| `tilemap/cached/256x256` | 0.73 ms | 0.31 ms | 0.5 ms | met: 65k cached tiles copied a frame as instances, no indices |
| `physics/step/1k-bodies` | 0.75 ms | 0.54 ms | 2 ms | met. The plan's "2k active bodies under 4 ms" is this budget doubled |
| `physics/pile/settle-210` | 0.42 ms | 0.33 ms | 1 ms | met |
| `ui/layout/1k-elements` | 0.15 ms | 0.10 ms | 0.25 ms | met (stages 88–106 had taken it to 0.30 ms) |
| `text/layout/paragraph-1k` | 349 µs | 325 µs | 500 µs | met. Shaping a changed paragraph once: 3 % of a frame, paid on the frame it changes |
| `text/layout/labels-100` | 1.5 ms | 0.77 ms | 1 ms | met. Every label of a HUD changing in one frame is the worst case; a timer or a score changes one or two |
| `text/layout/paragraph-1k-cached` | — | 0.28 µs | 5 µs | met; laid out on every frame it shows |
| `text/layout/labels-100-cached` | — | 7.9 µs | 25 µs | met; a HUD's worth every frame |
| `scene/parse/250-entities` | 97 ms | 3.4 ms | 5 ms | met, and **linear**: `parse/500` is 1.95 × `parse/250` (budget: at most 2.2 ×) |
| `scene/parse/500-entities` | 375 ms | 6.6 ms | 10 ms | met; stage 109's regions need a 10k-entity level in well under a second (~130 ms at this rate) |
| `scene/load/250-entities` | 97 ms | 4.5 ms | 10 ms | met |
| `frame/headless/sandbox-640x360` | 2.5 ms | 2.3 ms | 8 ms | met on a software rasterizer. 100k sprites at 60 fps on the reference GPU needs a windowed run on that GPU; see stage 108's hand measurement |

Pinned by `compare/tests.rs` (the same numbers pass; past the threshold
regresses and within it does not; faster is no failure; `--threshold`
overrides; added, removed and skipped never fail; another machine or a
debug build is refused; and **a deliberately slowed function** — the same
sum through three times the work, measured by the real harness — tripping
the check), `report.rs` tests (JSON round trip, another format refused by
number, the best of runs and its spread, skips), `stats.rs`, `harness.rs`
(setup is not timed, the per-step divisor), `noise.rs` (spread, the
interleaved A/A, the suggestion) and `suite.rs` (unique names; every CPU
benchmark runs once). In CI as the `bench` job.

### A big world is regions streamed around anchors, loaded over frames within a budget

Stage 109. Stage 30's scene loads, made asynchronous, for two uses: a
world cut into regions loaded and unloaded around the players, and a full
scene change behind a loading screen. Both run through one pipeline
(`fanalor-core/src/app/loading/`), once a frame, after the frame's scene
requests.

- **Authoring: a `.world.ron`** (`fanalor_scene::WorldRegions`) lists
  regions — each an ordinary scene, its entities at world positions, and
  the rectangle it covers — plus a default `load_radius`, an
  `unload_margin` (hysteresis) and an optional `base` scene. The shape of
  Unreal's World Partition (grid cells loaded around *streaming
  sources*), kept to files the engine already has: a region opens in the
  editor like any scene and nothing in it knows it is one. Unity has no
  built-in streaming (games stream additive scenes by hand); Godot leaves
  it to the game. `WorldRegions::grid` generates a grid.
- **Anchors**: every `StreamingAnchor { radius }` (registered, so a scene
  or prefab carries it) keeps regions within its radius in — as many as a
  game needs: split screen, a server's players. With none, every active
  `Camera` is one, so a single-player game adds nothing. A region within
  an anchor's reach loads, nearest first, at most two per pool thread at
  once; one further than reach + margin from every anchor unloads.
  `tick.stream_world(path)`, `tick.stop_streaming()`, `tick.streaming()`
  (`StreamingStats`).
- **The pipeline** (`build.rs`): on the pool, the file read, the RON
  parsed, **every registered component checked against its type**
  (`ComponentRegistry::normalize`, with no world — the registry is now
  `Clone` and goes to the worker), the spawn order worked out
  (`prefab::StagedScene`: parents before children, so an entity is
  complete — parent resolved, references remapped — the moment it lands)
  and the textures it names listed (`format::texture_paths`). Each texture
  not in the store is decoded on the pool once, however many loads want it
  (`decodes.rs`), and uploaded on the frame (`Textures::admit_decoded`,
  `DecodedTexture`). Then, on the frame, one entity a unit — components
  read, assets resolved — and each prefab instance synced. Components are
  read into the world on the frame, not a worker: a component need not be
  `Send` and the world is not shared; the worker's check is what makes a
  load over frames all-or-nothing, a broken file found before anything is
  touched.
- **The budget** (`budget.rs`): load work on the frame is cut into units
  (an entity, an upload, a batch of 64 despawns, a task polled) and a unit
  starts only while the frame's budget lasts — `DEFAULT_LOAD_BUDGET` 4 ms,
  a quarter of a 60 Hz frame (Unity's `backgroundLoadingPriority` spans
  2–50 ms), `App::with_load_budget`. A frame overshoots by at most the unit
  it was in; at least one unit runs, so a zero budget still progresses.
  Loads (nearest first) and unloads take turns. `tick.load_stats()`
  reports work, units, the last unit's start and the longest unit.
- **Unloading** (`unload.rs`) despawns what the region spawned *and*
  whatever was parented under it since, children first, in units; a
  `Persistent` entity is lifted out where it stands. A region owns what it
  spawned wherever it walked (Unreal: an actor goes with its streamed
  level); its state does not survive an unload — saving it is the game's.
  A region unwanted while loading is cancelled: an unstarted read never
  runs (dropping a `Task` cancels it), a half-spawned region unloads. A
  region that will not load is marked broken and not retried.
- **Assets are not freed.** `Textures`, `Clips`, `Fonts`, `Atlases` and
  `Prefabs` never remove — every handle they issue resolves for the
  store's life, which every component relies on — so a region's textures
  stay after it unloads. Regions mostly share a few sheets, so memory
  grows with *distinct* assets, not regions visited; reference-counted
  eviction is a change to every store and every holder of a handle, left
  for when a world needs it. Region scene files are **not** cached in the
  prefab store: parsed, spawned, dropped.
- **Replication** (`fanalor-replication` untouched): a server streams
  around every player — give each a `StreamingAnchor` — and a region's
  `Replicated` entities are the server's, spawned and despawned with the
  region, and so on every client. A client streams the same regions for
  their scenery but **skips every replicated record** (and its subtree):
  loads have fresh ids, so a local copy would never be adopted and would
  double the server's. Place replicated things in regions as prefab
  instances, so a client builds them from the prefab the server names. A
  client's region loaded before its first snapshot is covered by the
  existing one-off sweep of strays.
- **Loading screen**: `tick.change_scene(path, Some(loading_prefab))` —
  Unity's `LoadSceneAsync` (single), Godot's `load_threaded_request`. The
  prefab spawns at the end of the asking frame; the next tick reads
  `tick.scene_change() == Some(Loading { progress: 0.0 })`, rising (a
  quarter read, a quarter textures, the entities, a tenth syncing), then
  `Finished` for one frame, then `None`; `Failed` if the file will not
  load, the old scene standing. The old scene (every root but
  `Persistent` ones and the screen) goes once the new file is read and
  checked; the physics, and with it the fixed tick, does not step until
  the new scene is whole — a level half built is a floor half there. The
  per-frame tick runs throughout, to draw the bar. A `load_scene` drops a
  change underway; a `stream_world` asked during one waits for the new
  scene.
- **The pool is the loader's own** (`JobPool::submit` → `fanalor_jobs::Task`,
  new): a background task a worker runs whenever free, polled each frame;
  workers take a scope's jobs first and a scope's waiting caller never
  takes a task, so a frame's own jobs never queue behind a parse. All
  cores but two, 1–4 workers (`App::with_load_workers`): Unreal streams
  from one loading thread for the same reason, and `std` sets no thread
  priority.
- **On the web** there are no threads: the loader's pool has
  no workers there, and a task runs on its first poll — which the loader
  makes only while the budget lasts. The same code degraded to the main
  thread; one file's parse and one texture's decode are each a single
  unit, the overshoot bound on the web.
- **Editor**: Scene ▸ Show region bounds draws the regions of every world
  file under the asset root naming the open scene (as base or region), the
  open region brighter (`fanalor-editor/src/view/regions.rs`). A world
  editor proper — loading regions into the editor, a minimap, painting
  cells — is out of scope.

Pinned by `app/loading/tests/`: an anchored camera walked across a
generated 24 × 4 world (96 regions, 5 760 entities) at 0.4 units a frame,
1 ms slept per frame for the pool, with the default pool and with **no
workers** (the web's path): every region near the path loads, the world
never holds more than the regions within reach + margin + a cell (at most
960 of the 5 760 measured), the prefab store does not grow, and stopping unloads
all but the camera; **every frame** no unit starts past the budget, and the
frame's wall-clock work is within budget + its longest unit + 1 ms on at
least 19 frames in 20 (0 over measured run alone; the allowance is for
preemption when the whole suite and its pools share four cores). Several
anchors keep their own regions; no anchor falls back to the camera; a
broken region is left out. Loading screen: progress from 0 rising to 1,
the screen up throughout and gone at `Finished`, the new scene arriving in
parts behind it, the old gone, a persistent body still while loading and
falling after; a missing file and a broken component (found on the
worker) leave the old scene. `tests/streaming_replication.rs`: a server
and a client streaming the same world — one crate on the client (fails
with the skip off), gone when the server's player walks away while the
client's scenery stays. `fanalor-jobs/tests/task.rs`, `StagedScene` and
`Unload` unit tests.
### Sprites are drawn as instanced quads, and every speed-up is a measured one

Stage 108. Stage 107's budgets met where the numbers allowed, each change
kept only when `cargo xtask bench --compare` showed it (best of three runs a
side, the same shared machine, one session: `before` is merge-107 plus the
text fix, `after` is this stage). The budgets table above has the result.

**Quads are instances.** A `SpriteBatch` quad — sprite, tile, glyph, CPU
particle, interface piece — is one `QuadInstance` (`fanalor-render/quad.rs`):
corner 0, the two edges leaving it, the same three for the UVs, and a
colour, 64 bytes. The vertex stage makes the six corners from
`@builtin(vertex_index)` (`shaders/quad.wgsl`, prepended to every
sprite-batch shader). A quad was four `Vertex`es and six indices, 152 bytes
written per sprite per frame and uploaded. Any 2D affine transform keeps a
rectangle a parallelogram, so nothing is lost: turned, sheared, flipped,
parented, a tile turned a quarter (an affine UV map). Corners some caller
made up that are no parallelogram are drawn as two triangles instead
(`batch/placed.rs`), so `push_quad` still takes any four corners. Lines,
polygons and trails stay indexed triangles. Bevy draws its sprites as
instances since 0.13 for the same reason, and Godot 4's canvas renderer
batches rects into per-instance arrays; Unity's dynamic batching expands
on the CPU, which is what we measured as too slow.

- A `SpriteRange` (and `MeshDraw`) now draws `Primitives::Quads(range)` or
  `Primitives::Triangles(range)`, one kind a range; a run never grows across
  a change of kind, keeping painter's order exactly.
- Each sprite-batch shader has two vertex entry points over one fragment
  stage, built as a `SpritePipeline` pair (`pipeline/sprite.rs`): the flat
  colour pipeline, the light-layer and normal passes, and every material —
  `material::compose` puts the quad stage in the prelude, so material
  sources are unchanged. Light layers and normal maps read the same
  corners.
- WebGL2: instancing and `gl_VertexID` are core; a draw's first instance is
  emulated by wgpu's GL backend, which offsets the instance buffer's binding
  (`wgpu-hal` `gles/command.rs`, `prepare_draw`). Both Playwright tests
  (`first-frame.mjs`, `materials.mjs`) pass on WebGPU and WebGL2.

**Kept buffers.** `MeshBuffers` (`mesh/buffers.rs`) holds the batch's three
GPU buffers from frame to frame, rewritten with `Queue::write_buffer`, grown
to the next power of two and cut back below a quarter use. The window and
viewport paths write the world's batch into it (`SpriteBatch::upload_into`);
one-off draws (screenshots of camera shots, tests) keep `upload`. Bevy's
`RawBufferVec` and Godot's canvas buffers are the same idea. Several writes
before one submit would overwrite each other, which is why the camera-shot
path, which submits per shot, keeps fresh buffers.

**What each change bought** (100k sprites unless named; best of 3):

| Change | Before → after |
| --- | --- |
| Instances + kept buffers | `batch/upload/100k` 8.9 → 1.0 ms; `tilemap/cached` 0.72 → 0.31 ms; `batch/sprites/100k` *slower*, 14.7 → 17.9 ms: the parallelogram check per quad and an enum of 132 bytes moved per push, until the next rows |
| Sprite and tile quads built without the parallelogram check (rectangles by construction), the batch's list built by plain loops instead of an eight-deep iterator chain, the last sorting layer's rank kept, no list allocated per entity for parallax copies | sprites 17.9 → 9.6 ms (probe) |
| `Transform::matrix` skips `sin_cos` for an unturned transform (the same bits: sin ±0 = ±0, cos 0 = 1; pinned by a test) and `WorldTransforms` reuses its storage and the queried transform | transforms 3.5 → 0.9 ms of it |
| The ECS keys its storages by `TypeId` with `FastHasher`, not SipHash — every `get` and `query` hashed one | sprites → 6.0 ms; `physics/step` 0.77 → 0.55 ms, `physics/pile` 0.44 → 0.35 ms, `ui/layout` 0.30 → 0.23 ms for free |
| `UiLayout` maps on `FastHasher`; an element its stack already placed skips the hidden-ancestor walk | `ui/layout` 0.23 → 0.10 ms |
| `ron` 0.12.2 → 0.12.3 | `scene/parse/250` 96 → 3.4 ms, `parse/500` 377 → 6.6 ms (linear), `scene/load` 97 → 4.5 ms |
| A font's `rustybuzz::Face` kept with its bytes (`self_cell`) instead of made per layout, and shape plans kept per face, direction, script and language | `text/layout/labels-100` 1.54 → 0.77 ms; `paragraph-1k` 347 → 325 µs |
| A `query2` that returns early when no entity holds the second type | no change measured: not kept |

**Scenes: an upgrade, not a parser of our own.** `ron` 0.12.3 (released a
month before this stage) bounds `next_bytes_is_float`'s search for `..` to
the number's own characters. The other options were worse: parsing
components typed would need the registry at parse time and still read
unknown components raw; a pre-pass handing the parser per-component slices
leaves one large component (a tilemap) quadratic. The file format and the
`RawValue` round trip are unchanged; 0.12.3 also trims non-comment
whitespace around a nested `RawValue` on read, which only makes a re-saved
file's unknown components stop gaining blank space. The public load API is
untouched (stage 109 builds on it).

**Text.** Stage 91's shaped layouts made both text rows ten times their
budgets, which were written for the old layout. Shaping is now cheaper per
call (above) and the budgets say what each case costs: a changed text pays
the uncached row once, and every frame after pays the cached row — a hash
and a compare. The new `-cached` rows' thresholds (25 %) are a first guess,
to be re-set from `fanalor-bench noise` once CI has runs of them.

**100k sprites at 60 fps, by hand.** This machine has no GPU, so the claim
on the reference GPU stays unmeasured. What could be measured, headless on
lavapipe (a CPU rasterizer on the same 4 shared cores), 100k unit sprites
all in view through `Headless::screenshot`: 47 ms a frame at 320×180,
56 ms at 1280×720 (10k sprites: 5 ms and 11 ms; none: 0.7 ms and 5.5 ms).
The CPU's share of it — batch 6.3 ms plus upload 0.6 ms — is under half a
60 fps frame; the rest is lavapipe running the vertex and fragment stages
in software. Stage 131a measured it in a window on an RTX 4060 Ti (below):
the GPU's share is 0.19 ms, the CPU's 13 ms.

Pinned by `fanalor-render`'s `quad.rs` tests (layout matches the struct,
corners round-trip, a turned tile's UVs, a kite refused) and
`tests/headless_quads.rs` (an instance draws what its two triangles draw,
texels and all; quads and triangles keep painter's order between them;
kept buffers grow, are reused, shrink, and draw the last write), the scene
batch, cull, material, tilemap-cache (cached and fresh are the same
instances) and `placed.rs` tests, `transform.rs`'s bit-for-bit test, every
headless screenshot test of `fanalor-scene` and `fanalor-render`, and the two
Playwright tests on both backends.

### A hardware pass: what Windows and a real GPU found

Stage 131a. Every stage before it was built and checked on a Linux VM with no
GPU — lavapipe for pictures, Xvfb for windows, no audio device. This pass
ran everything on Windows 11 with an RTX 4060 Ti (Vulkan, driver 621.24):
the workspace tests (2587), every `#[ignore]`d editor test through the
bridge, hot reload end to end, the player, the editor and the four samples
in windows, the arena hosted, joined and served dedicated, `dist` native
and web, the web tests in a desktop Chrome on SwiftShader and on the GPU's
own WebGPU, `xtask guide`, clippy and the benchmarks. What it found, each
fixed with a test that fails without the fix:

- **Opening devices from two threads could deadlock.** With every backend
  enabled, `wgpu::Instance::new` brings up the Vulkan and the GL drivers;
  NVIDIA's deadlock when two threads do it at once (`WGPU_BACKEND=vulkan,gl`
  alone hung 8 runs in 12). Instance, adapter and device are created under
  one process-wide lock, `fanalor_render::device_open::opening`, which
  `fanalor-testkit` takes too. Pinned by `tests/headless_concurrent.rs`
  (eight threads, a deadline instead of a hang).
- **`Game::start` ran on an empty world in a game's own binary.**
  `App::load_scene` replaced the world at the end of the first frame, so
  the platformer's start found no Walker and counted no coins — fine in the
  editor, which plays an open scene. The starting scene now opens at the
  top of the frame, before the tick, as Unity loads it before `Start` and
  Godot before `_ready`. Pinned by `the_starting_scene_is_in_before_the_first_tick`.
- **The hierarchy was quadratic.** `children_of` scans every `Parent`
  link; the editor's panel and `descendants` asked it once per entity, so a
  parent of 100k children took 7 s a frame to draw (and deleting it would
  have hung). `hierarchy::ChildIndex` reads the links once per walk; the
  replication client's stash (0.4's interest management, written in
  parallel) walks a tree going out of interest the same way.
- **RON was written with CRLF on Windows** (`PrettyConfig::default()`'s
  `new_line`), so a file saved there differed from the same file saved
  elsewhere. Every writer starts from `fanalor_assets::pretty_ron()`.
- **Seven toolbar and inspector icons were empty boxes**: glyphs none of
  egui's built-in fonts hold, never seen because the bridge's screenshot is
  the viewport only. They live in `fanalor-editor/src/icons.rs`, checked
  against the fonts' character maps.
- **The web page logged a 404 in every desktop browser** (no icon declared,
  so `/favicon.ico` was asked for; CI's headless shell never asks). It
  declares an empty one.
- **`cargo xtask guide` ran WSL's bash**: `Command::new("bash")` searches
  System32 before `PATH` on Windows. The first `bash.exe` on `PATH` outside
  Windows' own folders is used.
- A loading-budget test slept 1 ms against a 5 ms budget; Windows sleeps a
  15.6 ms timer tick. Its margins are now 50 and 60 ms.

**100k sprites in a window.** The 100k unit sprites of stage 108, all in
view, in the release editor through `editor_profile`: the scene pass takes
**0.19 ms on the GPU** and the frame's own drawing **13 ms on the CPU**
(batch and upload). The engine draws 100k sprites at 60 fps on this
machine, CPU-bound with the GPU idle; `batch/sprites/100k` stays the budget
that is not met. The editor itself does not: its hierarchy lays out every
row each frame, 190 ms for 100k — the panel needs virtual rows.

**The benchmarks on Windows** (release, the same machine): `frame/headless`
0.66 ms (2.3 ms on lavapipe); everything else within 10 % of the Linux
column except what allocates — `tilemap/mesh` 2.7 ms, `labels-100` 1.1 ms,
`parse/250` 5.1 ms, `parse/500` 10.8 ms, each 1.3–1.8 × the Linux run and
just over its budget. The budgets are judged on CI's Linux runner, so CI
stays green; Windows' system allocator is the likely difference, unmeasured.

**Left as they are, noted:** the Vulkan loader's warnings came from a
third-party overlay's layer on this machine, not from the engine; a game
binary and its `cdylib` share a `.pdb` name on Windows (cargo #6313: the
second link overwrites the first's debug symbols), and MSVC's localized
"creating library" line trips rustc's `linker_messages` lint as a warning;
every sample game logs a warning that it has no `locale/en.ron`.

### wgpu 30 API notes

wgpu 30 broke almost every tutorial published online (they target v25 and older).
Verified against the crate source, not from memory:

| Thing | wgpu 30 |
| --- | --- |
| Instance | `Instance::new(InstanceDescriptor::new_without_display_handle_from_env())` — takes the descriptor **by value**, and it has no `Default` |
| Adapter/device | `request_adapter` / `request_device` return `Result`, and `request_device` takes only the descriptor |
| Frame acquire | `get_current_texture()` returns the `CurrentSurfaceTexture` enum, not a `Result` |
| Present | `queue.present(frame)` — `SurfaceTexture::present` was removed |
| Render pass | `RenderPassDescriptor` requires `multiview_mask`; `RenderPassColorAttachment` requires `depth_slice` |
| Pipeline layout | `bind_group_layouts` is `&[Option<&BindGroupLayout>]`, and `push_constant_ranges` is replaced by `immediate_size: u32` |
| Sampler | `mipmap_filter` takes `MipmapFilterMode`, a separate type from `FilterMode` |
| Pipeline | `VertexState::buffers` is `&[Option<VertexBufferLayout>]` — the entries are wrapped in `Option` |
| Device poll | `PollType::Wait` is a struct variant; use `PollType::wait_indefinitely()` |
| Buffer readback | `Buffer::get_mapped_range` returns `Result` |
| Timestamps in encoders | `CommandEncoder::write_timestamp(&QuerySet, index)` needs **both** `Features::TIMESTAMP_QUERY` and `TIMESTAMP_QUERY_INSIDE_ENCODERS` requested; ticks × `Queue::get_timestamp_period()` = ns (1.0 on the web) |
| Query resolve | `resolve_query_set(&set, range, &buffer, offset)` into a `QUERY_RESOLVE \| COPY_SRC` buffer, 8 bytes (`QUERY_SIZE`) a query; copy to a `MAP_READ` buffer to read |
| Non-blocking map | `buffer.map_async(MapMode::Read, range, callback)` then `device.poll(PollType::Poll)` each frame; the callback must be `Send + 'static` |
| Compute pipeline | `ComputePipelineDescriptor { label, layout, module, entry_point: Option<&str>, compilation_options, cache }` |
| Compute pass | `begin_compute_pass(&ComputePassDescriptor { label, timestamp_writes })`; `dispatch_workgroups(x, y, z)` |
| Buffer copy | `copy_buffer_to_buffer(src, offset, dst, offset, size)` — `size` is `impl Into<Option<u64>>` |
| Downlevel | `adapter.get_downlevel_capabilities().flags`; vertex-stage storage needs `DownlevelFlags::VERTEX_STORAGE` |
| Present mode | `get_default_config` takes the adapter's *first* listed present mode, not `Fifo`; set it. `PresentMode::AutoVsync` / `AutoNoVsync` fall back on their own (`AutoNoVsync`: immediate, mailbox, FIFO); the explicit modes fail `configure` when unsupported. Change it by setting `config.present_mode` and calling `surface.configure` again |
| D3D12 / FXC | A WGSL loop that writes a vector component by a **runtime index** (`v[i] = …`) fails pipeline creation: FXC must unroll it and cannot (`X3511`). Write the components out. Windows CI hits this; reproduce locally with `WGPU_BACKEND=dx12 WGPU_DX12_COMPILER=fxc cargo test` |
| Data textures | A normal map must be sampled through a non-sRGB view (`Texture::raw_view`, `Textures::raw_bind_group`); the sRGB view decodes it as colour. The view format must be listed in `view_formats` at creation, which `Texture::from_rgba8` does — except on GL, which cannot, where it uploads a second `Rgba8Unorm` copy |
| `Min` / `Max` blend | Both factors must be `BlendFactor::One`. `R16Float` is blendable on every device (`guaranteed_format_features`); `R32Float` only with `Features::FLOAT32_BLENDABLE` |
| Headless tests | `headless_device()` needs an adapter; in a Linux container without a GPU, `apt-get install mesa-vulkan-drivers` (lavapipe) makes the GPU tests run instead of skipping |
| WGSL names | `from` is a reserved word (naga `keywords/wgsl.rs`); builtins like `step` may be shadowed but are best avoided |
| Float data textures | `Rgba32Float` is not filterable without `Features::FLOAT32_FILTERABLE`: bind it as `TextureSampleType::Float { filterable: false }` and read it with `textureLoad` (vertex and compute stages alike); `write_texture` rows need no 256-byte alignment |
| Integer vertex attributes | `VertexFormat::Uint32x4` reaches WGSL as `@location(n) x: vec4<u32>`; a uniform `array<Struct, N>` may be indexed by such a value in the vertex stage (clamp it — an out-of-range uniform index is undefined on some backends) |
| Web backends | `wgpu::util::new_instance_with_webgpu_detection(desc).await` drops `BROWSER_WEBGPU` when the browser has no working WebGPU, so the `webgl` feature's GL backend serves; detection must happen before the instance exists |
| Web canvas formats | A WebGPU canvas offers `bgra8unorm` / `rgba8unorm` / `rgba16float`, never sRGB: configure the linear format with its sRGB variant in `view_formats` and draw through that view |
| Web buffers | `Drop` for a web `Buffer`/`Texture` is a no-op — the browser frees it when the JS wrapper is collected. Call `destroy()` on anything made per frame (after the submit) |
| Web limits | `Limits::default()` fails `request_device` on WebGL2; ask for `adapter.limits()` when `Limits::default().check_limits(&adapter.limits())` is false |
| GL `VIEW_FORMATS` | The GL backend (WebGL2 included) never sets `DownlevelFlags::VIEW_FORMATS`; a texture declaring `view_formats` fails validation there |
| Device lost | `device.set_device_lost_callback(callback)`, a `Fn(DeviceLostReason, String)`; natively it fires only on loss or an explicit `destroy`, not on drop |
| Headless Chromium | WebGPU canvases need `--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=swiftshader --use-angle=vulkan --enable-unsafe-swiftshader`; on ANGLE's GL path the swap chain's shared image cannot be made and the device is lost on the first present |
| Instanced draws on GL | `draw(vertices, first..end)` with a non-zero first instance works on WebGL2, which has no base instance: `wgpu-hal`'s GLES backend rebinds each instance-stepped buffer at `offset + first_instance * stride` (`gles/command.rs`, `prepare_draw`). `@builtin(vertex_index)` is GLSL ES 3.0's `gl_VertexID` |
| Depth-stencil state | `DepthStencilState { format, depth_write_enabled: Option<bool>, depth_compare: Option<CompareFunction>, stencil, bias }` — both depth fields are `Option` in 30 (`Some` required for a depth format) (`wgpu-types/src/render.rs`) |
| Depth attachment | `RenderPassDepthStencilAttachment { view, depth_ops: Option<Operations<f32>>, stencil_ops: Option<Operations<u32>> }` (`wgpu/src/api/render_pass.rs`) |
| Instancing on WebGL2 | No `base_vertex` (`DownlevelFlags::BASE_VERTEX` needs GLES 3.2, `wgpu-hal/src/gles/adapter.rs`) and no base instance (emulated by rebinding, `gles/command.rs` `prepare_draw`, for `draw` and `draw_indexed` alike). The 3D pass draws each mesh from its own buffers with `base_vertex` 0 and binds the instance buffer at the run's offset (`set_vertex_buffer(1, buffer.slice(start * stride..))`), instances from 0 |
| GL depth range | The GLES backend (WebGL2 included) always sets naga's `WriterFlags::ADJUST_COORDINATE_SPACE` (`wgpu-hal/src/gles/device.rs`), so every vertex shader ends with `gl_Position.z = z * 2.0 - w` (`naga/src/back/glsl/writer.rs`) and there is no clip control: depth values reach GL's `[-1, 1]` remapped, and reversed-Z keeps its correctness but loses its precision gain |
| Depth formats | `Depth32Float` and `Depth24Plus` are core; `Depth32FloatStencil8` needs `Features::DEPTH32FLOAT_STENCIL8`. `PrimitiveState::unclipped_depth` needs `Features::DEPTH_CLIP_CONTROL` (not on WebGL2) |
| Shadow sampling | `SamplerDescriptor::compare: Option<CompareFunction>` makes a comparison sampler; `DepthBiasState { constant: i32, slope_scale: f32, clamp: f32 }` |
| Shadow array bindings (stage 140) | `BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: D2Array, .. }` and `BindingType::Sampler(SamplerBindingType::Comparison)` are WGSL's `texture_depth_2d_array` and `sampler_comparison`; a comparison sampler may filter linearly (four comparisons blended: hardware 2 × 2 PCF) |
| One-layer arrays on GL | The GLES backend makes a `D2` texture of one layer a `TEXTURE_2D` (`wgpu-hal/src/gles/mod.rs`, `get_info_from_desc`), which cannot be viewed as `D2Array`: give an array at least two layers |
| Cubes on GL (stage 141) | Any square, single-sample `D2` texture of 6 layers is made a `TEXTURE_CUBE_MAP` — whatever its views (`wgpu-hal/src/gles/mod.rs`, `get_info_from_desc`, through `TextureDescriptor::is_cube_compatible` in `wgpu-hal/src/lib.rs`: layers a multiple of 6, width = height); 12 layers would be a `TEXTURE_CUBE_MAP_ARRAY`. The sky cube is one, so it can be viewed as `Cube` on WebGL2 |
| A cube face as a GL colour attachment (stage 141) | A `D2` view of one layer and one mip of that cube attaches with `framebuffer_texture_2d` to the face `TEXTURE_CUBE_MAP_POSITIVE_X + layer` (`wgpu-hal/src/gles/queue.rs`, `set_attachment` and `get_2d_target`; `TEXTURE_CUBE_MAP` is not a layered target, `gles/conv.rs` `is_layered_target`); it asserts one mip. This is how the prefilter draws each face and level |
| Half floats on WebGL2 (stage 141) | `Rg16Float` and `Rgba16Float` are always filterable (`gles/adapter.rs`, `filterable` in their format features); drawing into them needs `PrivateCapabilities::COLOR_BUFFER_HALF_FLOAT`, which on WebGL2 only `EXT_color_buffer_float` sets — the half-float names checked carry the native `GL_` prefix (`gles/adapter.rs`, `color_buffer_half_float`). So the BRDF table and the panorama are uploaded, never drawn; the cube falls back to `Rgba8Unorm` without the extension |
| A layer as an attachment | `create_view(&TextureViewDescriptor { dimension: Some(D2), base_array_layer: n, array_layer_count: Some(1), .. })` of an array is a depth attachment; `color_attachments: &[]` and `fragment: None` make a depth-only pass and pipeline — GLES links an empty fragment shader for it (`wgpu-hal/src/gles/device.rs`) |
| Shadow lookups in GLSL ES 300 | `textureSampleCompareLevel` on a depth array becomes `textureGrad(sampler2DArrayShadow, …, vec2(0), vec2(0))` (naga `back/glsl/writer.rs`: GLSL ES has no `textureLod` for it); an `offset` or a bias would need `GL_EXT_texture_shadow_lod`. Level 0 takes no derivative, so it may follow a branch |
| Depth readback | `copy_texture_to_buffer` with `aspect: TextureAspect::DepthOnly` and the layer in `origin.z` copies `Depth32Float` as 4 bytes a texel; the texture needs `COPY_SRC` |
| MSAA | `MultisampleState { count, mask: u64, alpha_to_coverage_enabled }`; the resolve is the colour attachment's `resolve_target` |
| WebGL2 limits | `Limits::downlevel_webgl2_defaults()`: no storage buffers or textures, no compute, `max_inter_stage_shader_variables: 15`, `max_vertex_buffer_array_stride: 255`, 16 KiB uniform blocks (`downlevel_defaults`) |
| Format features on WebGL2 | Without `Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`, `wgpu-core` validates a texture against `TextureFormat::guaranteed_format_features` — unless the adapter lacks `DownlevelFlags::WEBGPU_TEXTURE_FORMAT_SUPPORT` (WebGL2), when it asks the backend (`describe_format_features`, `device/resource.rs`). Ask the same: `adapter.get_texture_format_features(format)` there. On GLES `Rgba16Float` is a colour attachment only with `EXT_color_buffer_float` or `_half_float` (`gles/adapter.rs`, `half_float_renderable`); MSAA 4× is always listed |
| MSAA resolve | Draw into a texture of `sample_count: 4` (usage `RENDER_ATTACHMENT` alone will do), name a single-sampled one as the attachment's `resolve_target`, and `StoreOp::Discard` the samples; the depth attachment and the pipeline's `MultisampleState::count` must match the 4. `TextureFormatFeatureFlags::sample_count_supported(n)` and `MULTISAMPLE_RESOLVE` say whether a format can |
| Premultiplied blending | `BlendState::PREMULTIPLIED_ALPHA_BLENDING` is `One, OneMinusSrcAlpha` for colour and alpha; `ALPHA_BLENDING`'s alpha component is the same `One, OneMinusSrcAlpha`, so sprites blended over a transparent target come out premultiplied |
| WGSL uniformity on WebGPU | Chromium's Tint refuses `textureSample` (an implicit derivative) after a branch on a non-uniform value, an early `return` included, and the **whole module** is invalid — every entry point in it. naga accepts it, so native tests pass: sample first, then `select`. Found by `mixed3d.mjs` |
| `TextureView` equality | `TextureView` (and the other resources) implement `PartialEq`/`Hash` by identity (`impl_eq_ord_hash_proxy!`, `api/texture_view.rs`): comparing the views a bind group was made from tells a texture reloaded under its handle from the one bound |
| Alpha to coverage | `MultisampleState::alpha_to_coverage_enabled` with `count > 1`; GLES (WebGL2 included) enables `SAMPLE_ALPHA_TO_COVERAGE` per pipeline (`gles/queue.rs`). The output alpha is still written: sharpen it (`(α − cutoff) / fwidth(α) + ½`), and compute `fwidth` before any branch (Tint's uniformity) |
| `front_facing` | `@builtin(front_facing)` follows the pipeline's `front_face`: true for the faces a `Cw` pipeline treats as fronts, so one `select` serves both windings and no-cull pipelines |
| `Queue::write_buffer` ordering | Writes land before the next `submit`'s commands and after every earlier submit's: two writes to one buffer before one submit leave only the second for every draw of that submit |
| Uniform sizes on WebGL2 | Without `DownlevelFlags::BUFFER_BINDINGS_NOT_16_BYTE_ALIGNED` (GLES, WebGL2 included) a uniform binding's WGSL type must be a multiple of 16 bytes, checked at `create_render_pipeline`: a struct of one `f32` or `vec2` fails there and only there. `@align(16)` on the first member raises the struct's alignment, and so rounds its size, without moving a field; naga reports it as the struct type's `span` |
| WGSL module scope | naga's WGSL front end resolves module-scope names in any order (`front/wgsl/index.rs`), so a composer may put a user's source first and its errors carry the user's own line numbers |
| Checking bindings | `naga::GlobalVariable { name, space, binding: Option<ResourceBinding { group, binding }>, .. }`: a composed shader's bindings are checked against the pipeline layout's before `create_shader_module`, since a mismatch is a device error, not a returned one |
| Fragment uniformity | naga 30's validator skips WGSL's uniformity rule in the fragment stage (`DISABLE_UNIFORMITY_REQ_FOR_FRAGMENT_STAGE`, `valid/analyzer.rs`), so a native check cannot see what Tint refuses; `diagnostic(off, derivative_uniformity);` as a module's first line opts out on both |
| Error scopes | `device.push_error_scope(ErrorFilter::Validation)` answers an `ErrorScopeGuard`; `guard.pop()` a future of `Option<Error>`, ready at once on wgpu-core (`ready(..)`, `backend/wgpu_core.rs`), a JS promise on WebGPU — poll it with `Waker::noop()` each frame rather than block. Scopes are thread-local and popped in reverse order (a mismatch panics) |
| WebGPU errors | wgpu 30's WebGPU backend converts a browser error with `dyn_ref::<GpuValidationError>()`, which fails for Chrome's `GPUValidationError`s, and panics ("Unexpected error", `backend/webgpu.rs`, `Error::from_js`) — from a popped scope and from `on_uncaptured_error` alike. Read them through `Device::as_webgpu()` (the `GPUDevice`) with `js_sys::Reflect`: `pushErrorScope`, `popErrorScope`, `onuncapturederror`, each error's `message` |
| Uncaptured errors | Without `Device::on_uncaptured_error(Arc<dyn Fn(Error) + Send + Sync>)` an uncaptured error panics (`default_error_handler`); a lost device is not one — `set_device_lost_callback` hears it |
| Unset overrides | A WGSL `override` without a default and without a value in `PipelineCompilationOptions::constants` fails `create_render_pipeline` (a panic through the default handler); `naga::Module::overrides` lists them |
| Async readback | `Buffer::map_async(MapMode::Read, .., callback)` takes a range (`..` for all) and a `FnOnce(Result<(), BufferAsyncError>)`; call it after the `submit` that wrote the buffer, then `device.poll(PollType::Poll)` each frame — it never blocks — until the callback has run; `Buffer::get_mapped_range(..)` answers a `Result`. `CommandEncoder::map_buffer_on_submit` also exists in 30 (the 3D pick, stage 146) |
| Integer targets | `Rgba32Uint`, `Rg32Uint`, `R32Uint` and `R8Uint` are colour-renderable in the guaranteed format features (GLES 3.0 core: no MSAA, no blending); a fragment output may have more channels than its target (`check_texture_format`: the format's type must be a subtype of the output's), so one `vec4<u32>` output writes `Rgba32Uint` and `R8Uint` alike; a full-screen pass reads one as `texture_2d<u32>` (`TextureSampleType::Uint`) with `textureLoad` — no sampler. An integer varying needs `@interpolate(flat, either)` for WebGL2 (the ID pass, stage 146) |
| Integer readback on GL | `copy_texture_to_buffer` on the GL backend is `glReadPixels` with the format's own format/type (`wgpu-hal` gles/conv.rs, gles/queue.rs): `Rg32Uint` as `RG_INTEGER`, `Rgba32Uint` as `RGBA_INTEGER` / `UNSIGNED_INT`. GLES 3.0 §4.3.2 and WebGL2 guarantee only `RGBA_INTEGER` / `UNSIGNED_INT` for an unsigned integer buffer (the second, implementation-chosen pair may differ), so a target read back on WebGL2 is `Rgba32Uint` — the WebGPU guaranteed-features table (`COPY_SRC`) does not say this (stage 146) |
| GLSL ES 300 | `naga::back::glsl::Writer::new(out, &module, &info, &Options { version: Version::Embedded { version: 300, is_webgl: true }, writer_flags, binding_map, .. }, &PipelineOptions { shader_stage, entry_point, multiview: None }, BoundsCheckPolicies::default())` then `write()` — what wgpu's GL backend runs (`wgpu-hal/src/gles/device.rs`); it refuses `textureNumLevels` (`Features(TEXTURE_LEVELS)`) and `pack4x8unorm`. `glsl-out` is a naga feature wgpu turns on only with its GL backend |
| A readback that does not wait (stage 142) | `buffer.map_async(MapMode::Read, .., callback)` then, each later frame, `device.poll(PollType::Poll)` — non-blocking; the callback runs inside a poll on wgpu-core and from the event loop on WebGPU — and `buffer.get_mapped_range(..)`, a `Result<BufferView, MapRangeError>`, dropped before `unmap()`. A one-row `copy_texture_to_buffer` may leave `bytes_per_row` and `rows_per_image` `None` (8 bytes for one `Rgba16Float` texel) |
| `textureLoad` on a filterable binding | A `texture_2d<f32>` bound as `TextureSampleType::Float { filterable: true }` may be read by `textureLoad(t, coords, level)` with no sampler: the 1 × 1 exposure targets are read so by the tone curve and the adaptation, in non-uniform control flow too (only `textureSample` needs uniformity) |

When touching wgpu, read the vendored source under
`~/.cargo/registry/src/index.crates.io-*/wgpu-30.0.0/src/api/` or query Context7
rather than trusting a tutorial.

- `wgpu::naga` is re-exported (wgpu_core is in every build, WebGL2 included): `naga::front::wgsl::parse_str` and `naga::valid::Validator::new(ValidationFlags::all(), Capabilities::empty()).validate`, errors through `emit_to_string(source)` — synchronous shader checking, unlike `create_shader_module`, whose errors go to an error scope.
- A uniform buffer bound with `has_dynamic_offset: true` and `min_binding_size: None` takes per-draw offsets in `set_bind_group(2, group, &[offset])`; offsets must be multiples of `limits().min_uniform_buffer_offset_alignment` (256 on most adapters, WebGL2 included).

- A `wgpu::Buffer` is destroyed when its owner drops, even if a recorded command buffer not yet submitted names it: keep a per-frame mesh alive until after `queue.submit` (found by `Renderer::composite`).

### winit 0.30 on the web

| Thing | winit 0.30.13 (`src/platform/web.rs`, `platform_impl/web/`) |
| --- | --- |
| Run | `EventLoopExtWebSys::spawn_app(app)` returns at once; `run_app` throws to unwind |
| Canvas | `WindowAttributesExtWebSys::with_append(true)` appends it to `<body>`; focusable (tabindex) by default |
| Size | A requested inner size is written into the canvas's **style** and pins it; leave it out and size the canvas in CSS — a `ResizeObserver` sends `Resized` |
| Fullscreen | `Window::set_fullscreen(Some(Borderless(_) or Exclusive(_)))` both call the canvas's `requestFullscreen()` at once (`web_sys/fullscreen.rs`), its rejection swallowed: it works only with transient activation, a few seconds after a trusted key, click or touch — a request made at the end of the frame that saw one is in time. `fullscreen()` answers `Borderless(None)` or `None` from `document.fullscreenElement`; a canvas already the page's size sends no `Resized` on entering, so poll it. `MonitorHandle::video_modes` is always empty |
| Proxy | `EventLoop::create_proxy` only (not on `ActiveEventLoop`); the web proxy is an `mpsc::Sender<T>` plus a wake, so `T` need not be `Send` |

### egui 0.35 API notes

Same problem, same rule: read the source, not a tutorial.

| Thing | egui 0.35 |
| --- | --- |
| Frame | `Context::run` is gone; `Context::run_ui(input, \|ui\|)` hands out a root `Ui` |
| Glyph coverage | `FontsView::has_glyphs` / `Font::has_glyph` compare *faces*: every glyph in the face holding the replacement character reads as missing (`▶`, `⬛`, `💧` in the defaults). Read the fonts' character maps instead (`FontDefinitions::default().font_data`, `fontdue::Font::lookup_glyph_index`) |
| Panels | `SidePanel` and `TopBottomPanel` are merged into `Panel::{left,right,top,bottom}` |
| Panel host | `Panel::show` and `CentralPanel::show` take a `&mut Ui`, not a `&Context` |
| Panel size | `default_size`, not `default_width` / `default_height` |
| Menus | `MenuBar::new().ui(ui, …)`; close an open menu with `ui.close()` |
| Images | `ImageData` has only the `Color` variant; the `Font` one is gone |
| Widget input | `egui::Image` is inert unless given `.sense(Sense::drag())`; without it the `Response` reports no drag and no hover |
| Scroll | Read `InputState::smooth_scroll_delta`, not the raw one — a `ScrollArea` zeroes it once it has consumed it, which is what scopes the wheel to a panel |
| Pointer position | `Response::hover_pos` is in global screen points; subtract `response.rect.min` for widget-local ones |
| Shortcuts | `InputState::consume_shortcut` matches modifiers *logically* — extra Shift and Alt are ignored, so `Ctrl+Z`'s pattern also accepts `Ctrl+Shift+Z`. Test the most specific one first |
| Colour picker | `color_edit_button_*` edits inside a popup, so its own `Response` is never dragged or focused while the value moves. Its popup id is `ui.auto_id_with("popup")` read *before* the button is allocated; `auto_id_with` does not advance the counter, so the caller can read the same id and ask `Popup::is_id_open` |
| Context menu | `Response::context_menu(\|ui\| …)` opens on a secondary click; close it from inside with `ui.close()` |
| Strokes | `Painter::rect_stroke(rect, radius, stroke, StrokeKind)` takes a `StrokeKind` (`Inside`, `Middle`, `Outside`) |
| Angles | `ui.drag_angle(&mut radians)` edits radians shown as degrees, unwrapped, and marks the response changed only when the degrees moved |
| `DragValue` | bounds with `.range(a..=b)` (not `clamp_range`); `.speed`, `.suffix` as before. A range clamps the value *as shown*, edited or not; `.clamp_existing_to_range(false)` clamps only what the user drags or types (the animator's layer weight, stage 121) |
| Keyboard taken | `Context::egui_wants_keyboard_input()` is true while a text field has focus — the test for "nothing is being typed" |
| Mixed values | `DragValue::custom_formatter(\|_, _\| "—".into())` shows text in place of the number; focused, the text is selected whole, so typing replaces it. `Checkbox::new(..).indeterminate(true)` draws the half-ticked state (the value still toggles on click) |
| Conditional panel | A `Panel` drawn on some frames and not others shifts the automatic ids inside every root-level panel drawn after it, and egui logs `Widget rect … changed id between passes` on each frame it comes or goes. Put an occasional row inside a panel that is always drawn (prefab mode's row is in the toolbar's) |
| Colour spaces | `color_edit_button_rgb(&mut [f32; 3])` and `color_edit_button_rgba_unmultiplied(&mut [f32; 4])` take **linear** colour and show it in sRGB; `color_edit_button_srgb` takes sRGB bytes (`ui.rs`). A material's linear colours go through the first two |
| Ellipse | `egui::Shape::ellipse_stroke(center, radius: Vec2, stroke)` (epaint 0.35) draws an axis-aligned ellipse; the Network window's interest radius uses it, its map scaling each axis on its own |
| Numpad | egui has no numpad keys: egui-winit maps `KeyCode::Numpad1` and `Digit1` both to `Key::Num1` (`egui-winit` `key_from_key_code`, `Key::from_name`). The 3D view's numpad views are therefore the digit keys of either row — Blender's "emulate numpad", always on (stage 145) |
| Held buttons and drags | `Response::dragged_by(PointerButton::Middle \| Secondary)` and `drag_delta()` work for any button on an image sensed `click_and_drag`; a button held *still* is `InputState::pointer.button_down(button)`, which a drag test misses (the 3D view's fly chord, stage 145) |
| Where a drag began | `Response::drag_started_by(button)` fires a few points after the press (egui's drag threshold); the press itself is `InputState::pointer.press_origin()`, which the 3D gizmo hit-tests so the handle under the press is the one grabbed. `Response::is_pointer_button_down_on()` holds while the press that began on the widget is held, even dragged outside it, and is false once it is let go, wherever the pointer is: the 3D drag ends there (stage 147) |

### `cpal` 0.18 and `symphonia` 0.6 API notes

Both differ from most training data and from every tutorial written against
`cpal` 0.15 or `symphonia` 0.5.

| Thing | 0.18 / 0.6 |
| --- | --- |
| `cpal::SampleRate` | a `u32` type alias, not a newtype — `sample_rate: 48_000`, not `SampleRate(48_000)` |
| `build_output_stream` | takes `config: StreamConfig` **by value**, plus a trailing `timeout: Option<Duration>` |
| Starting a stream | `stream.play()` is required on every backend; before 0.18 some started themselves |
| Error type | one `cpal::Error` with an `ErrorKind`, in place of the old per-operation error enums |
| Picking a format | `default_output_config()` may not be `F32`; filter `supported_output_configs()` by `sample_format()` and take `try_with_standard_sample_rate()` |
| `symphonia` probe | `get_probe().probe(&hint, mss, fmt_opts, meta_opts)` returns the `FormatReader` directly, not a `ProbedFormat` with a `.format` field |
| Track selection | `reader.default_track(TrackType::Audio)`, which falls back to the first track with a known codec |
| Decoder | `get_codecs().make_audio_decoder(params.audio()?, &AudioDecoderOptions)` — audio codec params are a variant of `CodecParameters` now |
| End of stream | `next_packet()` returns `Ok(None)`; it is not an `IoError` of kind `UnexpectedEof` any more |
| Samples out | `decoded.copy_to_vec_interleaved(&mut vec)` **resizes** its destination, so decode into a scratch `Vec` and extend from it |
| `AudioSpec` | not `Copy`; read `rate()` and `channels().count()` rather than storing the spec |
| Seeking | `reader.seek(SeekMode::Accurate, SeekTo::Timestamp { ts: Timestamp::new(i64), track_id })` lands at or *before* the target; call `decoder.reset()` after it. `Timestamp`/`Duration` are newtypes (`.get()`), not bare integers |
| Packet timing | `packet.pts` is the presentation time of the packet's first *valid* frame; decoders trim encoder delay and padding themselves (`trim_start`/`trim_end`). WAV and Vorbis use a time base of one over the rate, so `pts` is a frame index |
| Vorbis after a reset | with gapless on (the default) the first packet decodes to nothing, so seek a little early and drop frames by `pts` |
| In-memory source | `io::Cursor<T>` is a `MediaSource` for any `T: AsRef<[u8]> + Send + Sync`, so `Cursor<Arc<[u8]>>` streams shared bytes without a copy per reader |
| Web | Without the `wasm-bindgen` feature cpal on `wasm32-unknown-unknown` has only the null host (no device). With it, the WebAudio host makes an `AudioContext` per stream and schedules buffers on timers; `play()` is `ctx.resume()`, which a browser honours only during a user gesture. `audioworklet` needs atomics (threads) |

### `fontdue` 0.9 notes

| Thing | 0.9.5 |
| --- | --- |
| `Layout` | does **not** kern, and `HorizontalAlign` does nothing without `max_width` — we lay out ourselves |
| Kerning | `Font::horizontal_kern_indexed(left, right, px) -> Option<f32>` |
| Bitmap | `rasterize_indexed(glyph, px) -> (Metrics, Vec<u8>)`: one coverage byte per pixel, rows from the top |
| `Metrics` | `xmin`/`ymin` are the bitmap's bottom-left from the pen on the baseline, y up |
| Errors | `Font::from_bytes` fails with a `&'static str`, not an error type |
| `Font` | `Clone`, not `Debug` |
| Glyph ids | `from_bytes` loads every glyph `cmap` reaches **and**, with `FontSettings::load_substitutions` (default `true`), every glyph a GSUB single/multiple/alternate/ligature/reverse-chain lookup produces — so ids a shaper hands out rasterize; an id it never loaded rasterizes empty |
| Data | `from_bytes` copies the bytes; the shaper keeps its own `Arc<[u8]>` beside it |

### `rustybuzz` 0.20, `unicode-bidi` 0.3, `unicode-linebreak` 0.1 notes

| Thing | Version notes |
| --- | --- |
| Face | `rustybuzz::Face::from_slice(&bytes, 0) -> Option<Face<'_>>` borrows the bytes, so it is made per layout, not stored; it derefs to `ttf_parser::Face` (`glyph_index(char)`) |
| Buffer | `UnicodeBuffer::add(char, cluster)` — our clusters are byte offsets into the whole string; `set_pre_context` / `set_post_context` (5 chars) for joining across a run edge, the post context **after** the `add`s (`add` clears it) |
| Shape | `rustybuzz::shape(&face, &[], buffer) -> GlyphBuffer`; `glyph_infos()[i].glyph_id` (u32, ≤ u16::MAX), `.cluster`; `glyph_positions()` in font units — scale by `px / units_per_em()` |
| Direction | a right-to-left buffer comes back in **visual** order (clusters descending); we reverse to logical and let the bidi reorder turn it back |
| Script | `Script::from_iso15924_tag(ttf_parser::Tag::from_bytes(b"Arab"))`; `unicode_script::Script::short_name()` gives the tag |
| Bidi | `ParagraphBidiInfo::new(text, None)` (auto direction): `levels` per **byte**, `reordered_levels(line)` applies L1 to a line, `reorder_visual(&levels)` gives visual indices — usable on glyph levels as well as characters |
| Line breaks | `unicode_linebreak::linebreaks(s)` yields `(byte, Allowed \| Mandatory)`: a line may end *before* that byte; the end of the text is always `Mandatory` |

### `gilrs` 0.11 notes

| Thing | 0.11.2 |
| --- | --- |
| Names | `Button::LeftTrigger` is the **bumper**; `LeftTrigger2` is the analog trigger |
| Events | `next_event()` never blocks; `EventType::{ButtonPressed, ButtonReleased, ButtonChanged(_, value, _), AxisChanged(_, value, _), Connected, Disconnected, …}` — `#[non_exhaustive]`, so match with `_` |
| Ids | `GamepadId` → `usize::from(id)`; stable for a pad while connected, reused by UUID on reconnect |
| Errors | `Gilrs::new()` returns `Error::NotImplemented(dummy)` on unsupported platforms — usable, but we just skip pads |
| Filters | default filters apply a small stick dead zone and axis-to-button thresholds before we see values |

### `std::net::UdpSocket` broadcast notes

| Thing | std (Rust 1.9x) |
| --- | --- |
| Sending to `255.255.255.255` | needs `set_broadcast(true)` first, else `EACCES` (Linux) / `WSAEACCES` |
| Receiving a broadcast | a socket bound to `0.0.0.0:port` gets them with no option set (Linux, Windows, macOS); one bound to `127.0.0.1` does not |
| No route | in a container or VPN with no broadcast route `send_to` fails (`ENETUNREACH`): log it, probe named addresses instead |
| One port, one socket | std sets no `SO_REUSEADDR`/`SO_REUSEPORT`: a second bind of the probe port on a machine fails with `AddrInUse` |
| An oversized datagram | `recv_from` into a buffer one byte longer than the largest wanted: a read that fills it was something else (truncated silently on Unix, `WSAEMSGSIZE` on Windows) |

### `tungstenite` 0.30 notes

| Thing | 0.30.0 |
| --- | --- |
| `WebSocketConfig` | `#[non_exhaustive]`: build it from `default()` with the setters (`max_message_size(Some(n))`, `max_frame_size`, `write_buffer_size`, `max_write_buffer_size`, `read_buffer_size`); `max_write_buffer_size` must exceed `write_buffer_size` or it panics |
| Defaults | 64 MiB messages, 16 MiB frames, unlimited write buffer: far too trusting for a game server — set all three |
| Non-blocking accept | `accept_with_config(stream, Some(config))` on a non-blocking stream returns `Err(HandshakeError::Interrupted(mid))`; keep `mid` and call `mid.handshake()` again later. Types: `handshake::{MidHandshake, HandshakeError}`, `handshake::server::{ServerHandshake, NoCallback}` |
| Client over our own stream | `client::client_with_config(url, stream, config)`; `&str`/`String` are `IntoClientRequest` without the `url` feature |
| `send` | write + flush. `Err(Io(WouldBlock))` means the frame **is** buffered — flush later, do not resend. `Err(WriteBufferFull(msg))` means it was not |
| `read` | `Err(Io(WouldBlock))` when nothing complete is in; partial frames are kept inside. Pings are answered on the next read/write/flush |
| `Message::Binary` | holds a `bytes::Bytes`; `Message::binary(vec)` builds one |
| Over-long message | `Err(Capacity(..))` from `read`: treat as the end of that stream |
| Closing a stream | `close(None)` only queues the close frame. Dropping the `TcpStream` with the peer's bytes unread makes the OS send a reset, and **Windows discards what the peer had not read yet** (Linux keeps it) — a kick's reason lost. `WebSocketServer::close` keeps the stream, draining its input, until the peer answers the close or `CLOSE_TIMEOUT` (2 s); pinned by `tests/sockets.rs` on the Windows CI job |

### `postcard` 1.2 notes

| Thing | 1.2.0 |
| --- | --- |
| Features | `default` pulls `heapless`; `default-features = false, features = ["alloc"]` is enough for `to_allocvec` |
| Decode | `from_bytes` ignores trailing bytes; `take_from_bytes` returns them — check they are empty for "one message is one value" |
| Untrusted lengths | a sequence's `size_hint` is `None` when its claimed length exceeds the bytes left, so serde preallocates nothing for a lying length |
| `Error` | `#[non_exhaustive]`, `Clone + Eq`; `DeserializeBadEncoding` is the generic "not well encoded" |

### `image` 0.25 notes

| Thing | 0.25.10 |
| --- | --- |
| `HdrDecoder::new` reads the header only (stage 141) | `with_strictness` reads the signature, the attribute lines and the dimensions line, then returns (`codecs/hdr/decoder.rs`): `dimensions()` is known before a pixel is decoded, so a too-large file is refused there. `read_image(self, buf: &mut [u8])` asserts `buf.len() == total_bytes()` and writes `Rgb32F` texels in native byte order (`bytemuck::cast_slice` of `[f32; 3]`), so it can write straight into a `Vec<[f32; 3]>` through `bytemuck::cast_slice_mut` |

### `ron` 0.12 notes

| Thing | 0.12.2 |
| --- | --- |
| Untyped numbers are quadratic (**fixed in 0.12.3**, which the workspace pins since stage 108: the search is bounded to the number's own characters) | Reading a number through `deserialize_any` — every number inside a `RawValue`, so every number of a scene file's components — calls `Parser::next_bytes_is_float`, which runs `src()[skip..].find("..")` over **the whole rest of the input** to rule out a range operator. With no `..` ahead (the usual case) each number scans to the end of the file: a scene's parse is O(numbers × bytes). Measured (stage 107): 250 entities 80 ms, 500 entities 310 ms, 1 000 entities 1.5 s, 2 000 entities 6 s. Typed fields (`f32` into a struct) go through `float()` and do not scan |
| `ron::Value` loses names | `deserialize_any` reads `Box(half_extents: ..)` as an anonymous struct: the struct and variant names are dropped, so a `Value` written back no longer reads as the enum. To edit a value field by field, record the type's own `Serialize` calls (`serial_tree`) instead |
| `#[serde(alias)]` on an enum variant (0.12.3) | A unit variant read by RON accepts its alias as well as its name, and writes only its name: the clip properties renamed in stage 132 read the 0.4 spelling (`Property` tests pin it) |
| `RawValue` whitespace (0.12.3) | Non-comment whitespace around a nested `RawValue` is trimmed when it is read, so a pretty-printed file read and written again no longer grows blank space around unknown components |

### `gltf` 1.4 and `bevy_mikktspace` 1.0 notes

| Thing | `gltf` 1.4.1 / `bevy_mikktspace` 1.0.0 |
| --- | --- |
| Features | `default = [import, utils, names]`; `import` pulls `image`, base64 0.13 and `urlencoding` and reads files. The workspace takes `default-features = false` with `names` and the four `KHR_*` it reads, and not `utils` (below) |
| Parsing | `Gltf::from_slice_without_validation(bytes)` → `Gltf { document, blob }`; `Document::from_json(document.into_json())` validates (`Document::validate` is `pub(crate)`). Validation refuses any `extensionsRequired` not in `gltf_json::extensions::ENABLED_EXTENSIONS` — the enabled `KHR_*` features — as `Unsupported` |
| GLB header | `Glb::from_slice` computes `header.length as usize - 12` unchecked: check `length >= 12` first |
| `utils` reader | `accessor::util::Iter::new` computes `stride * (count - 1) + size` unchecked (`count` 0 underflows) and `debug_assert`s the stride; it does bound the final slice with `get` |
| Wrapper `unwrap`s | `Texture::source`, `Light::kind` (a spot's `spot`), `Document::default_scene`, `Children` — sound only after validation (`light_validate_hook` requires `spot` for a spot) |
| Accessor numbers | `count`, `offset`, view `offset`/`length` are `USize64` cast `as usize` (truncating on wasm32); a view's `byteStride` 0 reads as none |
| `Transform::decomposed` | Divides by the scale's magnitude: a zero-scale matrix yields a NaN rotation |
| `bevy_mikktspace` | No dependencies, `#![forbid(unsafe_code)]`, builds on 1.0.0 (docs.rs failed to). `Geometry` (faces, positions, normals, `tex_coord`, `set_tangent(Option<TangentSpace>, face, vert)`); `generate_tangents(&mut g)`; `TangentSpace::tangent_encoded()` is `[x, y, z, ±1]`. `GenerateTangentSpaceError` has no variants. V is measured upward |

### `glam` 0.33 projection notes

| Thing | glam 0.33.3 (`src/camera/rh/proj.rs`) |
| --- | --- |
| Where projections live | `glam::camera::rh::proj::{opengl, directx, vulkan}`; wgpu's NDC (Z in `[0, 1]`, Y up) is **`directx`** — what `View2D` already uses for its orthographic matrix |
| Reversed-Z perspective | `directx::perspective_infinite_reverse(vertical_fov, aspect_ratio, near)`: depth 1 at `near`, 0 at infinity — pair with `CompareFunction::GreaterEqual` and a depth clear of 0 |
| Reversed, finite | No named variant: swap the planes — `directx::perspective(fov, aspect, far, near)`, `directx::orthographic(l, r, b, t, far, near)`; glam asserts only that both are positive (`glam_assert`) |
| View matrices | `glam::camera::rh::view::look_to_mat4(eye, dir, up)` and `look_to_quat`; the `lh` module mirrors them |
| Quaternions (stage 133) | `Quat::look_to_rh`/`look_at_rh` are `#[deprecated]` since 0.33.1 (for the view-space `camera::rh::view::look_to_quat`, the inverse of an entity's rotation); an entity facing −Z at a target is `Quat::from_mat3(&Mat3::from_cols(right, up, −forward))`. `Quat::is_normalized` is `Vec4::is_normalized`: `|len² − 1| ≤ 2e-4` (its doc says 1e-6). `EulerRot::YXZ` is intrinsic: `from_euler(YXZ, y, x, z)` = `Ry · Rx · Rz`, and `to_euler(YXZ)` answers `(y, x, z)` |
| Slerp and angles (stage 134) | `Quat::slerp` takes the short way by negating `end` when `dot < 0` (so `slerp(a, b, 1)` can be `−b`), falls back to a normalised lerp above `dot > 1 − ε`, and is not bit-exact at `s = 0` or `1`; `slerp_long` keeps the direction. `Quat::lerp` aligns the hemisphere too. `angle_between` is `2·acos(|dot|)`, about 10⁻³ rad off near zero in `f32` — tests measure `2·asin(|(a·b⁻¹).xyz|)`. `Quat` is `#[repr(transparent)]` over `__m128` on SSE2: 16-byte aligned, so an enum holding one is too (`keyframes::Value` is 32 bytes) |
| Affine decomposition | `Affine3A::to_scale_rotation_translation` only `glam_assert`s a non-zero determinant: with the assert off, a zero scale gives a NaN rotation, so a caller checks `matrix3.determinant()` first; the x scale takes the determinant's sign |
| Parry | `parry3d` 0.31 needs `glamx ^0.3`, which needs `glam ^0.33.7`. The workspace's `glam = "0.33.3"` is a caret requirement, so the lock resolves the newest 0.33 by itself; writing `0.33.7` documents the floor. glam 0.34 exists: the workspace moves when parry does. Leave parry's `enhanced-determinism` off (it enables glam `scalar-math` everywhere) |

### `parry3d` 0.31 notes (stage 148)

| Thing | parry3d 0.31.1 |
| --- | --- |
| Math types | `parry3d::math::Vector` is glam's `Vec3`; `Pose` is glamx's `Pose3 { rotation: Quat, translation: Vec3 }`: `Pose::from_parts(t, r)`, `Pose::IDENTITY`, `a.inv_mul(&b)` (`a⁻¹·b`), `pose * point` |
| Features | `default-features = false, features = ["required-features", "std", "alloc"]` leaves out `spade` and `enhanced-determinism`; both build for `wasm32-unknown-unknown` |
| Shapes | `SharedShape::{ball, cuboid, capsule_y, cylinder, convex_hull, trimesh_with_flags}`; `convex_hull` answers `None` for points with no volume; `TriMeshFlags::FIX_INTERNAL_EDGES` bends a mesh's contact normals so a body sliding over a shared edge does not catch |
| Manifolds | `DefaultQueryDispatcher` through the `PersistentQueryDispatcher` trait: `contact_manifolds(&pos12, g1, g2, prediction, &mut Vec<ContactManifold<(), ()>>, &mut Option<ContactManifoldsWorkspace>)`, `Err` for an unsupported pair (mesh–mesh). Keep the vector and the workspace per pair across steps. A manifold: `local_n1` (in shape 1's frame), `points` (`local_p1`, `local_p2`, `dist`, `fid1`/`fid2` as `PackedFeatureId(u32)`), `subshape1`/`subshape2`, and `subshape_poses` when a point's frame is a triangle's, not the shape's |
| Bounds and mass | `shape.compute_aabb(&pose)`; `BoundingVolume::loosened` (import the trait); `shape.mass_properties(density)` → `MassProperties { local_com, inv_mass, inv_principal_inertia, principal_inertia_local_frame }`, `mass()` |
