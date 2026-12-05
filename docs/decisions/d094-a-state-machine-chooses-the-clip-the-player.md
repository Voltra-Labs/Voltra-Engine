# A state machine chooses the clip; the player plays it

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
