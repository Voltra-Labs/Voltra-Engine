# The `before` side is captured at the top of the frame

Unreal opens an `FScopedTransaction` before the mutation because retained-mode UI
can. An immediate-mode `DragValue` has already written its new value by the time
it reports `dragged()`, and egui only reports a drag past its threshold, so a
scope opened there is several pixels late.

`History` instead watches the selection from the top of the frame, and a panel
`claim`s the open edit by name each frame the interaction is live; the entry
closes on the first frame no claim arrives. That is what makes a gizmo drag one
`Ctrl+Z` instead of one per frame. Actions the watcher cannot see — spawn,
delete, `Clear` — open and close their own entry with `begin` / `commit`, and a
spawn hands its id to `commit_including` because it has none to name at `begin`
time.

The claim rule has one hole worth knowing: a widget that edits through a popup
is neither dragged nor focused while the value moves, so the colour button
claims on the popup being open instead. Any future popup-driven field needs the
same treatment.

`watch` is also what "a new frame" means, and it clears the recorded flag an
undo sets. Relying on `end_frame` to consume that flag left an undo taken
outside a watched frame swallowing the next frame's real edit.
