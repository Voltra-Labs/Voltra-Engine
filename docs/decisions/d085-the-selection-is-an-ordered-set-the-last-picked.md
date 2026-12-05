# The selection is an ordered set, the last picked its primary

Stage 63a. `editor::Selection` replaces `Option<Entity>`: each selected
entity once, in the order picked, the last the **primary** — Unity's
`Selection.objects` and `activeObject`, Godot's last-selected node. The
primary is what the inspector edits and what every one-entity action acts
on (painting a layer, editing a caster's shape, making a prefab, the
gizmo until 63b); the set is what Delete removes, what the history watches
and what an undo or Stop puts back.

- **Picking**: a click selects one; Ctrl (Cmd) toggles one; Shift in the
  hierarchy takes the rows between the primary and the clicked one, in
  the order they are shown (applied after the tree's walk, which is the
  only time that order is known), and in the viewport adds one. A click on
  empty ground clears unless a key is held.
- **The box** (`editor::marquee`): a left drag that starts on nothing the
  gizmo takes draws a box, followed in world units, and on release takes
  in `fanalor_scene::pick::entities_within` — an entity whose drawn shape
  (quad, text box, a layer's tiles) lies **wholly** inside, or, with
  nothing drawn (a light, a camera, an empty parent), whose origin does.
  Figma's and Inkscape's rule rather than Unity's "touches": a box across
  a level must not take the ground layer every time. Bottom of the draw
  order first, so the topmost is the primary. Shift or Ctrl at release
  adds.
- **Outlines** (`view::selection`): with more than one selected, each
  selected entity's drawn shape is outlined, the primary brighter; a lone
  selection is left to the gizmo, as before.
- **Undo** keeps the selection by identity on both sides of an edit, as a
  list (`Edit::selected_before/after: Vec<SceneId>`), and puts the same
  set and the same primary back. The play snapshot does the same.
- **Delete** (`editor::delete`, the inspector's button and the Delete
  key, not while a text field has the keyboard): every selected entity and
  everything under each, one entry; a child selected with its parent is
  recorded once.
- The inspector edits what the selection shares (stage 125, below); it
  says "N selected, the last picked shown" when more than one is.

Rejected: **a hashed set** — the primary would be arbitrary and an undo
could put back a different one; **"touches" for the box** — see above.

- **The gizmo carries the set (stage 63b).** It sits on the primary and
  the drag works out where the primary goes, as before; every other
  selected entity takes the same change about the primary's pivot
  (`gizmo::follow`) — Godot's rule, and Unity's "Pivot" handle with its
  active object. A move moves each by the same amount; a turn swings each
  round the primary and turns it by the same angle; a scale stretches each
  one's offset along the primary's axes and multiplies its scale by the
  same factors (a collapsed axis on the primary scales nothing rather
  than dividing by zero). World transforms, captured when the grab
  begins, turned back into local ones as the primary's are; an entity
  under another selected one is left to ride on its parent, which would
  otherwise move it twice. The history already watched the whole set, so
  the drag is one entry. Rejected: Unity's "Center" handle, a pivot at the
  selection's middle — a second mode to explain, and the primary is where
  the handles are drawn.
- **Duplicate, copy and paste (stage 63c, `editor::clipboard`).** A copy
  is the selection's tops (`Selection::tops`: no selected entity above
  them — a child copied with its parent is copied once, under it) and
  everything under each, recorded as a save records them, with each top's
  parent by id and its place in the world. A paste spawns them as a
  prefab's copies are spawned (`prefab::spawn_scene`: fresh ids, links
  inside remapped, links out cut), then puts each top back under its old
  parent if the scene still holds it — a duplicate lands on its original,
  as in Unity and Godot — or where it stood in the world if not, as a
  paste into another scene does. One undo entry each, selecting what it
  made. Ctrl+D, Ctrl+C, Ctrl+X (a copy, then a Delete) and Ctrl+V, and
  Duplicate / Copy / Delete in the Edit menu.
- **The clipboard is the system's, as text**: a header line
  (`fanalor-entities 1`) then the copy as RON. egui hands over a paste only
  as `Event::Paste` with the clipboard's text, and only when it has some
  (egui-winit 0.35 `lib.rs`: Ctrl+C/X/V become `Copy`/`Cut`/`Paste`, never
  key events), so a clipboard of the editor's own would never hear Ctrl+V.
  As text it also pastes into a second editor window. Text without the
  header is ignored; with it, it is parsed as a scene file is, through the
  same registry (a component the build does not know survives as
  unknown), capped at 16 MiB.
