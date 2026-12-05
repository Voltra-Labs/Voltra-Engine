# A transform is local, and the composed one is computed per frame

`Transform` means "relative to my parent". Two shapes of consumer need the
composed matrix, and they get different tools: `world_matrix` walks one chain
for a single lookup (a gizmo, an inspector), and `WorldTransforms::from_world`
composes the whole world in one memoised pass for the callers that walk
everything (the sprite batch, picking). The pass stops each walk at the first
ancestor already composed, so a chain of depth *d* over *n* entities is O(n)
rather than O(n·d).

Rejected: a stored `GlobalTransform` component kept up to date on every write,
which is Bevy's and Unity's answer. It is the right answer when a frame reads
world transforms many times more often than it writes them; ours reads them
twice — draw and pick — and an editor writes one every frame a gizmo is
dragged. A cached component would also need invalidation on reparent, on
despawn and on any direct write to a `Transform`, which is three places to
forget. Revisit when something reads world transforms per contact.

`SpriteBatch::push` and picking's `contains` take a `Mat3` rather than a
`&Transform` for a reason worth stating: a chain of parents can express a shear
(a rotated child under a non-uniformly scaled parent) that three fields cannot,
and passing the matrix keeps the drawn geometry exact. `Transform::from_matrix`
does drop the shear — Unity has the same hole and calls it skew — and is used
only where a value has to land back in the three fields, which is a gizmo drag
on a parented entity.
