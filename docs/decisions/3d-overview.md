# 3D: a parallel subsystem (stage 132+)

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
parry's manifolds and our TGS Soft* under Decisions; stage 149 — its
second part (compounds and static colliders under the hierarchy, as
"Bodies, children and compounds" below says; sleeping islands, layers,
sensors and events; colliders from a model's import settings; the
editor's inspector, wireframes and play-mode restore), see *A collider
joins the nearest body above it; settled islands sleep, and events name
bodies, not colliders* under Decisions. Everything else below is still a plan. Each stage that lands writes
its detail as a Decisions entry of its own and edits this section to say what
is built; until then, every sentence here about 3D is a plan. It replaces
the direction recorded in "When 3D arrives: one world, two render paths",
which it keeps and makes concrete. Stage numbers below are the spec's.

## The rule: shared above the geometry, separate where it differs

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

## What the established engines do, and what we take

| Engine | What it does | What Fanalor takes |
| --- | --- | --- |
| **Godot 4** | `Node2D` and `Node3D` are separate trees; the `RenderingServer` has a canvas API and a scene API with their own renderers; `PhysicsServer2D` and `PhysicsServer3D` are separate, and since 4.6 new projects default to Jolt rather than Godot's own 3D physics. `Sprite3D` puts a 2D picture in a 3D world; a `SubViewport` renders a world into a `ViewportTexture` any material can show. The Mobile and Compatibility renderers light each mesh with at most 8 omni + 8 spot lights; Forward+ clusters. Light energy is unitless by default; "physical light units" is a project setting. Physics interpolation (4.3) is a project setting | The split itself and its paired names; `Sprite3D` with Godot's billboard modes; render-to-texture as a camera into a texture, which stage 84 already built Godot's way; the per-object light list as the first lighting model, because it is what runs on WebGL2; unitless energy by default with physical units as a project opt-in; physics interpolation as a project setting; and the evidence from 4.6 that 3D collision geometry is the wrong place to be original |
| **Unity** | 2D and 3D project templates differ only in defaults; `Physics` and `Physics2D` are separate engines with separate components (`Rigidbody`/`Rigidbody2D`, `Collider`/`Collider2D`), and child colliders join their parent rigidbody as a compound; `Rigidbody.interpolation`; URP has a 2D Renderer and a Universal (3D) Renderer; cameras stack, a base then overlays; the editor picks by rendering object IDs | Templates as defaults only; paired component names a user can guess; compound bodies from child colliders; overlays over a base for one screen; picking by an ID pass |
| **Bevy** | One `World`, one `Transform` (always 3D); a `Camera2d` runs the `Core2d` render graph and a `Camera3d` runs `Core3d`; a reversed-Z infinite perspective; glTF sub-assets named by label (`model.glb#Mesh0/Primitive0`); `Mesh2d` / `Mesh3d` components; `bevy_mikktspace` for tangents | Per-camera choice of pipeline (a camera's dimension picks its pass); reversed-Z with an infinite far plane; `#label` sub-asset paths; `bevy_mikktspace`. **Not** the shared transform: our storage is one sparse set per component, so a 2D entity pays nothing for a 3D transform it does not have — the reason recorded in "When 3D arrives" stands |
| **Avian** (Bevy's ECS-native physics) | Collision geometry from `parry`, its own solver, bodies stored in place in the ECS — written to avoid `bevy_rapier`'s second world; child colliders form compounds | The shape of `fanalor-physics3d` (below) |
| **Unreal** | The Replication Graph's spatial node is a **2D** grid (`GridSpatialization2D`) for 3D worlds; Paper2D sprites are quads in the 3D world; auto-exposure from scene luminance | Interest management for 3D over the ground plane with the existing grid; sprites in 3D as quads of the 3D pass; eye adaptation as an exposure mode |
| **Filament / glTF 2.0** | Metallic-roughness PBR: GGX, height-correlated Smith, Schlick Fresnel, Lambert diffuse; photometric lights with an EV100 camera exposure; the glTF material is exactly these inputs | The standard material: what a glTF file says is what we draw; the photometric model behind both light-unit views |

## Conventions of the 3D world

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

## Naming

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

## The migration: format version 2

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

## Where settings live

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

## Crate boundaries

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

## One frame, both worlds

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

## The 3D pass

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

## Materials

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

## Lights, shadows and the environment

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

## Models: glTF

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

## Physics: `parry3d` geometry, our dynamics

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

**Bodies, children and compounds** — **built (stage 149)**, with one
change of name: the rule is `hierarchy::must_be_root` (a 2D body or
collider, or a 3D body), not a widened `takes_part_in_physics`. Decided
here, because glTF models
(143–144) and the sample's characters, crates and doors depend on it.
Before stage 149, `hierarchy::can_parent` refused a physics entity as a
child *and* as a parent (`HierarchyError::PhysicsBody`, through
`takes_part_in_physics`). In 3D that would have forbidden a character with
its model under it, a crate made of several nodes, and every
import-generated collider. So, for 3D (and now built):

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
- `must_be_root` (the renamed `takes_part_in_physics`) names a 2D body, a
  2D collider and a `RigidBody3D`; `can_parent` refuses only those as
  children, and any entity may be a parent. A file that breaks the rule is
  warned about on load and left alone; the step refuses the parented body
  with every collider it has, the one on its own entity included.
- A `CharacterBody3D` (stage 152) must join the owner walk
  (`colliders/owner.rs`, which looks only for `RigidBody3D` today), or a
  model under a character turns into static colliders that block its own
  cast.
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
  and this entry records why. **Measured at stages 148 and 149: both
  pass** on the development machine — at 149, release, alternating runs
  on the shared build machine, the pile at 3.42–3.46 ms median against
  148's tree's 3.30–3.43 ms (sleep off; a cold first run of each was near
  4 ms). CI's `physics3d-gate` job times it on the runner, and that is the
  number that counts — see *3D bodies step through parry's manifolds and
  our TGS Soft* and decision 149.
- The two physics worlds never interact. Both step in core's fixed tick,
  2D then 3D; the 3D world steps while it has bodies or a pair still
  touching, so the last body despawned still ends what it touched.

## Fixed-step pose interpolation, both dimensions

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

## Mouse look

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

## The editor in 3D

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

## Animation, prefabs and replication over both transforms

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

## 2.5D bridges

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

## 3D audio

`AudioSource` and `AudioListener` stay one component each. A source is
spatialised against the listener of its own dimension: a 2D source by
today's pan in the plane, a 3D source by `fanalor_audio::spatial3d` —
distance attenuation by the same curve, an equal-power pan from the source's
direction in the listener's frame (its world `Transform3D`: right is +X,
forward −Z). With no listener of its dimension a source plays unpositioned,
as today with none at all. Head-related filtering and Doppler are **Not
yet** (Godot and Unity both ship plain panning as the default).

## WebGL2 is the floor

Every 3D stage runs on WebGPU and on WebGL2 in the web test harness, so the
design keeps to `downlevel_webgl2_defaults`: no storage buffers, no
compute, 16 KiB uniform blocks, 16 vertex attributes, a 255-byte vertex
stride, 15 inter-stage variables, no `DEPTH_CLIP_CONTROL`, 2048² textures
guaranteed, and no reversed-Z precision gain. Where WebGPU or native could
do better (clustered lights, compute prefiltering, histogram exposure), the
WebGL2-capable path is built first and the better one is a Not-yet.
`docs/WEB.md` lists what differs. The wasm build's size is measured when
`gltf` and `parry3d` arrive and recorded there.

## Not in 0.5

Global illumination (baked or real-time), lightmaps, reflection probes;
SSAO, SSR, TAA, depth of field, motion blur; spot and point shadows;
clustered lighting; histogram auto-exposure; terrain rendering and editing;
LOD and occlusion culling; decals; 3D particles; morph targets; 3D inverse
kinematics and ragdoll tooling; 3D navigation meshes (`fanalor-nav` stays a
2D grid); vehicles; a 3D text label; order-independent transparency;
pointer input into a UI shown on a 3D surface; HRTF and Doppler; 2D
compound colliders; a shader graph. Each is a later stage with its own
spec, not scaffolding in this one.

## Rejected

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
