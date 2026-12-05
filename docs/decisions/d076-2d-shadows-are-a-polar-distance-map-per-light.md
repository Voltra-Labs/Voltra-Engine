# 2D shadows are a polar distance map per light, nearest edge by `Min`

Stage 53. `ShadowCaster2D` (scene) blocks every `PointLight2D` whose
`shadows: Option<LightShadows>` (strength, softness) is set — Unity's
`ShadowCaster2D` + per-light shadow strength, Godot's `LightOccluder2D` +
`shadow_enabled`. Off by default on both sides, and not written.

- **The shape is the collider by default** (`CasterShape::Collider`): the
  entity's `Collider`, placed by its own `Transform` as the physics places
  it (a circle cut into 32 sides), or on a solid tilemap layer its
  generated boxes. A wall shadows where it blocks and the two cannot drift
  — the reason stage 51 rejected a second shape set for particles. A
  `Polygon { points, closed }` in the entity's space, carried by its
  composed matrix like a sprite, is there for the shape that should shadow
  differently; it is edited in the viewport (stage 55, below), and the
  viewport draws the selected caster's outline.
- **Which edges cast** (`lights::occluder`): an open line, every edge,
  both sides; a closed outline, only the edges facing *away* from the light
  unless `self_shadow`, so the shadow starts at its far side and its lit
  face stays lit — Unity's "Self Shadows" and Godot's cull mode as one
  switch. Winding is read from the signed area, so a mirrored transform
  does not flip it; a flat or two-point outline casts as a line.
- **The map** (`lights::shadows`) is Godot's 2D shadow atlas: one
  `R16Float` texture, four rows per shadowed light (right, up, left, down),
  a texel a direction through a 90° perspective projection centred on the
  light, holding the nearest occluder's distance over the radius. Each
  casting edge is an instance drawn as a quad filling the light's row in
  each quarter; the clipper keeps it to the quarter (`|x| ≤ w`) and in
  front of the light (`z ≤ w`, a near plane at 1e-4 radii), perspective
  interpolation finds where each direction hits the edge, and a `Min` blend
  keeps the nearest — **no depth buffer**, which the engine does not have.
  Half floats, because `Min` on `R32Float` needs `FLOAT32_BLENDABLE`.
- **The lookup** is in the accumulate pass: the pixel's quarter and
  direction pick a texel in its light's rows, taps across `softness`
  radians either side — each tap turned by its angle and looked up in its
  own quarter, so a penumbra crosses the seam between two rows — average a
  soft edge (thirteen taps, softness at most 0.1 rad so they stay a degree
  apart), and the light is kept by `1 − strength × shadowed`. The bias is
  1/512 of the stored distance (two half-float steps at least) plus 1e-5
  radii: relative, as the format's rounding is. Near the radius that is
  1/2048 of it, so a very large light resolves thin walls coarsely.
- **Culled per light on the CPU**: an edge casts for a light only if it
  comes within its radius; a shadowed light nothing reaches gets no row
  and is drawn unshadowed. Rows round up to a power of two so lights coming
  and going do not reallocate the texture every frame; past the device's
  texture height (a 2048-tall map holds 512 lights) the rest are drawn
  unshadowed and it is logged when it starts. Width is
  `Camera::shadow_resolution` (1024 a quarter by default, not written when
  default), clamped to the device.
- **Casters are gathered only when** a light in view casts shadows, and
  not culled by the view: an occluder outside it can throw a shadow in.
  They reuse the light gather's `WorldTransforms`.

Rejected: **shadow volumes into a stencil** (extrude each edge away from
the light, then mask the light's quad) — needs a stencil attachment per
light and one light per pass; **an SDF** of the occluders, ray-marched per
pixel (Godot 4's `GPUParticles2D` collisions, some 2D GI) — a second
representation to keep current for every edit, and soft edges are its
point, not ours yet; **a fragment loop over every edge** — needs storage
buffers in the fragment stage, which the lights deliberately avoid (they
run on WebGL2).

- Shadows from sprite alpha landed in stage 59, below.
- **Not yet**: contact-hardening penumbrae (a
  softness that grows with distance from the occluder), merging a solid
  layer's boxes into one outline (each box casts on its own; its inner
  edges shadow the tiles behind the first row, as Godot's per-tile
  occluders do). Editing a polygon's points landed in stage 55, and
  per-layer caster masks in 61a, below.

Pinned by `headless_shadows.rs` (dark behind a box and lit beside it, the
shadow widening along the near corners' lines; the box lit unless it
shadows itself; two lamps keeping their own rows; a light without shadows
ignoring the box; a weak shadow taking part of the light; a soft edge
fading over pixels a hard one does not; every quarter and the seam between
two, hard and soft), `lights::occluder` and `lights::shadows` unit tests (which edges
cast, culling, rows, overflow) and `shadow_caster` / `light` scene tests.

`assets/scenes/lights.ron` (stage 54) shows all of it: a shadowed lamp and
a shadowed spot light (since stage 56), both with a height for the studded
plaque's normal map (stage 57), an ember that casts none, pillars shadowing by their colliders, a turned
crate that shadows itself and a wire that is an open polygon with no
collider. Generated through `save` like `demo.ron`, and drawn by
`tests/lights_scene.rs` — with and without its casters — so a scene that
loads but no longer casts is caught. `cargo test -p fanalor-scene --test
lights_scene -- --ignored write_the_lights_preview` renders it to
`target/tmp/lights-preview.png` (Cargo's `CARGO_TARGET_TMPDIR`), for a
look without a window.
