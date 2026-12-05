# A shadow shape is edited as a viewport mode, in the entity's space

Stage 55. Unity's "Edit Shape" on `ShadowCaster2D` and Godot's polygon
editor for `OccluderPolygon2D`, in the shape the tilemap paint mode already
has (`crate::shape_edit`): the inspector's **Edit shape** turns it on for
the selected caster's polygon, and while it is on the viewport's pointer
belongs to the handles — no gizmo, no click-to-select. A drag on a point
moves it; a press on an edge's midpoint inserts a point there, and a drag
goes on to move it; a right click on a point removes it, down to two for a
line and three for an outline. `Esc` (wherever the pointer is, unless a
text field has the keyboard), the button again, a transform or paint tool
from the keys or the toolbar, or a selection that is not that caster with
a polygon turns it off. An undo or redo ends a drag in progress, so the
pointer does not write over what it restored. Dropped assets and the
collider overlay keep working meanwhile.

- **Points stay in the entity's space**: the pointer goes in through the
  inverse of the composed matrix, so a scaled, turned or parented caster
  is edited where it is drawn and stored as authored. Only a matrix with
  no inverse (scaled to nothing) is refused; a tiny caster is fine.
- **Hit-tested in screen pixels** (`shape_edit::handle`), as the gizmo is,
  points before midpoints, so the targets keep their size at any zoom.
- **One drag, one undo entry**, claimed every frame it is live, as a gizmo
  drag and a paint stroke are.
- **Where a polygon starts**: `shadow_caster::starting_polygon` — the
  entity's collider outline as it casts now (a circle as 16 points), taken
  back through the inverse of the composed matrix so the shadow does not
  move (a circle stays round on a non-uniform scale, as the physics keeps
  it), else its sprite's quad. "Casts shadows" on an entity with a sprite and no collider
  adds a polygon caster from the quad; "Use own polygon" switches a
  collider-shaped caster to that start and opens the editor; "Use collider"
  goes back.
- **Not yet**: moving several points at once, snapping, numeric entry,
  editing a solid layer's caster (its boxes are generated).

Pinned by `shape_edit::handle` (hit tests, insert, remove floors) and
`shape_edit` (when the mode turns itself off) unit tests and
`shadow_caster::starting` scene tests. The pointer interaction itself is
egui glue with no harness here; not verified in a window.
