# 4. Physics

Three components make a body:

- **`Collider2D`** — its shape: `Box`, `Circle`, `Capsule` or a convex
  `Polygon` (Inspector ▸ Collider2D ▸ Fit to sprite traces one).
- **`RigidBody2D`** — how it moves: `Static` (walls), `Kinematic` (moved by
  its velocity, pushes but is not pushed), `Dynamic` (gravity, mass,
  impulses). `bullet: true` keeps a fast body from tunnelling.
- **`PhysicsMaterial`** — `friction` and `restitution` (bounce).

A collider with no body is static. `Sensor` makes a collider detect
without pushing: pickups, triggers.

## Contacts

`tick.events` in `fixed_update` lists every pair that began or stopped
touching this step (`tick.contacts` holds what is still touching):

```rust
for event in tick.events {
    if event.touch == Touch::Began {
        if let Some(other) = event.other(player) {
            if tick.world.get::<Coin>(other).is_some() {
                tick.world.despawn(other);
            }
        }
    }
}
```

`games/breakout` is a whole game on this: a ball with no gravity and a
bounce of one, bricks taken on `Began`.

## Characters

`CharacterBody2D` goes on a collider with no `RigidBody2D`: the physics
step does not move it (to the bodies it moves, it is a wall), the game does,
with `move_and_slide`, which slides it along what it hits, with a floor,
slopes and steps — what a platformer's walker wants instead of a dynamic
body tipping over. `OneWay` makes a platform passable from below. The game
moves it in `fixed_update`, falling by the world's gravity, `tick.gravity`:

```rust
velocity.x = tick.input.action_axis("move_left", "move_right") * 4.0;
velocity += tick.gravity * tick.delta;
if let Some(slide) = move_and_slide(tick.world, player, velocity, tick.delta) {
    velocity = slide.velocity; // less what went into walls, floors, ceilings
}
```

Three more fields (Inspector ▸ Character), all off by default:

- **`push_force`** (newtons) — a dynamic body it walks into is shoved,
  at the contact point (a tall crate pushed low tips), by up to that force
  and never faster than the character walks. A heavier crate moves less
  and slows the character to its pace; a light one is walked on at about
  full speed, and one pinned against a wall stops it as a wall does. A
  crate is pressed when landed on, not while stood on, so it can sleep. The body still stops the character for that step, so neither goes
  through the other, nor a crate through the wall behind it.
- **`constant_speed_on_slopes`** — up or down a slope it covers the same
  ground across per second as on the flat, and stays on a slope walked
  down without needing `snap`.
- **`carry_rotation`** — a turning platform turns the character's own
  rotation too, not only carries it round. Off keeps a capsule upright.

`games/platformer`'s walker is one: it pushes the level's crates — the
dark one is heavier — and climbs the hill at walking speed.

## Tiles

A `Tilemap` layer with `collision` on is solid: the engine builds static
colliders from its tiles, and rebuilds them as they are painted. Each
frame of the layer's atlas can say how its tiles collide, in the layer's
`tile_data` — edited in the inspector's "Tile N" section for the tile
picked in the palette:

- `Full` (the default): the whole cell; neighbouring full tiles merge into
  one box.
- `Empty` ("None" in the inspector): walked through — a ladder, a
  doorway, a background tile.
- `Half(Bottom)` (or `Top`, `Left`, `Right`): half the cell.
- `Slope(left: 0.0, right: 1.0)`: a floor from one height to another, in
  fractions of the cell — `(0, 1)` is 45°, `(0, 0.5)` then `(0.5, 1)` a
  gentle slope over two tiles.
- `Polygon([...])`: any outline in the cell, colliding as its convex hull.

A shape turns and mirrors with its tile, so one slope frame mirrored is
the slope down. A `CharacterBody2D` walks up and down slopes as it walks on
the flat.

A frame can also carry values a game reads — `custom: {"ladder": true,
"damage": 5}` — by cell with `Tilemap::custom_at`, or by a point in the
world:

```rust
use fanalor_scene::tilemap::query::custom_under;

let on_ladder = custom_under(tick.world, position, "ladder")
    .is_some_and(|(_layer, _cell, value)| value.truthy());
```

The platformer's level has both: a hill of slope tiles, and a ladder of
`Empty` tiles marked `ladder` that `games/platformer/src/ladder.rs` climbs.
In the scene file it reads:

