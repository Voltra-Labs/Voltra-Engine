# The 3D gizmo is the 2D one's screen-space handles, laid out in points and dragged in world space (stage 147)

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
