# Normal maps are a second pass over the batch, read by lights with a height

Stage 57. `Sprite::normal_map: Option<AssetPath>` (Unity's `_NormalMap`
secondary texture, Godot's `CanvasTexture` normal) and
`PointLight2D::height: Option<f32>` (Godot's `Light2D` height). Both off
by default and not written.

- **One store, a linear view.** A normal map is an ordinary texture in
  `Textures`, bound through its non-sRGB view: `Texture::raw_view` already
  existed for egui, and `Textures::raw_bind_group` keeps a second bind
  group beside every colour one (made, swapped and reloaded together).
  Sampling a normal map through the sRGB view would decode data as colour
  and bend every normal — the double-conversion trap in its other form.
- **A second pass, not a second attachment** (`normals::NormalPass`): the
  batch's mesh ranges are drawn again, in painter's order, into an
  `Rgba8Unorm` normal buffer (`n · 0.5 + 0.5`, alpha 1 where drawn).
  Ranges without a map bind a stand-in facing the screen, so they still
  cover what is under them. Coverage is an alpha test at 0.5, not a blend:
  a sprite more than half transparent leaves the normals under it, and a
  fade crosses over at once. The normal map's own alpha is ignored (height
  packed there does not flatten it). GPU particles are not drawn, so the
  pixels they cover keep the normals of what is under them. The scene pass is
  untouched, and the pass is recorded only when the frame's lighting has a
  light with a height **and** some range has a map.
- **The tangent frame comes from screen-space derivatives** of the world
  position and UV (`dpdx`/`dpdy`), so a turned, scaled or flipped sprite
  needs nothing in its vertices — `Vertex` stays as it is for every other
  pipeline. Red follows the image's +u, green its up (−v), OpenGL's
  convention. A mirrored sprite mirrors its normals.
- **The light reads it** in the accumulate pass (group 2): a light with a
  height multiplies by `max(N · L, 0)`, `L` towards a point `height` above
  it. **A pixel no normal map covers faces the screen**, `(0, 0, 1)` —
  Godot's and Unity's rule — so a mapped sprite's flat parts match a plain
  sprite beside it; a light with a height dims what is far from it, which
  is the price of the model and why the height is per light and opt-in. No
  height, no change from before.
- `SpriteRange::normal` is part of what splits a batch run. Tilemaps carry
  their layer's since stage 60b (below); text and particles carry none.
- **A normal map that will not load is drawn flat**, not as the checker's
  colours read as normals: `Textures::is_broken` marks a handle holding the
  checker (until a reload repairs it), the draw list leaves its normal map
  out, and `Sprite::set_normal_map` says so by the normal map's name. A
  height of zero or less is no height; the inspector says "ignored".
- The height is in the light's entity units, scaled with it like the
  radius.

Rejected: **a second colour attachment on the scene pass** (MRT) — every
frame would pay for it, and the GPU particle pipeline would need the
attachment too; **a tangent per vertex** — a wider `Vertex` for every
pipeline to serve one; **a separate linear texture store** — two caches
for one file, and a hot reload that must know which to refresh.

- **Tilemaps (stage 60b)**: `Tilemap::normal_map`, one per layer, laid out
  as its sheet is — every tile samples it at the UVs it samples the sheet,
  so frames, flips and animated tiles need nothing of their own. A tile
  drawing the placeholder (a frame the atlas lacks) is flat rather than
  shaded by the wrong texels. The quads go through `batch::Surface`
  (texture, normal map, light layers), which is what a quad joins a run by;
  the chunk cache keeps only geometry and UVs, and the surface is applied
  as the chunk is copied in, so giving a layer a normal map or changing
  its light layers rebuilds no chunk. Resolved, preloaded and hot-reloaded
  with the sheet; the inspector has the path field under the sheet's.
- **Not yet**: normal maps on text (a glyph atlas has no sensible one), a
  per-light normal strength, specular, blending normals by coverage,
  particles writing their own (flat) normals.

Pinned by `headless_normals.rs` (normals towards the lamp lit and away
dark; a mirrored quad mirrors them; flat faces the screen; no height
ignores them), `lights_scene.rs` (the sample scene's studded plaque: the
lit side of a stud brighter than its far side, both alike with the map
stripped — resolved through the real `Textures`, so the linear bind group
is on the path), and batch, sprite and light unit tests; a layer's normal
map by `tilemap::cache_tests` (on every range, cached, view-edge and
uncached, also given after its chunks were cached; the placeholder flat)
and the format test (saved by path, left out when absent).
