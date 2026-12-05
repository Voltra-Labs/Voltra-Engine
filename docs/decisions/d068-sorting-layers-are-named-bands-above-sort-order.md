# Sorting layers are named bands above `sort_order`

Stage 41. Unity's sorting layers: an ordered list of names, back to front
(`Background`, `Default`, `Foreground` unless `App::with_sorting_layers`
says otherwise), and a `sorting_layer: String` on `Sprite`, `Tilemap`,
`Text` and `ParticleEmitter`. The draw key is `(layer rank, sort_order,
entity index)` — `draw_key` takes the rank now — so `sort_order` orders a
drawable only among its own layer, and moving a whole band forward is one
edit to the list rather than to every sprite in it.

- **Compatible on disk:** the field defaults to `Default` and is not written
  when it is, so every scene already saved reads and draws as before.
- **One answer for draw and pick:** the list rides in `Sheets::with_layers`
  (the draw path and `UiFrame::sheets` both pass the App's), and
  `Sheets::rank` falls back to the default list when none is given, as tests
  and headless callers do. An unknown name sorts as `Default` and is warned
  about once. `Default` is always in the list: everything naming no layer is
  on it.
- **Project-wide, in a file** (stage 42): `assets/default.layers.ron`
  (`(version: 1, layers: [...])`), by convention as the input map is, read at
  startup by the editor and the game alike so the inspector offers the layers
  the game sorts by; hot reloaded. `App::with_sorting_layers` in code wins
  over it, as `with_actions` does. A broken file keeps the layers in use.
  `*.layers.ron` is its own asset kind — out of the scene list, shown as
  "LAYERS" in the browser.
- **The watcher now passes project files** (`*.input.ron`, `*.layers.ron`).
  It filtered by asset kind, and since `is_scene` excludes input maps, a
  running game never saw `default.input.ron` change — 27a's hot reload worked
  at the `App` level but no event ever reached it. Pinned by
  `tests/watch.rs::project_files_arrive_too`.
- The screen-space UI keeps its own order (`sort_order`, depth, index): it is
  drawn in its own pass, above the world, whatever the world's layers.
