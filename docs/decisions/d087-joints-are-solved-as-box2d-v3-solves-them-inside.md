# Joints are solved as Box2D v3 solves them, inside every sub-step

Stage 65. `Joint2D` (scene) holds two bodies together, or one to the world:
**revolute** (the anchors together, the angle free but for an optional limit
and motor), **distance** (a rod at `length`, a spring about it, or with
`min < max` a range — a rope at `min` zero) and **weld** (anchors and angle
held). Box2D's three, with its math (`b2SolveRevoluteJoint`,
`b2SolveDistanceJoint`, `b2SolveWeldJoint`).

- **A joint lives on any entity and names its bodies** — `a` (none: the
  entity itself), `b` (none: the world, `anchor_b` then a world point) —
  Godot's `PinJoint2D` shape rather than Unity's component on the body: one
  entity holds one component of a kind, and a plank pinned at both ends needs
  two joints. The common case, a joint on the body held to the world, names
  neither. Bodies are what the solver gathers: a rigid body, or a collider
  without one (immovable). A joint naming a body that is not there joins
  nothing rather than holding to the world.
- **The angle, the limit and the motor are `a`'s against `b`'s**: the joint
  lives on the body that turns, held to what it turns on, so a wheel's motor
  speed is the wheel's.
- **Inside every sub-step**, before the contacts: warm started, solved with
  the soft bias (`SolverParams::joint_softness`: twice the capped contact
  frequency, damping ratio 2 — Box2D's `jointSoftness`), and relaxed after
  the positions are integrated; once more in the final relax. **Not** the
  contacts' warm-start-once structure: a soft constraint's
  `impulse_scale · accumulated` term is tuned against a *sub-step's* impulse,
  and accumulated over a whole step it over-damped a 2 Hz spring to a
  quarter of its stiffness (the spring test caught it). A spring sits within
  0.02 of `g/k` with this.
- Limits are speculative inside (exactly the speed that closes the gap) and
  soft past them; a motor's impulse is clamped to `max_torque · h`.
- **Bodies a joint joins do not collide** unless it says `collide_connected`
  — Box2D's default, so a hinge's halves can overlap where they meet. The
  pair is left out before the narrow phase.
- **Sleep**: a joint links its bodies' islands as a contact does (one waking
  wakes the other; they rest together), and a motor drives its island, which
  then never sleeps. `Sleep::wake_islands` and `settle` take body pairs now,
  contacts' and joints' alike.
- **Warm starting** keeps the impulses on the component (`#[serde(skip)]`),
  so they travel with the entity and a loaded joint starts from rest.
- **Ids**: a joint names bodies by `SceneId`, so a prefab spawn, a paste and
  a duplicate remap one between two copied bodies to the copies
  (`Joint2D::remap`), keeping one to a body outside the copy; a prefab sync
  compares a joint in the file's record ids and writes it back in the
  instance's, and Apply writes it in record ids.
- Editor: the inspector's Joint section (kind, ends, anchors, collision,
  limit, motor, spring); Physics ▸ **Join selection** (a hinge at the last
  picked body's centre, to the other selected body or the world, starting at
  the angle they stand at; on a new joint entity if the body has one) and
  **Spawn pendulum**; the physics overlay draws every joint.

Rejected: **joints on the body, Unity's shape** — one per entity here;
**XPBD joints** — the contacts are TGS Soft, and two solvers on one body
fight.

**Stage 122 — wheel, prismatic and mouse joints; springs; breaking.**
Box2D v3's `b2WheelJoint`, `b2PrismaticJoint` and `b2MouseJoint`, worked
from its known design and the in-repo solver that already follows it (no
source to hand): the same soft constraints (`b2MakeSoft`), warm started,
solved and relaxed in every sub-step.

- **Which body is which: the joint lives on the body that moves**, as a
  revolute's lives on the body that turns. Box2D's wheel and prismatic put
  the axis on body A and slide B along it; here `a` — the wheel, the slider
  — is Box2D's B, and the **axis is in `b`'s space** (the world's when `b`
  is the world), so a wheel's motor speed is the wheel's, as a revolute's
  is, and the common case — a slider on its own entity, held to the world —
  names neither body and has a world axis. The arm on the base reaches to
  the *mover's* anchor (Box2D's `d + rA`). `solver/joint/line.rs` is the
  geometry both share; `slide.rs` their spring and limits along it.