```ron
tile_data: {0: (shape: Slope(left: 0.0, right: 0.5)), 1: (shape: Slope(left: 0.5, right: 1.0)),
            3: (shape: Empty, custom: {"ladder": true})},
```

## Joints

A `Joint2D` holds two bodies together, or one to the world. It lives on
any entity: `a` is the first body (none: the entity itself), `b` the
second (none: the world, and `anchor_b` is then a point in the world).
Physics ▸ Join selection hinges the selected bodies; the inspector's Joint
section picks the kind and edits every part of it. An anchor is in its
body's own space, turned and moved with it but never scaled:
`Joint2D::anchor_on(transform, point)` gives the anchor at a world point.
A motor, spring or limit taken off while the game runs stops acting on the
next step.

- **`Revolute`** — a hinge. Optional `limit`, `motor` and `spring` (a
  `RestSpring` turning it back to `rest` radians: a door that closes
  itself, a flipper).
- **`Distance`** — a rod, a rope (`min` 0), or a spring about `length`.
- **`Weld`** — the two held as one.
- **`Wheel`** — put it on the wheel, `b` the chassis: the wheel's anchor
  stays on a line along `axis` (in the chassis's space), sprung by a
  suspension `RestSpring`, and turns freely; a `motor` drives the car,
  and a motor at speed zero is a brake.
- **`Prismatic`** — a slider: `a` moves only along `axis` (in `b`'s
  space), its angle held; `limit`, a `LinearMotor` and a `spring` along
  the axis. A lift, a piston, a drawer.
- **`Mouse`** — `a`'s anchor pulled to the target, `anchor_b`, by a
  spring no stronger than `max_force`. Move the target to drag the body.

A car's front wheel, in the scene file:

```ron
"Joint2D": (b: Some("…chassis id…"), anchor_b: (0.7, -0.6),
            kind: Wheel(axis: (0.0, 1.0),
                        spring: Some((hertz: 4.0, damping_ratio: 0.7)),
                        motor: Some((speed: -10.0, max_torque: 20.0))))
```

While the scene plays in the editor, dragging a dynamic body (anywhere
the gizmo is not) pulls it with a mouse joint, through the solver: it
swings, collides and drags what it is joined to.

**Breaking.** `break_force` (newtons) and `break_torque` (newton-metres)
on any joint — off by default — break it when the load passes them: the
`Joint2D` is removed and `tick.broken_joints` reports it once, as
`tick.events` reports a touch:

```rust
for broken in tick.broken_joints {
    // The joint is already gone; the plank it held now falls.
    log::info!("a joint on {:?} broke under {} N", broken.entity, broken.force);
}
```

A bridge of planks with `break_force` set gives way under a heavy enough
crate. Stopping play in the editor puts every broken joint back.

## Queries

`fanalor_physics2d` answers ray casts, shape casts and point queries against
the world's colliders, filtered by `CollisionLayers`.

Physics ▸ Show colliders draws every shape and contact in the editor.

## Paths around walls

`fanalor_core::nav` finds a way through the level for something that
cannot just walk straight at its target. A `NavGrid` is baked from the
scene's colliders that do not move — static bodies, plain colliders, a
solid tilemap's boxes; not sensors, one-way platforms or characters —
grown by the agent's size, so a path through free cells is one it fits
along:

```rust
use fanalor_core::nav::{NavGrid, NavSettings, Path};

// In `start`: bake once. A game whose walls move bakes again.
self.grid = Some(NavGrid::bake_all(
    tick.world,
    &NavSettings {
        clearance: Vec2::splat(0.3), // half the chaser's size
        ..NavSettings::default()
    },
));

// In `fixed_update`: a new path now and then, a step along it every tick.
if let Some(grid) = &self.grid {
    self.path = grid.find_path_closest(here, target).unwrap_or_default();
}
let heading = self
    .path
    .next_point(here, 0.1)
    .map_or(Vec2::ZERO, |point| (point - here).normalize_or_zero());
move_and_slide(tick.world, chaser, heading * 3.0, tick.delta);
```

`find_path` answers `None` when the target cannot be reached;
`find_path_closest` goes as near as it can. `NavSettings` also sets the
cell size (a quarter unit by default), the collision layers that count as
walls, and whether a path steps diagonally. `cargo run -p fanalor-core
--example topdown` is a chaser that follows you through a maze this way.

## 3D bodies

3D has its own pair, beside the 2D one and never touching it:

- **`Collider3D`** — `Sphere`, `Box`, `Capsule`, `Cylinder`, a
  `ConvexHull` of points, or a triangle `Mesh`, with an `offset` from the
  entity's origin. A mesh collider is for level geometry: on a dynamic
  body it is refused, and the inspector says so under the shape, unless
  it is `convex` (below).
- **`RigidBody3D`** — `Static`, `Kinematic` or `Dynamic`, as in 2D; its
  mass is a total in kilograms or a density in kg/m³, and each axis of
  travel and of turning can be locked.
- **`PhysicsMaterial`** — the same component as 2D's.

```rust
let crate_box = world.spawn();
world.insert(crate_box, Transform3D::from_translation(Vec3::new(0.0, 2.0, 0.0)));
world.insert(crate_box, Collider3D::cuboid(Vec3::splat(0.5)));
world.insert(crate_box, RigidBody3D::new_dynamic(10.0));
```

The 3D world steps in the same fixed tick, after 2D, and only while some
entity has a `RigidBody3D` (or the last one just went and what it touched
must end). `app.gravity_3d` is −9.81 m/s² along Y.

A body may have children that take no part in physics — a model, a
light, a camera arm — and they follow it. A body cannot be a child, in
either dimension, nor can a 2D collider: the hierarchy refuses the
parenting.

### Compounds

A `Collider3D` on a body's child — or grandchild, with no other body
between — is part of that body: a crate of three boxes, a chair of a
seat and four legs. The body is weighed from all of them at once (a
total mass is spread over their volume, its centre and its resistance
to turning summed as one shape) and moves them as one. A `Collider3D`
with no body above it is static, where the hierarchy puts it: a level's
walls under a `Level` entity move with it in the editor and collide
where they are drawn.

```rust
let chair = world.spawn();
world.insert(chair, SceneId::new());
world.insert(chair, Transform3D::from_translation(Vec3::new(0.0, 1.0, 0.0)));
world.insert(chair, RigidBody3D::new_dynamic(6.0));
world.insert(chair, Collider3D::cuboid(Vec3::new(0.25, 0.03, 0.25))); // the seat
let back = world.spawn();
world.insert(back, SceneId::new());
world.insert(back, Transform3D::from_translation(Vec3::new(0.0, 0.3, -0.22)));
world.insert(back, Collider3D::cuboid(Vec3::new(0.25, 0.3, 0.03)));
hierarchy::set_parent(&mut world, back, chair)?;
```

`CollisionLayers` and `PhysicsMaterial` on the body apply to every
collider of it that has none of its own. A `Mesh` collider can only be
part of a static compound, unless it is `convex: true` — the hull
wrapped round the mesh, which a moving body can use. Select a body in
the 3D view to see its colliders, and its children's, drawn as
wireframes; the inspector says under each collider which body it is part
of.

### Models with colliders

A model's import settings (chapter 14) make the colliders: `colliders:
Convex` gives each of its meshes a convex `Mesh` collider, `colliders:
Mesh` the exact triangles. With no body, a model is static level
geometry; add a `RigidBody3D` to an instance's root and it is a compound
of its meshes' hulls — a crate that lands and tumbles. A dedicated
server has no renderer to load models with, so there a model's mesh
colliders do not collide yet, and say so once.

### Layers, sensors and events

`CollisionLayers` and `Sensor` are the same components as 2D's. A
sensor detects without pushing; under a body it is its own thing — a
pickup radius on the player — and never meets the body it hangs from.

`tick.events_3d` lists what began and stopped touching, as
`tick.events` does in 2D, once per begin and once per end. A side is a
body, however many colliders of it touch, a static collider, or a
sensor:

```rust
for event in tick.events_3d {
    // The coin is a sensor: the player walking into it takes it.
    if event.touch == Touch::Began && event.other(player) == Some(coin) {
        tick.world.despawn(coin);
    }
}
```

### Sleeping

A body that has been still for half a second, with everything it rests
on, stops being simulated until something disturbs it — touches it,
moves it or what it rests on, gives it a velocity, changes its colliders
or its `RigidBody3D`, or moves a collider into it: a settled pile costs
almost nothing. `can_sleep: false` on a `RigidBody3D` keeps it awake.

Not yet in 3D: queries, continuous collision, characters and joints.
