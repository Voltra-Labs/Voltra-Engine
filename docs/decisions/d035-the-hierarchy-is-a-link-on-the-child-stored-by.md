# The hierarchy is a link on the child, stored by identity

`Parent` lives on the child and names its parent by `SceneId`; there is no
`Children` list. Bevy carries both and spends real API surface keeping them
agreeing through every spawn, despawn and reparent — one direction cannot
disagree with itself, and the list a panel wants is one pass (`children_of`).
The cost is that finding a parent's children is O(entities) rather than O(1),
which is a panel-per-frame cost over a scene that fits in a hierarchy list.

Stored as an id, resolved to an `Entity`: exactly the shape `Sprite` already
uses for a texture (`texture: AssetPath` plus a skipped `texture_handle`), and
for the same reason — an `Entity` is an index and a generation, both recycled by
the allocator, so writing one to a file would make the file mean something
different every run. `resolve_parents` runs after every load, undo and play
restore, in one pass over an id map rather than a linear `entity_with_id` per
link. A link naming an id that is not there stays unresolved and is **kept**:
the child draws as a root, and the next save writes the id back rather than
quietly deleting a relationship a build with more of the scene could resolve.

The scene file stays a flat list in id order — Unity's shape (a transform with
a parent pointer), not Godot's (a node tree that *is* the scene). Moving an
entity in the tree is then a one-line diff, and the loader never has to order
its spawns; the price is that a child may be written before its parent, which
is why resolution is a pass after the load rather than per record.

Rules live in `set_parent` because a rule enforced at the only write is a rule:
no self-parent, no cycle, and no parent without a `SceneId` (a link that cannot
be saved is worse than a refused drag). Every walk up or down the tree — the
panel's recursion included — terminates on a cycle anyway, because a hand-edited
file can name one and the editor has to open that file rather than hang on it.
