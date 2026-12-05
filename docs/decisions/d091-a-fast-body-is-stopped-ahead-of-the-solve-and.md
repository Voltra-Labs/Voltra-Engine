# A fast body is stopped ahead of the solve, and swept after it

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
