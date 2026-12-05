# A camera rig is two components, and references go through the registry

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
