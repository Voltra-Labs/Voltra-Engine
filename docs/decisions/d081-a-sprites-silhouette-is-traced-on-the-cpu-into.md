# A sprite's silhouette is traced on the CPU into ordinary occluders

Stage 59. `CasterShape::Sprite` — Unity's "Use Renderer Silhouette": the
outline of the sprite's opaque texels casts. **Traced, not rendered**: the
outline becomes the same `Occluder` polygons a collider or a polygon gives,
so the shadow map, culling, self-shadowing and softness need nothing new.

- **`fanalor_assets::Silhouettes`** decodes a texture once (from the asset
  root, beside `Textures`, which keeps no pixels on the CPU) and traces each
  rectangle of it once: the sides between texels at or past half alpha and
  the rest become directed edges with the opaque side on the right, linked
  into loops, always taking the rightmost turn where a corner has two ways
  out (islands touching diagonally stay two loops); only outer loops are
  kept (a hole's edges would shadow its own inside), then Douglas–Peucker
  at 0.75 texel turns a staircase into its slope. A shape smaller than that
  keeps its texel edges. Deterministic. The alpha a texel must reach is the
  caster's (`CasterShape::Sprite { alpha }`, half by default), and part of
  the cache key. A sheet's pixels stay decoded for the store's life, for
  the frames still to come.
- **Keyed by texture and the rectangle the sprite draws now**
  (`shadow_caster::silhouette_key`, one function for the tracing and the
  reading): an animated sprite's frames are traced as they come up and its
  shadow follows the frame. A frame that is not there (the sprite draws the
  placeholder) traces nothing. `prepare` traces what this frame's casters need
  before the lighting is gathered.
- **Carried onto the quad** by the affine map from texture UV to the quad's
  corners, read off the quad itself, so flips, regions, atlas frames and
  pixels-per-unit all land where the sprite is drawn.
- Hot reload forgets a path's pixels and outlines; they are traced again
  when next asked for. A texture that will not load is logged once and
  casts nothing.
- `light::gather` and `shadow_caster::occluders` take an optional
  `SpriteShapes` (sheets + silhouettes); without it a sprite caster casts
  nothing — which is what headless callers that never load textures get.
- Editor: "Use sprite silhouette" on a textured sprite's caster (its alpha
  threshold editable, a warning when there is no textured sprite), and
  back to collider or own polygon; the selected caster's outline in the
  viewport is its traced silhouette (`UiFrame::sprite_shapes`).
- **Holes are left out on purpose.** In 2D a hole is enclosed by the
  shape, so no ray from a light outside it reaches it without crossing
  the shape — tracing holes would change only a light placed *inside* a
  hole, and would put their edges into every other light's row for
  nothing. Revisit when a scene puts a lamp in a hole.
- **Not yet**: a simplification tolerance per caster, decoding sheets off
  the main thread.

Pinned by the tracer's unit tests (a square is four corners, a staircase
its slope, islands apart and holes out — also when they touch only at a
corner — a rectangle in its own units, the threshold deciding, nothing
traced from nothing), the store's (traced on demand, forgotten on
reload, a missing file traces nothing) and the scene's (the outline lands
on the drawn quad, mirrored when flipped; nothing without silhouettes, a
texture or the frame it asks for). The shadow from an occluder is pinned by `headless_shadows.rs`.