- **`Wheel { axis, spring, limit, motor }`**: the wheel's anchor kept on
  the line (soft, as every joint's), the suspension a `RestSpring` (hz,
  damping, a rest along the axis; `None` slides freely, Box2D's
  `enableSpring` off), translation limits, and the revolute's angular
  `Motor` turning the wheel against `b`. Box2D's order: motor, spring,
  limits, line. Unity's `WheelJoint2D` (a `JointSuspension2D` of frequency
  and damping ratio, a `JointMotor2D`) is the same shape; Godot builds a
  wheel from two nodes (`GrooveJoint2D` + `DampedSpringJoint2D`), which is
  two components here for what is one constraint. Unity's `SliderJoint2D`
  is the prismatic, its `TargetJoint2D` (target, max force, frequency,
  damping) the mouse joint.
- **`Prismatic { axis, reference_angle, limit, motor, spring }`**: the line
  and the angle solved together as Box2D's 2×2 block (a push across the
  line turns the bodies too); a `LinearMotor` (speed, `max_force`), a
  `RestSpring` and limits along the axis, in Box2D's order: spring, motor,
  limits, then the block. A zero axis joins nothing, as a
  joint naming a missing body does; the inspector edits an axis as an angle,
  so it cannot make one.
- **`Mouse { max_force, hertz, damping_ratio }`**: `a`'s anchor pulled to
  `b`'s — the **target is `anchor_b`**, a world point when `b` is the world,
  so a game moves it by writing the field. The general two-body case is the
  same constraint (the point constraint's own mass matrix), so a body can be
  pulled to another. Soft in the relax pass too, as Box2D's; with no
  frequency it pulls as hard as a joint holds its anchors; the accumulated
  impulse is capped at `max_force · h`. Box2D's fixed angular damping
  (0.5 Hz) is left out — a hardcoded spring nobody can set — so a body
  picked off its centre swings about the grip. A `Mouse()` written with no
  fields takes that testbed tuning (1000 N, 5 Hz, 0.7), each field
  defaulting on its own.
- **Revolute `spring: Option<RestSpring>`** towards `rest`, radians from
  the reference, before the motor (Box2D's order). Unwrapped, as the limit
  is: an axle wound three turns winds its spring three turns.
  `RestSpring` is one struct for the three kinds that rest somewhere along a
  coordinate; a distance joint's `Spring` rests at its `length`.
- **Breaking: `break_force` / `break_torque: Option<f32>` on `Joint2D`**,
  `None` (not written) never. After the step, each joint's load is its
  impulses over the *sub-step* — they are a sub-step's, warm started in
  each — exactly Box2D's `b2Joint_GetConstraintForce` (`impulse · inv_h`):
  every linear part at once (the anchors', the line's and along it), every
  angular part at once (spring, motor, limits, held angle). Measured once
  the step is solved, so it is the settled load, not a sub-step's spike.
  Past it the **component is removed** and a `JointBroken { entity, a, b,
  force, torque }` raised once — Unity's breakable joint (removed, then
  `OnJointBreak2D`), not Box2D's report-only event: a joint left in place
  holds again next step and reports again. Removed at run time only: an
  editor Stop restores the scene file's joint; a scene never says broken.
  The events ride beside the collisions — `PhysicsWorld::broken_joints`,
  and `Tick::broken_joints` handed out as `Tick::events` are (the fixed
  tick the step before it, the per-frame tick every step since its last
  turn, gathered by `app/pending_physics.rs`). A joint whose entity or
  body a game despawned between steps joins nothing and breaks nothing.
- **A part switched off stops pushing.** Every impulse is warm started and
  stored back each step, so a motor, spring or limit removed at run time
  (or a spring at zero hertz, or a kind changed) would warm start its last
  impulse for ever: nothing else decays it. Box2D's `Enable*` setters reset
  the part's impulse; here games and the inspector edit the component
  directly, so `prepare_joints` keeps only the impulses of the parts the
  kind has and uses now (`solver/joint/active.rs`), and clamps a motor's or
  a mouse joint's to its current cap over the sub-step. A lowered
  `max_torque` is felt from the next step.
- **Singular is relative.** The point constraint's and the prismatic's 2×2
  effective mass is singular when `det <= ε · k11 · k22`
  (`solver/joint/block.rs`, Box2D's `b2Solve22`), not below a fixed `ε`:
  `det` goes as the inverse mass squared, so a fixed threshold dropped the
  joint on a body of a few tonnes with its anchor near the centre.
- **Anchors are unscaled.** An anchor is in its body's space as rotation
  and translation only — the solver turns it by the body's angle and never
  scales it. `Joint2D::anchor_in_world` and `Joint2D::anchor_on` are that
  rule, and the overlay, `join_selection` and the play-mode grab all use
  them, so a hinge put on a stretched sprite holds where it was put.
- **Sleep**: a motor on any kind, or a mouse joint, drives its island; and
  a driven joint now **wakes** its bodies at the start of the step — a motor
  or a hand put on a sleeping body changed nothing else sleep would notice.
- **Overlay**: a wheel or slider with a zero axis joins nothing in the
  solver, and the overlay draws nothing for it.
- **Editor**: the inspector lists every kind (`JointKind::NAMES`,
  `JointKind::named` the parameters a new one starts from) with its axis,
  suspension, limits, motor and spring rows, the target for a mouse joint,
  and both thresholds (switched on at 1000, not at zero, which would break
  on the next step). The overlay draws a wheel's or slider's axis between
  its limits with a mark at each, a hinge limit's two rays and `a`'s own
  axis. **Play-mode drag** (`grab.rs`): a primary drag the gizmo did not
  take, starting on a dynamic body while playing, spawns a transient entity
  (no `SceneId`: never saved or snapshot) with a mouse joint at the point
  pressed — Box2D's testbed tuning, 5 Hz, ratio 0.7, `1000 · mass` N — and
  moves its target with the pointer; release, Stop (before the restore,
  which despawns only the scene's entities) or the body going lets go.
  Unity and Godot have no such drag; their play-mode handles are gizmos,
  which stay — a gizmo teleports, the joint pulls through the solver.

- **Not yet**: joints on bodies without a collider turning (no inertia
  without a shape, as before); a motor joint (Box2D's `b2MotorJoint`,
  driving one body's offset and angle to another's — no game needs it
  yet); a gear or pulley joint; a mouse joint's angular damping; breaking
  that leaves the component flagged rather than removed; a break that
  replicates (stage 130's dogfood: `Joint2D` is not a replicated
  component, so a client's copy of a joint between replicated bodies is
  its own — it is solved against the transforms the server sends and
  breaks, or not, by the client's own physics, and its `JointBroken` is
  the client's event. A server's break reached a client in that run only
  through the transforms; a game that needs the client to know replicates
  a component of its own).

Pinned by `tests/joints.rs` (a rod and a pin pendulum keeping their length
through a swing; a rod between two falling bodies; a rope slack then taut; a
spring stretched by `g/k` and settled; a weld holding a plank level; a limit
stopping a hinge and resting on it; a motor at its speed on its axle; joined
bodies passing through each other unless asked; a hanging pendulum sleeping
while a motor's wheel does not; a parked car's suspension settling on a
slope and a wheel motor driving one; a slider driven to each limit and held
on its line, and one hanging on its spring at `rest − g/k`; a mouse joint
pulling a body to its target, and one too weak to hold it up; a revolute
spring turning a bar back to rest; a rod breaking once past its force while
a hanging one holds, then both bodies despawned with the steps going on; a
joint to a body despawned between steps; a weld breaking past its torque),
`tests/joint_switches.rs` (a motor, spring and limit switched off at run time
on a wheel, a slider and a hinge, each then coasting or falling),
`tests/heavy_joints.rs` (a mouse joint, a pin and a slider holding ten-tonne
bodies),
`prefab::sync` (a joint inside a prefab joining the instance's own bodies,
and following an edit), the scene component's format tests (every kind and
both thresholds round-trip; a 0.3 revolute reads unchanged and writes no new
field; a short wheel or slider takes its axis), the overlay's (an axis
between its limits; a hinge's rays), the tick's (each hook handed a break
once) and the editor's grab (a press pulls the grip to the pointer; ground
and a static body grab nothing; a despawned body is let go).
