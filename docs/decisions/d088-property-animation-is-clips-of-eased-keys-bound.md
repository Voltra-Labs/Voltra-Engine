# Property animation is clips of eased keys, bound by name from a player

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
