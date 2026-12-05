# A capture that fails clears the history

`record_scene_id` can fail on a component whose `Serialize` fails. Dropping just
that entry would leave a stack that lies: the next undo would restore a state
from before the unrecorded action and silently discard it. Clearing is visible
and recoverable; a history that misrepresents itself is not. `Scene ▸ Open`
clears for the same reason — every id in the stack belongs to the scene that was
just closed, which is Unity's answer.

Undo is gated on `PlayState::Editing` rather than allowed and undone on Stop:
while playing, the world is the simulation's, and the snapshot Stop restores is
the authored scene the entries are addressed against. Every apply also cancels
the gizmo drag, resets physics and re-resolves sprite textures — a `Drag` holds
an `Entity`, the contact cache is keyed by one, and `Sprite::texture_handle` is
`#[serde(skip)]`.
