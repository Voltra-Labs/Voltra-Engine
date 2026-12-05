# Every shape is a hull grown by a radius; boxes and circles keep fast paths

Stage 75a. `Collider` gains `Capsule { half_height, radius }` — upright
along the entity's y, `half_height` the whole half height caps included,
so a box swapped for one keeps its feet where they were, and a circle once
it is no taller than wide — and `Polygon { points, radius }`, a
`ConvexPolygon` of at most eight points plus an optional rounding
(`#[serde(default)]`, so `Polygon(points:[…])` loads). Old scenes load
unchanged: the two variants are added, nothing is renamed.

- **One representation, Box2D v3's.** `Collider::world_shape` places any
  shape as a `WorldShape`: up to eight world points grown by a radius — a
  box its corners and no radius, a circle its centre and its radius, a
  capsule its two cap centres and theirs, a polygon its points (scaled,
  turned, re-wound under a mirroring scale) and its rounding. Bounds,
  outlines (`Collider::outline`, for the debug overlay, the editor and
  shadow casters), contacts and queries all start from it.
- **A polygon is convex by construction.** `ConvexPolygon::new` hulls
  whatever it is given (Andrew's monotone chain, near-duplicates welded,
  straight corners dropped, counter-clockwise) and refuses fewer than three
  corners or more than eight; it deserialises through the same check, so a
  file listing a concave outline loads as its hull and one listing no
  polygon is a component error naming why. Eight, a fixed array, keeps
  `Collider` `Copy` with no allocation per contact — Box2D's
  `B2_MAX_POLYGON_VERTICES` for the same reason.
  `ConvexPolygon::enclosing` cuts a larger hull to eight by replacing the
  edge whose neighbours meet with the least area added, so the result still
  covers every point: what a sprite's traced silhouette becomes (the
  inspector's **Fit to sprite**, through `shadow_caster::sprite_silhouette`).
- **Contacts by kind of pair, not by pair of variants** (`narrow/`):
  polygon–polygon is `b2CollidePolygons` — the separating axis over both
  shapes' normals with the same `FLIP_BIAS` hysteresis, clipping while the
  cores overlap, and once only the rounding overlaps the faces' closest
  points (corner against corner one point along their line); separations
  subtract both radii and each point sits midway between the surfaces.
  A capsule is a two-cornered polygon there, as Box2D makes it against a
  polygon. Anything against a circle goes by its nearest feature
  (`b2CollidePolygonAndCircle`, a segment's nearest point for a capsule);
  capsule–capsule is `b2CollideCapsules`, the two segments' closest points
  clipped to two points where they lie alongside. The general code is
  pinned to answer as `box_box` does over 400 random box pairs.
- **The fast paths stay, measured.** Per pair, `box_box` takes 114 ns and
  the polygon code on the same boxes 284; `box_circle` 28 against 122 —
  building a hull's normals is most of the difference. Boxes and circles
  are most of a level, so `box_box.rs`, `box_circle.rs` and `circle.rs`
  keep their pairs and everything else goes through the hulls.
- **Casts with a capsule or a polygon are conservative advancement over
  GJK** (`query/shape/advance.rs`, `geometry/distance.rs`, Box2D's
  `b2ShapeDistance`): measure the gap between the cores less the radii, move
  as far as it allows at the speed it closes, again. Under a translation the
  gap is convex in time, so a step never overshoots and a gap that is not
  closing never will — which gives "touching is not hitting" for free. Once
  the nearest points lie on an edge, the normal is that edge's: two shapes a
  hair apart have nearest points whose difference is mostly rounding. The
  closed forms for box and circle pairs stay. Rays into a rounded hull take
  the first entry into its convex pieces — the core, a rectangle out of each
  face, a circle on each corner — each exact.
- **Inertia from the shape, about the transform's origin**
  (`solver/inertia.rs`): `b2ComputeCapsuleMass`, and `b2ComputePolygonMass`
  moved to the origin by the parallel axis theorem (a rounded polygon is
  approximated by pushing its corners out, as there). A body's mass sits at
  its transform's origin for every shape — a centre of mass offset would
  move every anchor in the solver — so a dynamic polygon is drawn around its
  origin; a static one can sit anywhere.
- **A character grows round** (`character::inflated`): a circle, a capsule
  and a polygon by their radius plus the skin, which is exactly the
  Minkowski sum; a box keeps growing square, so a box character stands on a
  ledge's very edge as before. A capsule character crosses a floor of tiles
  without a step: its rounded bottom meets no corner as a wall.
- **Particles see boxes and circles**, CPU and GPU alike: a capsule is
  exactly its middle box and two caps, a polygon the turned box around its
  points — the one shape that is not a union of the two, and the corner too
  square is the visible cost.
- **The inspector** has a Collider section: the kind (switching keeps about
  the same size), the sizes, a polygon's points (an edit that would make it
  concave stops at the last convex outline, so a point never vanishes under
  the pointer), add and remove, and Fit to sprite. The viewport draws every
  shape through `debug::draw`.

Rejected: **`center_offset` on the capsule** — no other shape has one, and
the transform is where a shape sits; **a `Vec` of points** — an allocation
per collider clone and `Collider` no longer `Copy`; **folding boxes into
the polygon code** — measured above; **GJK/EPA for the manifold** — it gives
one point and a manifold still has to be clipped, as before; **exact swept
SAT for polygons** — it does not extend to rounded shapes, and conservative
advancement is the time of impact the next stage needs anyway.

Pinned by `fanalor-scene`'s `collider/tests.rs`, `collider/polygon.rs`
(hulled in any order, collinear and inner points dropped, eight enforced,
`enclosing` covering a circle within 12 %, RON as a list, a file of no
polygon an error) and `world_shape.rs` (a capsule's outline); physics'
`narrow/polygon.rs` (two points on a polygon floor, the box agreement, a
rounded polygon's separation and midpoint, corner on corner, a capsule lying
and standing, far from the origin), `narrow/round.rs`, `narrow/capsule.rs`,
`geometry/` (segments, GJK), `solver/inertia.rs`, and `tests/shapes.rs`:
every query for every shape and every shape cast at every shape, a capsule
cast onto a turned polygon, a cast from inside and a slide along a touch, a
ray on a cap, a hexagon stack and two lying capsules settling asleep, a
hexagon rolling down a slope, a capsule character up a polygon slope and
across tiles, a polygon sensor and a one-way polygon.
