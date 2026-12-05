# A global light adds to the ambient, for the pixels of its layers

Stage 61b. `GlobalLight2D { color, intensity, layers }` — Unity URP's Global
`Light2D` — on any entity, its place ignored. **An addition, not a
replacement**: the camera's `ambient` stays what every pixel of a lit frame
gets, and each global light adds its colour where what was drawn shares one
of its light layers. Unity's global light instead *is* the ambient of the
sorting layers it targets (one per layer, a layer without one is black);
ours keeps the camera as the one switch that makes a frame lit (stage 52)
and the one ambient a scene without layers needs, and layers lift from it.
A darker layer is had by lowering the camera's ambient and lifting the
rest.

- `fanalor_render::GlobalLight` in `Lighting::globals`; `light::gather`
  collects them (all of them — they are not in any view) only into a lit
  frame. One that gives nothing (no intensity, no colour, no layer) is
  left out.
- **Drawn** by `lights_global.wgsl`: one full-screen triangle per light,
  instanced from a vertex buffer (WebGL2 again), added onto the light map
  right after its clear, through the accumulate pass's blend. It reads the
  same light-layer buffer the point lights do (group 0 here) and gives
  nothing where the pixel shares no bit — the background, drawn by nothing,
  is on every layer and gets every global light.
- A global light of every layer is more ambient and needs no layer buffer;
  one that leaves a layer out makes `Lighting::uses_layers` true, so the
  layer pass runs for it as for a picky point light.
- Editor: "Spawn global light" in the Scene menu; an inspector section
  (colour, intensity, the folded light-layer toggles) that says it needs a
  lit camera.

Rejected: **an ambient per layer on the camera** (a list of mask/colour
pairs) — a second place to look for lighting, and it would not merge into
prefabs or be spawned from a tick like a component does; **replacing the
ambient per layer** — a pixel on two layers would need a rule for which
wins, an addition has none.

Pinned by `headless_light_layers.rs` (a layer-2 global light lifts the
layer-2 quad and the background to ambient + glow and leaves the layer-1
quad at the ambient; one of every layer lifts both; `uses_layers` follows
point and global lights), `global_light::tests` (gathered when it gives
light; default layers not written) and `light::tests` (only into a lit
frame).
