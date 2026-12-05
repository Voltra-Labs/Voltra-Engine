# The 3D view picks through an ID pass, read back a frame later, and boxes on the CPU (stage 146)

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