- **Editing many at once (stage 125, `editor::multi_edit`).** The
  inspector still draws the primary — every section edits one `&mut T`,
  and a game's components are edited as their RON — and what that did is
  turned into an edit of the rest, through the registry rather than per
  panel. Before the sections draw, `MultiEdit::begin` takes the
  primary's components as `SerialTree`s (`format::serial_tree`: the
  type's serializer calls recorded, names and all, replayed into RON byte
  for byte); after, `finish` takes them again, finds where they differ
  (`differences`: the deepest places where the shapes still agree — one
  float of `half_extents`, or the collider itself when a box became a
  circle) and writes **only those places** into each other entity's own
  tree, loaded back through the registry. Unity's `SerializedObject` over
  several targets, with property paths; Godot's `MultiNodeEdit`, which
  sets the one property on every node. Chosen over a per-field wrapper
  every panel would opt into because it needs nothing of forty-odd
  sections and holds for a game's components unchanged — a field edited
  inside a game component's text writes that field alone. `ron::Value`
  was the obvious tree and does not work: reading RON into it drops struct
  and variant names, so a written-back enum no longer reads.
  - **Fields by name, written or not.** `skip_serializing_if` makes a
    struct's field list depend on its values — a sprite's sorting layer, a
    joint's `b` and `break_force`, a tilemap's tile data are written only
    off their defaults — so structs are walked over the union of both
    sides' field names, and maps over both sides' keys. A field one side
    leaves out is a place of its own, *absent* there (`Found::Absent`), and
    writing it puts the field in or takes it out (`SerialTree::put`), so
    the type's default comes back on reading. Comparing field lists as a
    whole instead made one sprite on a non-default layer mix every field,
    and setting a layer copy the primary's whole sprite over the rest.
  - **A map left out reads as empty.** Maps are skipped when empty
    (`BTreeMap::is_empty`: tile data, a tile's custom values, a layer's
    animations), so one side's map against the other's absence is walked
    key by key, and `put` makes the map to add a first key. A field under
    a missing entry, or a key of a map left out, finds *absent*: written
    out, it is taken out where the rest have it (frame 5 picked "Full"
    where the primary has no data for it resets the others' frame 5). The
    proposed alternative — filling every left-out field from the type's
    default tree — cannot work: serde hands a serializer nothing of a
    skipped field but its name (`skip_field`), and the default is
    serialized with the same skips, so the default tree lacks exactly
    those fields. Any other field left out is one place, written whole or
    left out whole.
  - A component every selected entity has is **shared** and editable;
    where its fields differ they are **mixed**. A component only some have
    is **partial**: its section is not drawn, and it is listed greyed,
    `Collider (2 of 3)`, with "add to the rest" (its template, to each
    that lacks it) where it has a template. One none has is editable:
    adding it to the primary adds it to all; removing a shared one removes
    it from all.
  - An entity whose value has no such place — a circle, for a box's half
    extent; a shorter list; another variant — is left alone for that
    field. **A list that grows or shrinks is one place**: adding a point,
    a terrain or an animation writes the primary's whole list over the
    rest's. A field is compared as its file writes it: floats by their
    bits, every NaN equal to every NaN, `-0.0` apart from `0.0`.
  - **Choosing what the primary already has** moves nothing on it, so no
    difference is found. A widget that commits a choice `touch`es its
    place (`mixed::touch`, kept in egui's memory for the frame, handed to
    `MultiEdit::touch`) and the place is written to all regardless —
    Unity's behaviour. The shared number field touches when it is left
    with a number typed into its `—` (Enter, Tab, a click away; not
    Escape, not left untouched), the shared checkbox on a click, and every
    dropdown or selectable button over a component field
    (`mixed::chosen`): sorting layer, simulation, text alignment, bus,
    follow target, stack and slider directions and alignments, line
    joints, caps and texture, a half tile's side. **A touch never names a
    whole component**, and one that picks an enum's variant — joint kind,
    emitter shape, flipbook timing, a tile's shape, a slider part —
    is a `Touch::Variant`: written only where the entity holds another
    variant there, so a kind picked again keeps each one already of it
    with its own limits, motor and sizes.
  - **Mixed display**, two levels. Every section gets a line under its
    rule naming its mixed fields (`≠ Sprite: color, flip_x`, each path on
    hover), whatever its widgets. The shared widgets in
    `panels/inspector/mixed.rs` show it in the row: a `DragValue` reads
    `—` (`custom_formatter`), a checkbox is half-ticked
    (`Checkbox::indeterminate`), and a widget with no mixed state — a
    colour button, an angle, a dropdown — shows the primary's value with
    its row's label marked `≠`. Transform and Sprite use them so far.
  - **The name** is written to all by the name field itself, not by the
    trees: an entity without one has an empty one, so names never make a
    partial; differing names show an empty field reading `—`.
  - **Actions done per entity**: a button that works a value out from the
    entity's own state is done to each selected entity on its own terms,
    and then tells the edit not to copy the primary's result
    (`done_for_each`) — a bone's "Set rest" and "Reset to rest", a
    skeleton's "Reset pose", a skinned sprite's "Use the skeleton's
    bones", "Generate mesh" and "Auto weights", a collider's "Fit to
    sprite" and its kind (each of another kind converted from its own
    size, each already of it kept — three boxes of 1, 2 and 3 stay so), a
    particle preset (applied to each emitter, its texture, flipbook and
    layers kept), a caster's "Use own polygon", and ticking "casts
    shadows".
    The prefab bar's Revert, Revert instance and Apply act on the
    primary's instance and record their own entry, so they are drawn
    before the edit is begun, outside it.
  - **One undo step**: the history already watches the whole selection
    from the top of the frame, so what `finish` writes — before the
    history takes the after side — folds into the primary's entry, held
    open by the same claim. A drag over three sprites is one `Ctrl+Z`.
  - **Only while editing, and not while the timeline records.** Recording
    keys the primary alone. While playing the world is the simulation's,
    and a value loaded back from its tree replaces the whole component,
    resetting what serde skips — live particles, an animator's state,
    joint impulses, a player's time — so the inspector edits the primary
    alone, as before. A primary gone by the end of the frame writes
    nothing.
  - Parent, prefab part and instance links are never written across:
    structure is each entity's own.
