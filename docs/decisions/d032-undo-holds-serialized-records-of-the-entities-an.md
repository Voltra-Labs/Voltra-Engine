# Undo holds serialized records of the entities an action touched

An entry is a `Vec<EntityChange>`, each an `Option<EntityRecord>` on both sides,
addressed by `SceneId`. That is Unity's `Undo.RecordObject` and Unreal's
`FTransaction::FObjectRecord` rather than Godot's typed `add_do_property` /
`add_undo_property`: `ComponentRegistry` already converts any registered
component without the caller naming its type, so typed inverses would be a
variant per component and a case per call site for nothing. `Option` on both
sides makes spawn, delete, modify and clear one type with no per-action code —
`None` on a side means the entity did not exist there.

Rejected: a `SceneFile` per step, the shape play mode uses. Correct and already
written, but memory is O(scene × depth) and every undo despawns and respawns the
whole scene, invalidating every `Entity` handle on each keystroke.

`apply_record` makes the entity **equal** to its record rather than "at least":
a registered component the record does not carry is removed, and
`UnknownComponents` goes with it. Anything less makes undoing the addition of a
component a partial undo that reports success.
