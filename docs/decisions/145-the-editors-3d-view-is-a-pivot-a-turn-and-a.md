# The editor's 3D view is a pivot, a turn and a distance, drawn through no entity (stage 145)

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