- **Numbered duplicates (stage 125, `clipboard::numbering`).** Duplicate
  and paste name each copied top apart from the siblings it lands among:
  kept when none has its name (a paste into another scene is still
  `Player`), else its base — a ` (n)` suffix stripped — with the first
  number from 1 that no sibling has: `Coin` → `Coin (1)`, `Coin` beside
  `Coin (1)` and `Coin (3)` → `Coin (2)`, `Coin (4)` beside `Coin` to
  `Coin (4)` → `Coin (5)`. Unity's `GetUniqueNameForSibling` (its
  `ObjectNames.GetUniqueName`, "the next available increment"); Godot
  increments a trailing number the same way, without the brackets.
  Siblings are the new parent's children, or the scene's roots. Tops of
  one paste are numbered in order, each apart from those before it, and
  later ones not yet numbered are not in its way: two copies of `Coin`
  pasted where nothing is called that are `Coin` and `Coin (1)`. What is
  under a top keeps its names (its siblings are copies too); nameless
  stays nameless. A copied prefab instance renamed so has its overrides
  refreshed in the same entry, so its name is an override rather than a
  second, separate edit.
- **Not yet**: a map entry whose fields are all set back to their
  defaults is kept as a plain entry on the rest (the panel drops a plain
  one on the primary; nothing generic knows a plain entry is
  droppable); the rest of the sections' rows showing `—` themselves
  (they carry the section's line); choosing the primary's own value in a
  dropdown deep inside a value — a curve key's ease, an animator asset's
  fields — writes nothing (no touch); writing a field into another
  entity's live value rather than through its tree, which would let
  multi-editing run while playing; a list edited element-wise across
  lists of different lengths; a section over a partial component
  editable on the entities that have it; Unity's "Center" pivot.

Pinned by `clipboard::tests` (a parent and child selected together copied
once with fresh ids, the copy's child under the copy's parent; a duplicated
child under its old parent where it was; a paste into an empty world where
the copy was taken; the text round trips, other text is not a clip, broken
text is an error; a duplicate taking the first number its siblings leave,
`Coin (4)` to `Coin (5)`, a child among its parent's children, a paste
numbered only where its name is taken, nameless staying so),
`clipboard::numbering` tests (the suffix split as Unity writes it, the
first free number, a number past `u64` or at its end, copies side by side,
copies not yet numbered out of the way), `multi_edit::tests` (equal and
differing fields, nested places, floats exact and NaN equal; partial
components; one field written leaving three sprites' differing colours
alone; a sorting layer set and unset on three sprites writing nothing
else; one sprite on another layer mixing the layer alone; a joint's
`break_force` set and unset without its anchors or bodies; a touched field
written as the primary had it; a primary despawned writing nothing;
tile data emptied on the primary leaving the rest's other frames, a first
frame's data added to the rest, "Full" picked again where the primary has
no data, a joint kind picked again turning only the other kinds; a box's
half extent left off a circle, a new shape written whole; added and removed
on all; done for each; a game's component; three frames of a drag over
three sprites one undo entry, undone back; a component added to all undone
from all and redone on all), `inspector::mixed` tests (mixed sections drawn
twice write nothing; touches taken once), `serial_tree::tests` (absent
fields and keys as places of their own, put adding and removing them, a
map left out walked as empty, fields under a missing entry absent),
`inspector::collider` tests (a kind picked again keeping three sizes),
`inspector::particles` tests (a preset keeping each emitter's texture) and
the registry's tree tests (every built-in round trips through a tree),
`gizmo::follow` tests (each tool's rule, a collapsed axis, which followers
ride on a selected parent), `selection::tests` (primary order, toggle,
Shift ranges both ways and without an order, the box replacing or
extending, ids round trip), `pick::region` tests (wholly inside, origins,
HUD never, a layer by its tiles, topmost last, outlines), `delete::tests`
(one entry for the set and its children, undone back selected in order;
nothing selected records nothing), and the undo and play tests, now over
sets.
