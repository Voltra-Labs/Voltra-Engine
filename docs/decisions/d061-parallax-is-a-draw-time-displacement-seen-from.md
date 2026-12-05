# Parallax is a draw-time displacement, seen from the drawing camera

Stage 32. `Parallax { factor: Vec2 }` on an entity draws it and everything
under it as if the camera had moved only `factor` of how far it did — Godot's
`Parallax2D::scroll_scale`, per axis. `1` is the world, `0` is pinned to the
camera, `0.3` is far hills.

- **In `WorldTransforms::seen_from(world, camera)`**, not in each drawable:
  the composed matrices of a layer are displaced by `camera × (1 − factor)`,
  so sprites, tilemap layers and texts all get it at once, and a world with
  no `Parallax` pays one empty query. The nearest `Parallax` at or above an
  entity applies; they do not multiply.
- **The camera travels in `Sheets`** (`seen_from`), which both the batch and
  every pick already take — the reason `Sheets` is one parameter is that the
  draw and the click must ask the same question. The draw path passes the
  renderer's camera; the editor's pick passes the viewport's. The origin, the
  default, draws every layer where its transform says, so every caller that
  does not care is unchanged.
- **Physics does not see it.** A parallax layer is decoration; a collider
  under one stays at its transform. The gizmo edits the transform, so in the
  editor a dragged layer moves by its own offset from where it is drawn —
  acceptable for decoration, worth revisiting if layers get interactive.
- **Repeating** (stage 37): `Parallax::repeat: Option<Vec2>`, Godot's
  `repeat_size`. Each drawable under the layer is drawn again every period,
  at the offsets that cover the view plus one period of margin either side —
  computed per drawable from its own position, so a layer of several hills
  tiles as one. Per axis (`0` does not repeat on it), capped at
  `MAX_REPEATS` (64) per axis so a tiny period cannot flood the batch, and a
  single copy with no view (picks, tests). The batch asks once whether any
  layer repeats, so a world without one draws exactly as before. Picking sees
  the original only: the copies are the same decoration again. The
  platformer's hills repeat every 30 units, so the range never ends.
- **Under a turned camera** (stage 124) the displacement stays a
  translation; the view's turn applies after it, so every layer turns with
  the world about the camera's centre, and repeats cover the turned view's
  box.
