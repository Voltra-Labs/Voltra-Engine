# Deleting a parent deletes its children

Unity, Unreal and Godot all do this, and the alternative is worse than it
sounds: an orphan keeps its local transform, which now means a world transform,
so a deleted parent scatters its children across the scene instead of taking
them with it. `despawn_recursive` returns everything it despawned so the undo
entry can name every id — an undo that revived the parent alone would leave the
children deleted for good.

A *despawn* that is not recursive (a load rollback, `Clear`) still leaves links
dangling, and that is handled the other way: an unresolved link draws as a root
and is kept. The two rules cover the two cases — a deliberate delete takes the
subtree, an accident of bookkeeping never loses data.
