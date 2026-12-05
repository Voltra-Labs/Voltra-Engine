# Tilemap chunks are cached between frames, and so is the batch

Stage 44, measured first with `batch_stress`: a 32 768-tile layer wholly in
view cost 3.6 ms a frame to rebuild, every tile's frame resolved through its
atlas again. Now 0.26 ms.

- **`TileMeshCache`** (scene, owned by the app's draw path), keyed by layer
  entity, parallax copy and chunk — Godot's per-quadrant canvas items at our
  storage and culling grain. Two levels: **local quads** (corners, UVs,
  texture) and **world vertices** for the last matrix and colour, so a layer
  that moves re-transforms but never re-resolves a frame.
- **Stale by stamp, not by flag**: the layer's cell `Revision`, tile size,
  sheet and atlas handles, `Atlases::generation()` (bumped by a reload under
  the same handle), the placeholder, the animation definitions, and — only
  for a chunk holding an animated tile — the frame each animation is on.
  Two consumers could not share a dirty flag; a stamp each remembers can.
- **Same batch, always**: a chunk wholly in view is copied; one straddling
  the view's edge is pushed quad by quad from its local quads, so each is
  culled as before. The tests build every frame both ways and compare — an
  edit, a move, a recolour, a resize, the clock, a new animation, an atlas
  reload, parallax copies. `SpriteBatch::from_world` stays uncached.
- **Entries a build did not draw are dropped** at its end: despawned
  layers, erased chunks, chunks scrolled away. Memory follows the screen.
- **The batch's buffers are kept too** (`SpriteBatch::rebuild`): with the
  cache in place, allocating a fresh megabyte-scale batch each frame was
  most of what was left — 2.1 ms of the 2.4.
