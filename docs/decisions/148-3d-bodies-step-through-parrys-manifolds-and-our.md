# 3D bodies step through parry's manifolds and our TGS Soft (stage 148)

The first part of "Physics: `parry3d` geometry, our dynamics": bodies,
colliders, the step and the solver, behind the benchmark gate that entry
set. Contacts are found by parry; everything that is engine — what a body
is, which pairs are looked at, how impulses are found and remembered — is
`fanalor-physics3d`'s.

- **The rename first** (`refactor(physics2d): rename from
  fanalor-physics`, move-only): the crate, its path and its dimensioned
  types (`PhysicsWorld2D`, `CollisionEvent2D`, `Contact2D`, `RayHit2D`,
  `ShapeHit2D`, `PoseHistory2D`, `Rewound2D`, `Slide2D`). The old names
  are `#[deprecated]` aliases in `fanalor_physics2d` and `fanalor_core`
  for 0.5, as stage 132's were.
- **The components** (`fanalor-scene`): `RigidBody3D` — `body_type`
  (2D's `BodyType`), `mass: BodyMass3D` (`Total` kilograms, the default
  1, or `Density` kg/m³ over the collider's volume), velocities, gravity
  scale, damping, `lock_translation`/`lock_rotation` per world axis;
  every field but the type has a serde default. `Collider3D` — `shape`
  (`Sphere`, `Box`, `Capsule` and `Cylinder` along Y, `ConvexHull` of
  points, `Mesh` of a `MeshPath`) and an `offset` in the entity's space.
  `Collider3D::problem` refuses a mesh on a dynamic body (a triangle soup
  has no inside to weigh or to push out of — Unity's and Godot's rule);
  the inspector shows it under the shape and the step warns once and
  leaves the collider out. `PhysicsMaterial` is the 2D one, unchanged.
  Both are registered with templates; the file format stays at version 2,
  new components needing none.
- **Parenting** (`hierarchy::can_parent`): a body may now have children,
  in both dimensions, as long as they take no part in physics — they
  follow it through the hierarchy, and the solver never reads them. A
  body or a collider (2D or 3D) is still refused as a child:
  `takes_part_in_physics` knows all four components. Colliders on a
  body's descendants (compounds) and static colliders under a level root
  are 149: until then a collider is a root, so its transform is its world
  pose.
- **Shapes** (`shape.rs`, `colliders.rs`): built from `Collider3D` and the
  transform's scale (absolute: a mirror does not turn a box inside out),
  cached per entity until either changes. A capsule shorter than its
  caps is a ball; a hull of fewer than four points or of no volume is
  refused (`ShapeError::FlatHull`), as are non-finite and sub-0.1 mm
  sizes. A mesh collider reads a built-in mesh's triangles from
  `Meshes`; a file mesh is refused, said once — glTF is read since 143,
  but a model primitive's triangles are not taken as a collider yet. Meshes are built with `FIX_INTERNAL_EDGES`, which is
  what keeps a hull sliding across two triangles' shared edge from
  catching on it.
- **The step** (`step.rs`), from `PhysicsWorld3D::step_once`: place every
  collider (world pose, bounds grown by `speculative_distance`) → sweep
  and prune → parry's manifolds → gather the bodies → prepare → four
  sub-steps → restitution → store the impulses → write the world once.
  The broad phase sweeps along the axis the bounds' centres spread most
  along this step, reading a compact sorted copy of the bounds; a pair
  needs a dynamic side. The narrow phase keeps each pair's manifolds and
  parry's workspace for as long as the bounds overlap, in the sweep's
  order, so this step's pairs meet last step's in one merge. A manifold
  of more than four points is cut to four (deepest, farthest from it,
  then the two that span most area), the reduction Box2D and Bullet use.
- **Gather and the inertia tensor** (`body.rs`, `mass.rs`): mass and
  inertia come from parry's mass properties of the scaled shape —
  scaled to a total mass or taken from a density — and the inverse
  tensor is put in world space once, from the step's starting pose
  (`R I⁻¹ Rᵀ`, locked axes removed). The sub-steps share it: the turn
  within one 60 Hz step is small, and Box2D's 2D scalar inertia makes the
  same assumption for free. The solver moves the centre of mass; the
  entity's origin follows.
- **The solver** (`constraint.rs`, `solve.rs`): 2D's TGS Soft with
  vectors for scalars. A contact's normal points from `a` to `b`; each
  point carries its anchors, the separation with the anchors' part taken
  out, and per direction (normal, two tangents) the spin a unit impulse
  gives each body, `I⁻¹ (r × axis)`, worked out at prepare, so the solve
  never touches a tensor (Rapier keeps the same products). Friction is
  two tangents clamped *together* to a disc of `μ·λn` — a body sliding
  diagonally is not given √2 the grip — and the friction impulse is
  remembered as a world vector, so a normal that wobbles between steps
  projects it onto the new tangents instead of dropping it. Restitution
  is 2D's: after the sub-steps, at points that closed faster than
  `restitution_threshold` and touched.
- **The loop is Box2D v3's**: every sub-step integrates velocities, warm
  starts, solves with the soft bias, integrates positions, then relaxes
  without the bias. 2D does both once per step for its contacts. In 3D
  that was measured wrong: with the impulse carried across a whole step,
  the soft spring's `impulse_scale` leaks four sub-steps' worth, and a
  ten-box stack sank a centimetre per contact (11.6 cm of drift at the
  top); per sub-step it held to 3.8 cm before the two changes below.
- **Warm starting by feature, then by place** (`cache.rs`): a point is
  keyed by its pair and `[subshape1, subshape2, fid1, fid2]` — parry's
  feature ids — as "Warm starting, and the pair is what persists" plans.
  Two equal faces resting on each other clip to corners of *both* boxes a
  hair apart, and which of each coincident pair parry keeps flips with
  rounding: same place, new ids, and every flip was a cold start — a kick
  the stack swayed under. So a point whose id is new takes the impulse of
  last step's point of the same pair nearest it within 2 cm
  (`MATCH_DISTANCE`) — the matching Bullet and PhysX do by position, kept
  behind the feature match. One old point goes to one new point at most
  — the one with its id, else the nearest — so two new points never carry
  one impulse twice. The cache is by pair, points side by side: a short
  scan finds an id, and a pile costs a map entry per pair.
- **`contact_damping_ratio` is 2, not 2D's 10** — the one default the
  dimensions do not share (`SolverParams` keeps 2D's names and every
  other default). At 10 the bias is slow (9 m/s per metre of overlap at
  30 Hz), and a 3D stack rocks about its boxes' edges, a mode a 2D stack
  does not have; the ten-box stack's top drifted, at ζ = 10, 5, 2 and 1:
  0.92, 0.27, 0.020 and 0.11 cm (8 sub-steps at ζ = 10: 0.51 cm). Box2D's
  own joint damping ratio is 2.
- **Threads** (`fanalor-jobs`): the sweep, the narrow phase and prepare
  are spread over a pool once a step has 256 colliders or pairs
  (`PARALLEL_COLLIDERS`, `PARALLEL_PAIRS`, `PARALLEL_CONTACTS`). In the
  engine it is the 3D draw list's pool, handed in through
  `PhysicsWorld3D::step_on` (core's `physics_inputs`): one pool for the
  frame, not one per world. A world stepped alone (`step_once`, tests,
  tools) makes its own the first time, at most `OWN_WORKERS` (3) workers
  and never every core, and keeps it for the scene. Each writes only its own slots and
  the results are joined in order, so one thread and twelve give the
  same contacts and constraints (`tests/parallel.rs`). The sub-steps stay
  on one thread: a pile is one island, and splitting it needs graph
  colouring. On the web the pool has no workers and runs it all in place.
- **Core** (`simulation.rs`): 2D steps, then 3D, in the same fixed tick,
  with `App::gravity_3d` (−9.81 m/s² along Y). The 3D world steps only
  while some entity has a `RigidBody3D` — colliders alone cannot move.
  **2D still steps every tick**, as it did: its world owns the fixed
  clock both use, and its step reports the `Touch::Ended` of the last
  body to go, which skipping would lose.
  A scene load and stopping play reset the 3D world with the 2D one.
  `PhysicsWorld3D::steps()` counts the steps taken since the last reset
  (`Headless::physics_3d` reads it), so a test can tell "not stepped" from
  "stepped and nothing moved".
- **What is refused, and said once** (`usable.rs`): the collider pass and
  the body pass read `Transform3D` as the world pose, so both leave out —
  warning once per entity and reason, never writing it back — an entity
  with no `Transform3D`, one with a `Parent` (given one at run time; the
  editor already refuses it), a translation or scale that is not finite,
  and a rotation that is not finite or has no length. A rotation merely
  off unit length is simulated and written back normalised. A body whose
  velocity or spin is not finite starts from rest, said once: a NaN read
  would be a NaN written back, and from then on every body it touches
  (`tests/refused.rs` drops one on a stack).
- **The gate**, 60 Hz, default `SolverParams`, release. CI's
  `physics3d-gate` job runs it on `ubuntu-latest` (`cargo test --release
  -p fanalor-physics3d --test gate -- --include-ignored --nocapture`,
  which prints the median and the drift). **The CI runner's number is
  pending** — the first push of this branch gives it, and keep-vs-rapier3d
  is decided on it. Measured so far on the development machine (Windows,
  Ryzen 5 5600X, 6 cores / 12 threads):
  - ten-box stack (1 m boxes, each off the axis by under half a
    millimetre, 10 s): the top drifted at most **0.120 cm and 0.010°**
    from where it settled, the worst over every step rather than the last
    sample (gate 1 cm, 1°) — `tests/gate.rs`, run in every `cargo test`.
  - 1000-body pile (a 10 × 10 × 10 lattice of boxes and every fourth a
    ball, falling and settling for 10 s; ~1 760 contacts, ~5 000 points):
    **3.49–3.57 ms median per step** (gate 4 ms) — `tests/gate.rs`, ignored
    unless `--release -- --ignored`. Measured with the machine otherwise
    quiet (CPU load under 20 %); with other builds holding it at 100 %
    the same binary gives 4.4–4.5 ms — the threaded phases have no idle
    cores, and the solve shares its core with an SMT twin. With the
    world's own pool capped at three workers: **3.57 ms median** (worst
    step 4.24 ms, 1 815 contacts) at low load, 3.68 ms at about half load.
  - Getting there, from 9.9 ms: reusing the constraint storage (a fresh
    megabyte a step was most of the solve), the per-direction products
    above in 16-byte vectors, a pair cache instead of a point map, the
    narrow phase's merge instead of a rebuilt map, the compact sweep,
    then the threads.
  - `cargo xtask bench`: `physics3d/stack/10` 29.9 µs a step;
    `physics3d/pile/1k-bodies` 3.55 ms a step — the pile is settled for
    four simulated seconds before the clock starts, so neither the free
    fall nor the pool's spawn is timed: the gate's resting pile.
- **Web**: `cargo xtask dist --web` builds it; the player's wasm grew from 18.8 MB
  to 19.9 MB (5.56 to 5.91 MB gzipped; `docs/WEB.md`), parry included.
- **What the engines do**: Box2D v3 — the soft step, the loop, the
  relax and restitution passes, the speculative distance; Rapier — the
  same parry, feature-id warm starting and the precomputed `I⁻¹(r×n)`,
  but its own world of bodies we decided against; Avian — parry under
  in-house dynamics, the shape chosen; Bullet and PhysX — matching
  contacts by position, kept here as the fallback; Jolt (Godot 4.6's
  default) — friction at the manifold's centre, not adopted: per point is
  2D's and what the slope test pins.
- **Not yet**: sleeping, collision layers, sensors and contact events
  (149); compound colliders on a body's children and static colliders
  under a level root (149); mesh colliders from files (glTF is read since 143: what is left is
  taking a model primitive's triangles from `Meshes`, rebuilt when the
  model loads or is re-imported); ray and shape
  queries, continuous collision, the character body (152); joints
  (153); rewind for lag compensation; gyroscopic torque (a long thin body
  spinning about an unstable axis does not tumble); rolling resistance
  (a ball on a flat floor rolls until friction elsewhere stops it); the
  debug overlay of 3D shapes and contacts; a parallel solve (graph
  colouring). 2D has the gap 3D closed above: a 2D body with a NaN
  velocity is simulated as it is, and spreads it to what it touches.
