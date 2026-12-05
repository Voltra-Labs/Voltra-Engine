# Light layers are bits, drawn into an inverted buffer the lights test

Stage 58. `Sprite::light_layers` / `Tilemap::light_layers` (default the
first bit) and `PointLight2D::layers` (default every bit): a light lights a
surface only if they share a bit — Godot's `light_mask` and item cull mask.
Bits rather than Unity's "target sorting layers": the sorting layers order
drawing, and coupling who is lit to draw order would make moving a sprite
in front of another change its light. Defaults are not written, and a scene
that never touches them lights exactly as before.

- **A third pass over the batch** (`light_layers::LayerPass`), shaped like
  the normals pass: the mesh ranges into an `R32Uint` buffer, a small
  uniform per distinct mask this frame, coverage alpha-tested at 0.5.
  GPU emitters too since stage 60c, below. Recorded only when a lit frame
  has a light that leaves a layer out.
- **Stored inverted** — the layers a texel is *not* on — so the zero a
  buffer is cleared to, and the zeroed 1×1 stand-in bound when the pass did
  not run, put the background and everything on every layer. No upload is
  needed for the stand-in.
- **The light tests it first**: `(light.layers & ~excluded) == 0` returns
  nothing before any falloff, shadow or normal work. The mask is an
  instance attribute (`Uint32`); the buffer shares group 2 with the
  normals (`lights::scene_input`, binding 1) since stage 62, which freed
  group 3 — the fourth and last WebGPU guarantees — for a light's cookie.
- `SpriteRange::light_layers` splits batch runs; a tilemap's tiles carry
  the layer's on every path (cached chunks, chunks on the view's edge, the
  uncached mesh).
- **Text and particle emitters (stage 60c)**: `Text::light_layers` and
  `ParticleEmitter::light_layers`, default the first bit and not written,
  as a sprite's. Glyphs and CPU particles are batch quads and carry it
  through `batch::Surface`. A GPU emitter carries it on its
  `GpuEmitterDraw` / `SceneDraw::Particles`, and the layer pass draws it
  through a second pipeline: `particles_draw.wgsl`'s own vertex stage with
  a layers fragment appended to the module (`particle_layers.wgsl`), so a
  particle lands on the same texels in both passes without a copy of the
  vertex code. Built only with the GPU particle pipelines, whose draw
  layout it binds as group 2 (the mask is group 3); without them every
  emitter is on the CPU and in the batch anyway. Coverage is the same
  alpha test, so the faint edge of a soft particle keeps the layers under
  it — the rule every surface follows. A screen-space HUD's text is never
  lit and has none.
- A surface on **no** layer (mask 0) is lit by nothing, even a light of
  every layer: the pass also runs when such a range is drawn.
- The buffers' 1×1 stand-ins are read with the pixel clamped to their size,
  so a frame that did not draw one reads defined texels on every backend.
- The inspector folds the 32 toggles away (`light_layers` widget) on
  sprites, tilemaps and lights.
- **Shadow casters (stage 61a)**: `ShadowCaster2D::layers` — Godot's
  occluder light mask — default every bit and not written, so an untouched
  scene shadows as before. `Occluder::layers` carries it; `Edges` keeps it
  per shape and `casting` skips a shape sharing no bit with the light
  before any geometry, so a light no caster of its layers reaches gets no
  shadow-map rows at all. A caster on no layer blocks nothing. Inspector:
  a folded "blocks light layers" toggle under the caster's shape.
- **The ambient per layer** is a global light (stage 61b), below.

Pinned by `headless_light_layers.rs` (a layer-2 lamp lights the layer-2
quad and the background, not the layer-1 quad; every layer lights both; no
layer lights nothing), `headless_shadows.rs` (a box on layer 2 shadows a
lamp sharing it and not one that does not), the occluder and shadow-plan
tests (no shared bit, no edge and no row), `headless_particles.rs` (a GPU emitter writes its
own layers over the sprite under it, the sprite's elsewhere), instance,
batch, text and particle unit tests.
