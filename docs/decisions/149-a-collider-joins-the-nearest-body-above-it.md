# A collider joins the nearest body above it; settled islands sleep, and events name bodies, not colliders (stage 149)

The second part of "Physics: `parry3d` geometry, our dynamics", and the
"Bodies, children and compounds" entry of the overview made real:
compounds, static colliders under the hierarchy, sleeping, layers and
sensors, events, colliders from models, and the editor's side of all of
it.

- **The hierarchy rule** (`hierarchy::must_be_root`, was
  `takes_part_in_physics`): a `RigidBody2D`, a `Collider2D` and a
  `RigidBody3D` must be roots; a `Collider3D` may be anyone's child. A
  file that parents one of the three is warned about on load and left
  alone (`hierarchy/resolve.rs`): the body keeps its link and is refused
  by the step ("a body is a root of the hierarchy"), said once, with every
  collider it has — the one on its own entity as well as its children's,
  so none stands in as a static obstacle. 2D compounds stay **Not yet**,
  as the overview decided.
- **Compounds** (`colliders.rs`, `colliders/owner.rs`, `mass.rs`): every
  step, each `Collider3D` finds its owner — the nearest `RigidBody3D` on
  its entity or above it — and its world pose composed through the
  hierarchy; its pose in the owner's frame (`Placed::local`) is what the
  mass is summed from. A total mass is spread at one density over the
  compound's volume; centre and inertia are each part's moved into the
  body's axes and to the compound's centre (the parallel axis theorem),
  summed in one pass at density one and scaled once. A collider with no
  body above it is static, an immovable solver body per owner. Each
  collider stays its own placed shape — not a parry `Compound`, which
  refuses triangle meshes and would hide each part's layers and sensor
  mark; the broad phase never pairs two colliders of one owner.
- **Layers and sensors** are 2D's components. A collider reads its own
  `CollisionLayers` or `PhysicsMaterial`, else its body's — set once on a
  compound, every part follows. A pair needs a dynamic or a sensor side
  and symmetric masks. A sensor pair asks parry's exact
  `intersection_test` (no margin: a pickup is taken when the player is in
  it), is never solved, and a sensor weighs nothing in its body.
- **Events** (`events.rs`): `CollisionEvent3D { a, b, touch, sensor }`,
  the twin of 2D's, the same `Touch` (moved into `fanalor-scene`). A
  *side* is what a game thinks touched: a solid collider's body, a static
  collider itself, a sensor always itself — a pickup radius under the
  player is its own side and never meets its body. A solid pair touches
  while it has a contact within the speculative distance (Box2D v3), so
  resting does not flicker. `Touching3D` is the sorted set of sides
  touching after the last step; the next step's set is merged against it,
  each pair given once however many colliders and points touch, solid if
  any touch is. Core hands them out as `Tick::events_3d`, gathered over a
  frame's steps as 2D's are; the 3D world steps while there is a body or
  a pair still touching, so the last body despawned ends what it touched.
