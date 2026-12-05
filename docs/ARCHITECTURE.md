# Architecture

Principles, layers, crate boundaries and the frame, then an index of the
decisions behind them (`docs/decisions/`) and of the API notes per library
(`docs/api-notes/`).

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

## 3D, in short

3D is a second subsystem beside 2D, in the same engine and the same
`World` — Godot's shape, not 2D drawn through a 3D path with z = 0. The
whole design is [3D: a parallel subsystem](decisions/3d-overview.md).

- **Shared**, one of each: the ECS, scenes, prefabs and the component
  registry, assets and hot reload, the editor shell, audio, input,
  networking and replication, keyframes and the animator, UI, and the marks
  with no geometry in them (`PhysicsMaterial`, `CollisionLayers`, `Sensor`).
- **Separate**, one per dimension: `Transform2D`/`Transform3D`,
  `Camera2D`/`Camera3D`, the 2D painter's-order pass and the 3D
  depth-tested pass, 2D and 3D physics, lights and the editor's scene view.
  A component with a twin is named `…2D`/`…3D`.
- **The 3D world**: Y up, right-handed, forward −Z, one unit a metre
  (glTF's convention).
- **Crates**: no crate per dimension where the boundary is not real — the
  3D pass lives in `fanalor-render`, 3D components in `fanalor-scene`. Two
  new ones: `fanalor-gltf` (owns `gltf`, `bevy_mikktspace`) and
  `fanalor-physics3d` (owns `parry3d`); `fanalor-physics` became
  `fanalor-physics2d`.
- **One frame**: shots by camera priority, 3D before 2D at a tie; a shot
  over one of the other dimension is an overlay; the HUD last.

Built so far: stages 132–149, each with its decision below.

## Index

The design record is split by kind. Each entry below is one file; its
`#` title is the heading it had when this file held everything.

### 3D

- [3D: a parallel subsystem (stage 132+)](decisions/3d-overview.md)

### Decisions

File names are `NNN-slug.md`: `NNN` is the stage the title names
(130, 132–149); a decision whose title names no stage is `dNNN-slug.md`,
d001–d153 in the order this file held them. A new decision takes its
stage's number, or the next `dNNN` if it belongs to no stage, and gets
its line here, in order.

- [No ECS crate (`hecs`, `bevy_ecs`, …)](decisions/d001-no-ecs-crate-hecs-bevy-ecs.md)
- [`glam` instead of a `fanalor-math` crate](decisions/d002-glam-instead-of-a-fanalor-math-crate.md)
- [`egui` for the editor UI, with our own wgpu backend](decisions/d003-egui-for-the-editor-ui-with-our-own-wgpu-backend.md)
- [The editor owns the editor camera](decisions/d004-the-editor-owns-the-editor-camera.md)
- [wgpu over raw Vulkan or OpenGL](decisions/d005-wgpu-over-raw-vulkan-or-opengl.md)
- [Draw order is a sort key on the sprite, not a Z](decisions/d006-draw-order-is-a-sort-key-on-the-sprite-not-a-z.md)
- [When 3D arrives: one world, two render paths](decisions/d007-when-3d-arrives-one-world-two-render-paths.md)
- [3D is a parallel subsystem in the one world; names come in pairs](decisions/d008-3d-is-a-parallel-subsystem-in-the-one-world.md)
- [Scenes are RON, and unknown components survive](decisions/d009-scenes-are-ron-and-unknown-components-survive.md)
- [A scene save replaces the file or leaves it alone](decisions/d010-a-scene-save-replaces-the-file-or-leaves-it.md)
- [An asset is named by its path, and a bad name draws magenta](decisions/d011-an-asset-is-named-by-its-path-and-a-bad-name.md)
- [Sprites carry a path and a handle, and batch by contiguous runs](decisions/d012-sprites-carry-a-path-and-a-handle-and-batch-by.md)
- [The asset root is resolved, never assumed](decisions/d013-the-asset-root-is-resolved-never-assumed.md)
- [Sprite indices are `u32`](decisions/d014-sprite-indices-are-u32.md)
- [Headless test scaffolding lives in `fanalor-testkit`](decisions/d015-headless-test-scaffolding-lives-in-fanalor.md)
- [Hot reload swaps contents under a stable handle](decisions/d016-hot-reload-swaps-contents-under-a-stable-handle.md)
- [The asset watcher is opt-in and filters by extension](decisions/d017-the-asset-watcher-is-opt-in-and-filters-by.md)
- [A line is a quad the shader widens](decisions/d018-a-line-is-a-quad-the-shader-widens.md)
- [The gizmo is a persistent tool, and it hit-tests in screen space](decisions/d019-the-gizmo-is-a-persistent-tool-and-it-hit-tests.md)
- [Three tools, one gizmo, and the camera gave up its bare keys](decisions/d020-three-tools-one-gizmo-and-the-camera-gave-up-its.md)
- [Physics is in-house, and its components live in `fanalor-scene`](decisions/d021-physics-is-in-house-and-its-components-live-in.md)
- [A fixed step, semi-implicit integration and inverse mass](decisions/d022-a-fixed-step-semi-implicit-integration-and.md)
- [The broad phase was O(n²), and detection shipped before resolution](decisions/d023-the-broad-phase-was-o-n-and-detection-shipped.md)
- [The solver is TGS Soft: sub-step, relax, then restitution](decisions/d024-the-solver-is-tgs-soft-sub-step-relax-then.md)
- [Warm starting, and the pair is what persists](decisions/d025-warm-starting-and-the-pair-is-what-persists.md)
- [`PhysicsMaterial` is a component, mixed at the contact](decisions/d026-physicsmaterial-is-a-component-mixed-at-the.md)
- [A contact is a manifold, and box–box is SAT with a flip bias](decisions/d027-a-contact-is-a-manifold-and-box-box-is-sat-with.md)
- [Rotation: inertia is derived at gather, not stored](decisions/d028-rotation-inertia-is-derived-at-gather-not-stored.md)
- [Anchors, split masses, and friction on anchors that do not move](decisions/d029-anchors-split-masses-and-friction-on-anchors.md)
- [Play mode restores a snapshot, and core gets a switch rather than a mode](decisions/d030-play-mode-restores-a-snapshot-and-core-gets-a.md)
- [A fixed step is expressible on its own, and a reset clears the debt](decisions/d031-a-fixed-step-is-expressible-on-its-own-and-a.md)
- [Undo holds serialized records of the entities an action touched](decisions/d032-undo-holds-serialized-records-of-the-entities-an.md)
- [The `before` side is captured at the top of the frame](decisions/d033-the-before-side-is-captured-at-the-top-of-the.md)
- [A capture that fails clears the history](decisions/d034-a-capture-that-fails-clears-the-history.md)
- [The hierarchy is a link on the child, stored by identity](decisions/d035-the-hierarchy-is-a-link-on-the-child-stored-by.md)
- [A transform is local, and the composed one is computed per frame](decisions/d036-a-transform-is-local-and-the-composed-one-is.md)
- [Physics and parenting are exclusive, for now](decisions/d037-physics-and-parenting-are-exclusive-for-now.md)
- [Deleting a parent deletes its children](decisions/d038-deleting-a-parent-deletes-its-children.md)
- [The asset browser is a dock, and a drop is the placement](decisions/d039-the-asset-browser-is-a-dock-and-a-drop-is-the.md)
- [A thumbnail is registered before the layout, and sampled raw](decisions/d040-a-thumbnail-is-registered-before-the-layout-and.md)
- [A game camera is a component, and the viewport picks which camera it shows](decisions/d041-a-game-camera-is-a-component-and-the-viewport.md)
- [The player is a second binary, and the command line is what a build is told](decisions/d042-the-player-is-a-second-binary-and-the-command.md)
- [The game gets two ticks, and they run before the steps](decisions/d043-the-game-gets-two-ticks-and-they-run-before-the.md)
- [A collider carries two masks, a sensor is a mark, events are a stream](decisions/d044-a-collider-carries-two-masks-a-sensor-is-a-mark.md)
- [A sheet is a slicing, a sprite is an index into it](decisions/d045-a-sheet-is-a-slicing-a-sprite-is-an-index-into.md)
- [The mixer is ours; `cpal` is a device and `symphonia` a decoder](decisions/d046-the-mixer-is-ours-cpal-is-a-device-and-symphonia.md)
- [Buses are names in code, every gain is a ramp, and a reload needs no message](decisions/d047-buses-are-names-in-code-every-gain-is-a-ramp-and.md)
- [A prefab is a scene file, and an instance forgets it](decisions/d048-a-prefab-is-a-scene-file-and-an-instance-forgets.md)
- [The instance link, and authoring prefabs in the editor](decisions/d049-the-instance-link-and-authoring-prefabs-in-the.md)
- [A tilemap layer is one entity, its chunks live inside it](decisions/d050-a-tilemap-layer-is-one-entity-its-chunks-live.md)
- [A solid layer's tiles become generated static boxes](decisions/d051-a-solid-layers-tiles-become-generated-static.md)
- [Painting is a viewport mode while a layer is selected](decisions/d052-painting-is-a-viewport-mode-while-a-layer-is.md)
- [Text is quads in the sprite batch, from one glyph atlas per font](decisions/d053-text-is-quads-in-the-sprite-batch-from-one-glyph.md)
- [Screen-space UI is a `UiRect`, drawn in a second pass in pixels](decisions/d054-screen-space-ui-is-a-uirect-drawn-in-a-second.md)
- [Input actions are a map file, evaluated into `Input` once per frame](decisions/d055-input-actions-are-a-map-file-evaluated-into.md)
- [Gamepads are bindings, merged across pads, analog through a dead zone](decisions/d056-gamepads-are-bindings-merged-across-pads-analog.md)
- [The broad phase is sweep-and-prune, and settled islands sleep](decisions/d057-the-broad-phase-is-sweep-and-prune-and-settled.md)
- [A build is a manifest, and `cargo xtask dist` packages it](decisions/d058-a-build-is-a-manifest-and-cargo-xtask-dist.md)
- [A tick changes scene by asking, and the loop does it at the end of the frame](decisions/d059-a-tick-changes-scene-by-asking-and-the-loop-does.md)
- [A save is the game's own type in a named slot, in a per-user folder](decisions/d060-a-save-is-the-games-own-type-in-a-named-slot-in.md)
- [Parallax is a draw-time displacement, seen from the drawing camera](decisions/d061-parallax-is-a-draw-time-displacement-seen-from.md)
- [The batch draws what the camera sees, chunk by chunk for tilemaps](decisions/d062-the-batch-draws-what-the-camera-sees-chunk-by.md)
- [Colour alpha reaches the blend, and particles are quads in the batch](decisions/d063-colour-alpha-reaches-the-blend-and-particles-are.md)
- [Buttons take the pointer and the focus, and the tick reads the clicks](decisions/d064-buttons-take-the-pointer-and-the-focus-and-the.md)
- [A build can ship a game's own binary instead of the player](decisions/d065-a-build-can-ship-a-games-own-binary-instead-of.md)
- [Animated tiles are keyed by the frame they replace](decisions/d066-animated-tiles-are-keyed-by-the-frame-they.md)
- [Auto-tiling is a 16-frame terrain per layer, re-picked around each edit](decisions/d067-auto-tiling-is-a-16-frame-terrain-per-layer-re.md)
- [Sorting layers are named bands above `sort_order`](decisions/d068-sorting-layers-are-named-bands-above-sort-order.md)
- [Post-processing is one graded pass between the world and the HUD](decisions/d069-post-processing-is-one-graded-pass-between-the.md)
- [Tilemap chunks are cached between frames, and so is the batch](decisions/d070-tilemap-chunks-are-cached-between-frames-and-so.md)
- [GPU particles: the CPU counts births, the GPU does the particles](decisions/d071-gpu-particles-the-cpu-counts-births-the-gpu-does.md)
- [A job pool of our own, and the batch's first use of it](decisions/d072-a-job-pool-of-our-own-and-the-batchs-first-use.md)
- [The frame's post chain is a render graph; bloom is its first chain](decisions/d073-the-frames-post-chain-is-a-render-graph-bloom-is.md)
- [Particles hit the scene's colliders, swept, the same on CPU and GPU](decisions/d074-particles-hit-the-scenes-colliders-swept-the.md)
- [2D lights are a light map in the render graph, multiplied into the scene](decisions/d075-2d-lights-are-a-light-map-in-the-render-graph.md)
- [2D shadows are a polar distance map per light, nearest edge by `Min`](decisions/d076-2d-shadows-are-a-polar-distance-map-per-light.md)
- [A shadow shape is edited as a viewport mode, in the entity's space](decisions/d077-a-shadow-shape-is-edited-as-a-viewport-mode-in.md)
- [A spot light is a point light with a cone, aimed by its entity](decisions/d078-a-spot-light-is-a-point-light-with-a-cone-aimed.md)
- [Normal maps are a second pass over the batch, read by lights with a height](decisions/d079-normal-maps-are-a-second-pass-over-the-batch.md)
- [Light layers are bits, drawn into an inverted buffer the lights test](decisions/d080-light-layers-are-bits-drawn-into-an-inverted.md)
- [A sprite's silhouette is traced on the CPU into ordinary occluders](decisions/d081-a-sprites-silhouette-is-traced-on-the-cpu-into.md)
- [A light is culled by what it reaches, a spot light by its sector](decisions/d082-a-light-is-culled-by-what-it-reaches-a-spot.md)
- [A global light adds to the ambient, for the pixels of its layers](decisions/d083-a-global-light-adds-to-the-ambient-for-the.md)
- [A light's cookie is an image over its reach, bound as the fourth group](decisions/d084-a-lights-cookie-is-an-image-over-its-reach-bound.md)
- [The selection is an ordered set, the last picked its primary](decisions/d085-the-selection-is-an-ordered-set-the-last-picked.md)
- [An instance follows its file, but for what it overrides](decisions/d086-an-instance-follows-its-file-but-for-what-it.md)
- [Joints are solved as Box2D v3 solves them, inside every sub-step](decisions/d087-joints-are-solved-as-box2d-v3-solves-them-inside.md)
- [Property animation is clips of eased keys, bound by name from a player](decisions/d088-property-animation-is-clips-of-eased-keys-bound.md)
- [Characters are cast and slid, not simulated](decisions/d089-characters-are-cast-and-slid-not-simulated.md)
- [Every shape is a hull grown by a radius; boxes and circles keep fast paths](decisions/d090-every-shape-is-a-hull-grown-by-a-radius-boxes.md)
- [A fast body is stopped ahead of the solve, and swept after it](decisions/d091-a-fast-body-is-stopped-ahead-of-the-solve-and.md)
- [One-way colliders remember what they let through; floors carry by pose](decisions/d092-one-way-colliders-remember-what-they-let-through.md)
- [A camera rig is two components, and references go through the registry](decisions/d093-a-camera-rig-is-two-components-and-references-go.md)
- [A state machine chooses the clip; the player plays it](decisions/d094-a-state-machine-chooses-the-clip-the-player.md)
- [Navigation is a grid baked from colliders, in a crate of its own](decisions/d095-navigation-is-a-grid-baked-from-colliders-in-a.md)
- [Components are reachable by name, with templates](decisions/d096-components-are-reachable-by-name-with-templates.md)
- [A headless session is the player without a window](decisions/d097-a-headless-session-is-the-player-without-a.md)
- [A screenshot is the editor's viewport draw, offscreen and read back](decisions/d098-a-screenshot-is-the-editors-viewport-draw.md)
- [Logs are kept in a ring a run can read back](decisions/d099-logs-are-kept-in-a-ring-a-run-can-read-back.md)
- [The MCP server works on files, through the engine's own formats](decisions/d100-the-mcp-server-works-on-files-through-the.md)
- [The editor opens any scene, and knows when it has unsaved changes](decisions/d101-the-editor-opens-any-scene-and-knows-when-it-has.md)
- [The profiler records scopes per thread, and summarises them as a tree](decisions/d102-the-profiler-records-scopes-per-thread-and.md)
- [The engine builds for the web; every asset read goes through one funnel](decisions/d103-the-engine-builds-for-the-web-every-asset-read.md)
- [A scene runs in a browser: one pack, an awaited renderer, an sRGB view](decisions/d104-a-scene-runs-in-a-browser-one-pack-an-awaited.md)
- [In the browser, sound waits for a gesture and any game starts from its pack](decisions/d105-in-the-browser-sound-waits-for-a-gesture-and-any.md)
- [A web build is a folder of four files, made by `cargo xtask dist --web`](decisions/d106-a-web-build-is-a-folder-of-four-files-made-by.md)
- [A running editor is driven through a bridge, not by speaking MCP](decisions/d107-a-running-editor-is-driven-through-a-bridge-not.md)
- [The game is a crate the editor loads; its stamp decides whether it may](decisions/d108-the-game-is-a-crate-the-editor-loads-its-stamp.md)
- [A changed game is rebuilt and swapped in mid-play, through the registries](decisions/d109-a-changed-game-is-rebuilt-and-swapped-in-mid.md)
- [A new game is a crate in the engine's workspace, made from a template](decisions/d110-a-new-game-is-a-crate-in-the-engines-workspace.md)
- [UI images are sprites; panels 9-slice and stack their children](decisions/d111-ui-images-are-sprites-panels-9-slice-and-stack.md)
- [Sliders, toggles, text fields and scrolls share the buttons' focus](decisions/d112-sliders-toggles-text-fields-and-scrolls-share.md)
- [Text wraps at a width; keyed texts read the current language's table](decisions/d113-text-wraps-at-a-width-keyed-texts-read-the.md)
- [Tweens and timers are asked for in the tick and asked about after](decisions/d114-tweens-and-timers-are-asked-for-in-the-tick-and.md)
- [A sprite material is a WGSL fragment function and its uniforms](decisions/d115-a-sprite-material-is-a-wgsl-fragment-function.md)
- [Several cameras draw a frame; one can draw into a texture](decisions/d116-several-cameras-draw-a-frame-one-can-draw-into-a.md)
- [The editor snaps to a grid, shows its log, and edits project settings](decisions/d117-the-editor-snaps-to-a-grid-shows-its-log-and.md)
- [Touches are pointers; a virtual stick is a binding](decisions/d118-touches-are-pointers-a-virtual-stick-is-a.md)
- [The guide is checked by running it; every public item is documented](decisions/d119-the-guide-is-checked-by-running-it-every-public.md)
- [Rebound controls are saved through the saves storage](decisions/d120-rebound-controls-are-saved-through-the-saves.md)
- [A game's window requests are carried out between frames](decisions/d121-a-games-window-requests-are-carried-out-between.md)
- [The options screen is a prefab the engine's code fills by name](decisions/d122-the-options-screen-is-a-prefab-the-engines-code.md)
- [A long clip is streamed by its settings file, and music cross-fades at equal power](decisions/d123-a-long-clip-is-streamed-by-its-settings-file-and.md)
- [Buses carry effects in order, laid out by `default.buses.ron`](decisions/d124-buses-carry-effects-in-order-laid-out-by-default.md)
- [The network is a polled datagram transport, written in-house](decisions/d125-the-network-is-a-polled-datagram-transport.md)
- [A connection is a stateless handshake, packet acks and per-channel windows](decisions/d126-a-connection-is-a-stateless-handshake-packet.md)
- [A server is the headless game plus sockets; a listen server is a flag](decisions/d127-a-server-is-the-headless-game-plus-sockets-a.md)
- [A folder packs into one sheet; a region keeps its index by its name](decisions/d128-a-folder-packs-into-one-sheet-a-region-keeps-its.md)
- [The Atlas Editor edits the file, with an undo history of its own](decisions/d129-the-atlas-editor-edits-the-file-with-an-undo.md)
- [The brush paints a stamp: picked off the palette or the map, turned whole](decisions/d130-the-brush-paints-a-stamp-picked-off-the-palette.md)
- [A tile collides with its frame's shape and carries values a game reads](decisions/d131-a-tile-collides-with-its-frames-shape-and.md)
- [A prefab is edited on its own while the scene waits; search is Unity's `t:`](decisions/d132-a-prefab-is-edited-on-its-own-while-the-scene.md)
- [Text is shaped by run, and a missing glyph falls back to the next font](decisions/d133-text-is-shaped-by-run-and-a-missing-glyph-falls.md)
- [Lines break at UAX #14 opportunities and read in bidi order; arrows move visually](decisions/d134-lines-break-at-uax-14-opportunities-and-read-in.md)
- [Rich text is inline tags parsed into spans the layout sets as one paragraph](decisions/d135-rich-text-is-inline-tags-parsed-into-spans-the.md)
- [Dropdowns, tooltips and tabs share the focus; a theme is written into controls once](decisions/d136-dropdowns-tooltips-and-tabs-share-the-focus-a.md)
- [The server sends what each client has not acknowledged, most important first](decisions/d137-the-server-sends-what-each-client-has-not.md)
- [A remote entity is drawn a measured staleness behind the newest snapshot](decisions/d138-a-remote-entity-is-drawn-a-measured-staleness.md)
- [The owned entity is predicted by the game's own movement, and replayed on correction](decisions/d139-the-owned-entity-is-predicted-by-the-games-own.md)
- [The editor plays a listen server and its clients in one process, over links it conditions](decisions/d140-the-editor-plays-a-listen-server-and-its-clients.md)
- [A networked sample decides the match where the server is, and predicts only its own player](decisions/d141-a-networked-sample-decides-the-match-where-the.md)
- [Each client is sent what is near what it watches, and what leaves is despawned on it](decisions/d142-each-client-is-sent-what-is-near-what-it-watches.md)
- [A shot is tested where its shooter saw the target, no further back than a bound](decisions/d143-a-shot-is-tested-where-its-shooter-saw-the.md)
- [Before the match the server holds a lobby; on a LAN a server answers a probe](decisions/d144-before-the-match-the-server-holds-a-lobby-on-a.md)
- [The 0.4 stages played together (stage 130)](decisions/130-the-0-4-stages-played-together.md)
- [2D types are named for their dimension, and scene files are version 2 (stage 132)](decisions/132-2d-types-are-named-for-their-dimension-and-scene.md)
- [`Transform3D` and the hierarchy in two dimensions; a prefab's placement is either transform (stage 133)](decisions/133-transform3d-and-the-hierarchy-in-two-dimensions.md)
- [A 3D transform is keyed, drawn between snapshots and placed for interest (stage 134)](decisions/134-a-3d-transform-is-keyed-drawn-between-snapshots.md)
- [A 3D camera draws meshes through a reversed-Z depth pass, instanced and culled on the CPU (stage 135)](decisions/135-a-3d-camera-draws-meshes-through-a-reversed-z.md)
- [2D and 3D cameras draw one frame by priority; a 3D shot is HDR, multisampled and tone mapped (stage 136)](decisions/136-2d-and-3d-cameras-draw-one-frame-by-priority-a.md)
- [A mesh draws through a standard surface material, lit by one sun and an ambient (stage 137)](decisions/137-a-mesh-draws-through-a-standard-surface-material.md)
- [A surface material may write its own `surface()`, composed around the engine's vertex stage and lighting (stage 138)](decisions/138-a-surface-material-may-write-its-own-surface.md)
- [A view's lights are one array; each instance is lit by the eight that matter most to it (stage 139)](decisions/139-a-views-lights-are-one-array-each-instance-is.md)
- [One sun a view casts shadows, through cascades fitted to spheres and snapped to texels (stage 140)](decisions/140-one-sun-a-view-casts-shadows-through-cascades.md)
- [A sky lights by nine harmonics and a cube prefiltered per roughness, made when its panorama loads (stage 141)](decisions/141-a-sky-lights-by-nine-harmonics-and-a-cube.md)
- [Light is authored in simple or physical units, and a 3D camera is exposed by EV100, fixed or adapted on the GPU (stage 142)](decisions/142-light-is-authored-in-simple-or-physical-units.md)
- [A glTF file is parsed from bytes, refused whole or stored as parts under sub-asset paths (stage 143)](decisions/143-a-gltf-file-is-parsed-from-bytes-refused-whole.md)
- [A model is a prefab its file generates, its records named by node paths (stage 144)](decisions/144-a-model-is-a-prefab-its-file-generates-its.md)
- [The editor's 3D view is a pivot, a turn and a distance, drawn through no entity (stage 145)](decisions/145-the-editors-3d-view-is-a-pivot-a-turn-and-a.md)
- [The 3D view picks through an ID pass, read back a frame later, and boxes on the CPU (stage 146)](decisions/146-the-3d-view-picks-through-an-id-pass-read-back-a.md)
- [The 3D gizmo is the 2D one's screen-space handles, laid out in points and dragged in world space (stage 147)](decisions/147-the-3d-gizmo-is-the-2d-ones-screen-space-handles.md)
- [3D bodies step through parry's manifolds and our TGS Soft (stage 148)](decisions/148-3d-bodies-step-through-parrys-manifolds-and-our.md)
- [A collider joins the nearest body above it; settled islands sleep, and events name bodies, not colliders (stage 149)](decisions/149-a-collider-joins-the-nearest-body-above-it.md)
- [Particles look things up over their life, and the GPU reads the same answers from a table](decisions/d145-particles-look-things-up-over-their-life-and-the.md)
- [The selected emitter previews while authoring, and its curves are edited as graphs](decisions/d146-the-selected-emitter-previews-while-authoring.md)
- [Lines, polygons and trails are triangles in the sprite batch, widened and cut on the CPU](decisions/d147-lines-polygons-and-trails-are-triangles-in-the.md)
- [A bone is an entity; its pose is its transform, its rest and length a component](decisions/d148-a-bone-is-an-entity-its-pose-is-its-transform.md)
- [A skinned sprite stores its mesh and weights; the GPU blends its bones](decisions/d149-a-skinned-sprite-stores-its-mesh-and-weights-the.md)
- [Benchmarks are an in-house harness, compared base against head in one CI job](decisions/d150-benchmarks-are-an-in-house-harness-compared-base.md)
- [A big world is regions streamed around anchors, loaded over frames within a budget](decisions/d151-a-big-world-is-regions-streamed-around-anchors.md)
- [Sprites are drawn as instanced quads, and every speed-up is a measured one](decisions/d152-sprites-are-drawn-as-instanced-quads-and-every.md)
- [A hardware pass: what Windows and a real GPU found](decisions/d153-a-hardware-pass-what-windows-and-a-real-gpu.md)

### API notes

One file per library (`docs/api-notes/<lib>.md`); a section that
covers two libraries together stays one file named for both.

- [wgpu 30 API notes](api-notes/wgpu.md)
- [winit 0.30 on the web](api-notes/winit.md)
- [egui 0.35 API notes](api-notes/egui.md)
- [`cpal` 0.18 and `symphonia` 0.6 API notes](api-notes/cpal-symphonia.md)
- [`fontdue` 0.9 notes](api-notes/fontdue.md)
- [`rustybuzz` 0.20, `unicode-bidi` 0.3, `unicode-linebreak` 0.1 notes](api-notes/rustybuzz-unicode-bidi-linebreak.md)
- [`gilrs` 0.11 notes](api-notes/gilrs.md)
- [`std::net::UdpSocket` broadcast notes](api-notes/std-net-udpsocket.md)
- [`tungstenite` 0.30 notes](api-notes/tungstenite.md)
- [`postcard` 1.2 notes](api-notes/postcard.md)
- [`image` 0.25 notes](api-notes/image.md)
- [`ron` 0.12 notes](api-notes/ron.md)
- [`gltf` 1.4 and `bevy_mikktspace` 1.0 notes](api-notes/gltf-mikktspace.md)
- [`glam` 0.33 projection notes](api-notes/glam.md)
- [`parry3d` 0.31 notes (stages 148–149)](api-notes/parry3d.md)
