# Characters are cast and slid, not simulated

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
