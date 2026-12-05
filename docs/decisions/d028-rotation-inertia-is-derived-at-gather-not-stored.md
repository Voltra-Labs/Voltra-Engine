# Rotation: inertia is derived at gather, not stored

**`SolverBody::inverse_inertia` is computed in `gather` from the body's mass and
its collider** — `I = m(hx² + hy²)/3` for a box, `I = m·r²/2` for a disc (and
since 75a a capsule's and a polygon's, `solver/inertia.rs`), all in
world units so a scaled collider resists exactly as much as it looks like it
should. It is not a component field. Inertia is a function of two values a user
edits in the inspector, and a stored copy would need an invalidation this ECS
has no mechanism for: dragging a collider's size would leave the body spinning
like the shape it used to be. An engine whose API funnels shape changes through
a setter can cache it and recompute there; this ECS has no setter to hook, so
the derived value is computed where it is used. It costs four multiplies per
body per step and cannot go stale.

`lock_rotation` is how a body opts out, named after the same switch in every
engine that has one — Unity's `freezeRotation`, Godot's `lock_rotation`, Box2D's
`fixedRotation`. A platformer character must not topple, and its shape says
nothing about that, so it cannot be inferred.

Zero means infinitely resistant to torque, matching what zero `inverse_mass`
already meant: static, kinematic, `lock_rotation`, mass zero, no collider, and a
degenerate zero-extent collider all land there. That last one is a guard, not a
formality — `3·inv_mass/0` is infinity, and an infinite inverse inertia spins a
body out of the world on its first contact.

Angular velocity is capped per sub-step at `max_rotation = 0.25·π`. The step
collides once and holds the normal for the whole step, so a body that turns more
than a quarter turn inside one sub-step is being solved against a normal that no
longer describes its surface. Angular damping is applied as Box2D applies linear
damping, `1/(1 + h·damping)`, which cannot go negative however large the damping
is; the naive `(1 − h·damping)` reverses the spin past `1/h` and is a catapult.

## Rejected

- **`RigidBody::inertia` as a serialised field.** Stale the moment the collider
  is resized, and a scene file could contradict its own shape.
- **A separate `MassProperties` component kept up to date by a system.** It
  needs change detection this ECS does not have.
- **Per-shape inertia on `Collider`.** Inertia depends on mass, which lives on
  the body; the collider would have to reach across.
- **`(1 − h·damping)`.** Negative past `1/h`, and it launches the body.
