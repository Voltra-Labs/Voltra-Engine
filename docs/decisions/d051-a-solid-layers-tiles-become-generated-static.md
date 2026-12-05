# A solid layer's tiles become generated static boxes

Stage 25b.

**Solidity is per layer** (`Tilemap::collision`), Unity's `TilemapCollider2D`
shape. Godot marks it per tile in the TileSet's physics layer instead, which
lets one layer mix ground and decoration; a level keeps those on separate
layers anyway, and per-frame solidity in the atlas is a later addition that
this flag does not block.

**Generated entities, not a compound shape.** The physics keys every contact,
cached impulse and event by `Entity` and knows one collider per entity. A
"tilemap collider" addressing parts of an entity would have to teach all of
that; a static box per merged rectangle needs nothing. Each box is an entity
with `Transform`, `RigidBody::new_static()`, `Collider::Box` and a
`TileCollider { layer }` mark, plus copies of the layer's `CollisionLayers`,
`PhysicsMaterial` and `Sensor`. No `SceneId`, so never saved, listed or picked
— derived data, like a mesh. Events name the box; `TileCollider::layer` maps
back. Physics reads a collider's `Transform` as world space, so a box is
placed through the layer's composed matrix: a parented, turned or scaled
layer is solid where it is drawn.

**Merged greedily** (`tilemap::solid_boxes`): runs per row, a run grows upward
while the row above holds the identical run. A solid block is one box
whatever its size — the case that matters for both broad-phase count and the
seam a body catches on between two boxes. Not the minimum cover; linear and
deterministic instead.

**Rebuilt when stale, checked every frame.** `sync_colliders` keeps on each
box what it was built from — the layer's `Revision`, tile size, world matrix
and copied filter — and rebuilds a layer whose inputs differ; boxes whose
layer is gone or no longer solid are despawned. `App::advance` calls it before
the physics steps (editing too, so the overlay shows them) and after each
fixed tick inside the step loop. A rebuild means new entities, so bodies on a
layer painted mid-play lose one step of warm start; reusing entities is not
worth the bookkeeping yet.

**`Revision` compares equal to every other revision.** A fresh number from a
global counter on construction, on deserialize and on every `set`/`clear` that
changes something; clones share it. Its `PartialEq` is always `true` so the
derived `Tilemap` equality still means "same cells". An undo replaces the
component with a deserialized copy, which is a fresh revision, so the boxes
rebuild rather than trust a number that happened to match.
