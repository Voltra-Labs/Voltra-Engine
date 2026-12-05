# Physics is in-house, and its components live in `fanalor-scene`

**Written here rather than adopted from Rapier2D.** The reason is the ECS, not
the maths. `bevy_rapier` *"has to maintain a separate physics world and
synchronize a ton of data with Bevy each frame"* — that sentence is `avian`'s
stated reason for existing. With a hand-written ECS the same wrapper has to be
written first and then maintained, so adopting Rapier reproduces exactly the
problem `avian` was written to remove. A body is a `RigidBody` component in the
one `World`, integration reads and writes it in place, and there is no second
world to synchronise.

**`RigidBody` and `Collider` are `fanalor-scene` components; `fanalor-physics2d`
owns no component at all.** This is forced rather than preferred.
`ComponentRegistry::with_defaults` lives in `fanalor-scene`, and it is what makes
a scene file round-trip. Putting the components in `fanalor-physics2d` gives two
options and both are worse:

- `fanalor-scene` registers them, so `fanalor-scene → fanalor-physics2d`. Integration
  needs `Transform`, so `fanalor-physics2d → fanalor-scene`. A cycle.
- Or the registry stops being complete on its own and every caller has to
  remember a second `register` call. Forgetting one does not fail — it silently
  drops the component from that save, and a format that loses data when a caller
  forgets a line is not a format.

So the split is the one the repo already has: `fanalor-scene` is components and
the geometry they turn into, and the crate that *acts* on them is separate.
`fanalor-physics2d` owns `PhysicsWorld`, `PhysicsClock`, `Contact`, the solver and
its tuning, and nothing a scene file contains. Nothing depends on it but
`fanalor-core` and `fanalor-editor`, so the cycle cannot reappear.

`step` **returns** its contacts rather than storing them in a resource, and
`PhysicsWorld` holds the last step's list for whoever asks — today the debug
overlay. A `Contacts` resource would be the same data behind a concept
`fanalor-ecs` does not have, invented for one reader.

## Rejected

- **Rapier2D or `avian`.** Above. `avian` additionally is `bevy_ecs`, which is
  the crate this project exists to not depend on.
- **Components in `fanalor-physics2d`.** The cycle, or a registry that silently
  loses data.
- **A `Contacts` resource.** No reader; `fanalor-ecs` has no resource concept and
  inventing one for a single unbuilt caller is the shortcut the hard rules
  forbid.
