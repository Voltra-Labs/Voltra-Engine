# Painting is a viewport mode while a layer is selected

Stage 25b. Godot's TileMap editor shape: with a paint tool armed and a
`Tilemap` selected, a drag paints instead of grabbing the gizmo and a click
paints instead of selecting. Unity's separate Tile Palette window owns the
scene view the same way while one of its tools is active.

**Keys are Unity's Tile Palette ones** — `B` brush, `U` rectangle, `D` eraser —
for the reason `W`/`E`/`R` are the transform keys. Godot's put the rectangle
on `R`, which is Scale here. Tool keys are ignored while the right button is
held, since that is the WASD fly chord and `D` is in it. `W`/`E`/`R`, or
selecting anything that is not a layer, disarms painting, so the toolbar never
shows a paint tool pressed over a gizmo.

**A stroke paints the segment, not the point.** A fast drag crosses several
cells per frame; the brush and eraser walk every cell from the previous
frame's (Bresenham) so the line has no gaps. A rectangle fills on release, and
refuses — whole, logged — anything over `MAX_FILL` (2²⁰) cells, so a mis-drag
across a zoomed-out view cannot freeze the editor.

**One stroke, one undo entry.** The history watches the selection and a stroke
edits only the selected layer, so it claims the open entry each frame it is
live, the gizmo's mechanism. The stroke carries its own tool, so a key pressed
mid-stroke arms the next one.

**The palette is the tileset's frames, drawn from the sheet thumbnail**, in
the inspector beside the tileset path. Picking a tile arms the brush if
nothing is armed. The brush is editor state, not a scene edit.

Not done, on purpose: a per-chunk mesh cache and camera culling (no level
makes the per-frame rebuild show yet), auto-tiling, animated tiles,
isometric/hex grids, per-tile solidity. (Culling landed in 33, animated
tiles in 38, auto-tiling in 39–40, the mesh cache in 44.)
