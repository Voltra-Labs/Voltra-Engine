# Sprites are drawn as instanced quads, and every speed-up is a measured one

Stage 108. Stage 107's budgets met where the numbers allowed, each change
kept only when `cargo xtask bench --compare` showed it (best of three runs a
side, the same shared machine, one session: `before` is merge-107 plus the
text fix, `after` is this stage). The budgets table above has the result.

**Quads are instances.** A `SpriteBatch` quad — sprite, tile, glyph, CPU
particle, interface piece — is one `QuadInstance` (`fanalor-render/quad.rs`):
corner 0, the two edges leaving it, the same three for the UVs, and a
colour, 64 bytes. The vertex stage makes the six corners from
`@builtin(vertex_index)` (`shaders/quad.wgsl`, prepended to every
sprite-batch shader). A quad was four `Vertex`es and six indices, 152 bytes
written per sprite per frame and uploaded. Any 2D affine transform keeps a
rectangle a parallelogram, so nothing is lost: turned, sheared, flipped,
parented, a tile turned a quarter (an affine UV map). Corners some caller
made up that are no parallelogram are drawn as two triangles instead
(`batch/placed.rs`), so `push_quad` still takes any four corners. Lines,
polygons and trails stay indexed triangles. Bevy draws its sprites as
instances since 0.13 for the same reason, and Godot 4's canvas renderer
batches rects into per-instance arrays; Unity's dynamic batching expands
on the CPU, which is what we measured as too slow.

- A `SpriteRange` (and `MeshDraw`) now draws `Primitives::Quads(range)` or
  `Primitives::Triangles(range)`, one kind a range; a run never grows across
  a change of kind, keeping painter's order exactly.
- Each sprite-batch shader has two vertex entry points over one fragment
  stage, built as a `SpritePipeline` pair (`pipeline/sprite.rs`): the flat
  colour pipeline, the light-layer and normal passes, and every material —
  `material::compose` puts the quad stage in the prelude, so material
  sources are unchanged. Light layers and normal maps read the same
  corners.
- WebGL2: instancing and `gl_VertexID` are core; a draw's first instance is
  emulated by wgpu's GL backend, which offsets the instance buffer's binding
  (`wgpu-hal` `gles/command.rs`, `prepare_draw`). Both Playwright tests
  (`first-frame.mjs`, `materials.mjs`) pass on WebGPU and WebGL2.

**Kept buffers.** `MeshBuffers` (`mesh/buffers.rs`) holds the batch's three
GPU buffers from frame to frame, rewritten with `Queue::write_buffer`, grown
to the next power of two and cut back below a quarter use. The window and
viewport paths write the world's batch into it (`SpriteBatch::upload_into`);
one-off draws (screenshots of camera shots, tests) keep `upload`. Bevy's
`RawBufferVec` and Godot's canvas buffers are the same idea. Several writes
before one submit would overwrite each other, which is why the camera-shot
path, which submits per shot, keeps fresh buffers.

**What each change bought** (100k sprites unless named; best of 3):

| Change | Before → after |
| --- | --- |
| Instances + kept buffers | `batch/upload/100k` 8.9 → 1.0 ms; `tilemap/cached` 0.72 → 0.31 ms; `batch/sprites/100k` *slower*, 14.7 → 17.9 ms: the parallelogram check per quad and an enum of 132 bytes moved per push, until the next rows |
| Sprite and tile quads built without the parallelogram check (rectangles by construction), the batch's list built by plain loops instead of an eight-deep iterator chain, the last sorting layer's rank kept, no list allocated per entity for parallax copies | sprites 17.9 → 9.6 ms (probe) |
| `Transform::matrix` skips `sin_cos` for an unturned transform (the same bits: sin ±0 = ±0, cos 0 = 1; pinned by a test) and `WorldTransforms` reuses its storage and the queried transform | transforms 3.5 → 0.9 ms of it |
| The ECS keys its storages by `TypeId` with `FastHasher`, not SipHash — every `get` and `query` hashed one | sprites → 6.0 ms; `physics/step` 0.77 → 0.55 ms, `physics/pile` 0.44 → 0.35 ms, `ui/layout` 0.30 → 0.23 ms for free |
| `UiLayout` maps on `FastHasher`; an element its stack already placed skips the hidden-ancestor walk | `ui/layout` 0.23 → 0.10 ms |
| `ron` 0.12.2 → 0.12.3 | `scene/parse/250` 96 → 3.4 ms, `parse/500` 377 → 6.6 ms (linear), `scene/load` 97 → 4.5 ms |
| A font's `rustybuzz::Face` kept with its bytes (`self_cell`) instead of made per layout, and shape plans kept per face, direction, script and language | `text/layout/labels-100` 1.54 → 0.77 ms; `paragraph-1k` 347 → 325 µs |
| A `query2` that returns early when no entity holds the second type | no change measured: not kept |

**Scenes: an upgrade, not a parser of our own.** `ron` 0.12.3 (released a
month before this stage) bounds `next_bytes_is_float`'s search for `..` to
the number's own characters. The other options were worse: parsing
components typed would need the registry at parse time and still read
unknown components raw; a pre-pass handing the parser per-component slices
leaves one large component (a tilemap) quadratic. The file format and the
`RawValue` round trip are unchanged; 0.12.3 also trims non-comment
whitespace around a nested `RawValue` on read, which only makes a re-saved
file's unknown components stop gaining blank space. The public load API is
untouched (stage 109 builds on it).

**Text.** Stage 91's shaped layouts made both text rows ten times their
budgets, which were written for the old layout. Shaping is now cheaper per
call (above) and the budgets say what each case costs: a changed text pays
the uncached row once, and every frame after pays the cached row — a hash
and a compare. The new `-cached` rows' thresholds (25 %) are a first guess,
to be re-set from `fanalor-bench noise` once CI has runs of them.

**100k sprites at 60 fps, by hand.** This machine has no GPU, so the claim
on the reference GPU stays unmeasured. What could be measured, headless on
lavapipe (a CPU rasterizer on the same 4 shared cores), 100k unit sprites
all in view through `Headless::screenshot`: 47 ms a frame at 320×180,
56 ms at 1280×720 (10k sprites: 5 ms and 11 ms; none: 0.7 ms and 5.5 ms).
The CPU's share of it — batch 6.3 ms plus upload 0.6 ms — is under half a
60 fps frame; the rest is lavapipe running the vertex and fragment stages
in software. Stage 131a measured it in a window on an RTX 4060 Ti (below):
the GPU's share is 0.19 ms, the CPU's 13 ms.

Pinned by `fanalor-render`'s `quad.rs` tests (layout matches the struct,
corners round-trip, a turned tile's UVs, a kite refused) and
`tests/headless_quads.rs` (an instance draws what its two triangles draw,
texels and all; quads and triangles keep painter's order between them;
kept buffers grow, are reused, shrink, and draw the last write), the scene
batch, cull, material, tilemap-cache (cached and fresh are the same
instances) and `placed.rs` tests, `transform.rs`'s bit-for-bit test, every
headless screenshot test of `fanalor-scene` and `fanalor-render`, and the two
Playwright tests on both backends.