- **Sleeping** (`sleep.rs`, `sleep/{islands,poses,settle,wake}.rs`,
  `SleepParams` on `SolverParams` — one type, in `fanalor-scene`, that
  both worlds' solver parameters hold, as `Touch` is shared): 2D's rule. A dynamic body under
  0.1 m/s and 5°/s gathers rest time; an island — dynamic bodies joined by
  solid contacts, union-find — sleeps when its least-rested member has
  rested 0.5 s; a moving kinematic body drives its island awake. A sleeper
  is not integrated or written, its contacts are not solved and their
  impulses are carried warm (`ImpulseCache::keep`). It wakes, with its
  island, on a written velocity, a moved transform, its `RigidBody3D` set
  differently (type, `can_sleep`, mass, damping, gravity scale, locks —
  the component as it slept, velocities aside), a part of its compound
  moved, resized, added or taken away, a support moved, gone, made a
  sensor or given layers, a solid contact with a collider it was not
  touching when it slept (a wall, or a kinematic body moved by its
  transform as the animator moves it, which no velocity announces), or
  contact with an awake or moving body. Supports are remembered where
  they are after the step that puts the island to sleep, not where it
  placed them: a pile still creeping under the tolerance moves most of a
  millimetre in that step, and would read as moved on the next. Poses are
  compared within 0.1 mm and 0.02° of where they were at sleep, since a
  pose composed through the hierarchy differs in its last bits from step
  to step, and shapes by allocation. Sleep is simulation state, never in
  a file. The narrow phase keeps a pair's result while nothing it depends
  on changed (poses, shapes, owners, sensor marks, surfaces), which is
  what a sleeping pile is made of. The gate and the bench run with sleep off,
  so they still time the solver.
- **Colliders from models**: `ColliderShape3D::Mesh` gains `convex`
  (Unity's `MeshCollider.convex`), default false. A model's prefab is
  built from its outline, without vertices, so the hull cannot be in the
  file: `colliders: Convex` writes a `Mesh { convex: true }` per
  primitive, `colliders: Mesh` a `Mesh { convex: false }`, beside its
  `MeshInstance3D`, and the physics builds the hull or the triangle mesh
  from the store at runtime. `Meshes` revisions each file mesh, so a
  re-import rebuilds the shape. A model's mesh not in the store is
  `ShapeError::NotLoaded`, said once per mesh; core loads every model a
  mesh collider names before the first step that builds it (with a
  renderer — models need its device), and keeps it while a collider
  names it.
- **The editor**: the inspector gains `can sleep`, a mesh collider's
  `convex`, a line under each collider naming the compound it is part of
  (or "static"), its problem line checked against that body, and the
  layers and sensor widget for 3D colliders and bodies (one-way stays
  2D's). The 3D view draws the selection's colliders, and every one under
  it, as the wireframe of the geometry the step builds
  (`fanalor-physics3d`'s `outline.rs`, cached per entity until the
  collider, its scale or its mesh changes) — solid cyan, sensors faint.
  Play mode's Stop already restored 3D bodies through the scene snapshot
  and `reset_physics`; it is now tested on a simulated compound.

**What the engines do.** Godot: a `CollisionShape3D` under a
`PhysicsBody3D` is part of it, shapes under a `StaticBody3D` static,
`Area3D` the sensor, `can_sleep` per body, signals per body. Unity: a
`Rigidbody` is the compound of every `Collider` in its children, a
collider with none is static, triggers are colliders with `isTrigger`,
and `MeshCollider.convex` is the flag a moving body needs. Bevy's Avian:
colliders on a body's descendants form its compound, parry underneath —
the same split as ours. Box2D v3: islands sleep by their slowest body,
sensors are shapes, and a contact begins when its manifold has points.
Jolt: bodies sleep by island and the shapes of a compound are one
`MutableCompoundShape`. Our shape is Unity's and Godot's hierarchy rule,
Avian's per-collider placement over parry, and Box2D's islands and
event rule: it is the 2D world's vocabulary in 3D, and it keeps every
part's layers and sensor mark where a parry or Jolt compound would fold
them into one shape.

**Measured.** The thousand-body gate (sleep off), release
(`cargo test --release -p fanalor-physics3d --test gate --
--include-ignored`), on the shared build machine, three alternating runs
each after a cold one: 148's tree 3.30–3.43 ms median a step, 149's
3.42–3.46 ms — both under the 4 ms gate, 149 a few percent slower (the
cold runs were 3.97 and 3.79 ms). The review's runs on its machine
agreed: 148 3.27–3.32 ms, 149 3.39–3.56 ms. A phase breakdown put place,
gather and the narrow phase a little up (the owner walk, the bigger
`Placed`, the materials mixed per contact) and prepare down by about as
much (the materials no longer looked up there). An earlier set of runs,
taken while the machine was loaded, read about 4 ms for both trees and is
not the number. CI's `physics3d-gate` job, on the runner, is the number
that counts.

**Not yet**:

- A headless server loading models: there, a model's mesh colliders are
  refused, said once.
- 2D compounds (the overview's decision).
- A `CharacterBody3D`, queries, continuous collision (152); joints
  (153); rewind for lag compensation. When the character lands, the
  owner walk (`colliders/owner.rs`) must find it as it finds a
  `RigidBody3D`: today a model under a character would turn its
  colliders into static ones that block the character's own cast.
- Gyroscopic torque; rolling resistance; a parallel solve.
- Waking a sleeper on a force: there are no forces yet, only velocities,
  and a written velocity wakes it.
- Collider wireframes for anything but the selection (a "show all
  colliders" toggle) and contact points in the 3D view.
- A component added to a model instance's root outside an override
  record is dropped by the instance's sync with its file (the core test
  adds its body after the start); the editor's add records it.
