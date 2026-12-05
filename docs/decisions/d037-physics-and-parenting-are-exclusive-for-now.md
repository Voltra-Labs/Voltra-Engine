# Physics and parenting are exclusive, for now

The solver reads and writes `Transform` as a world-space value, in the broad
phase, the narrow phase, the gather and the scatter. A parented body would fall
along its parent's rotated axes and resolve contacts in a frame nothing else
knows about, silently. `set_parent` therefore refuses any entity carrying a
`RigidBody` or a `Collider`, and refuses to parent anything *to* one.

Rejected for now: gathering world transforms in `SolverBodies::gather` and
decomposing back to local at scatter. That is the real answer and it is Unity's
(a child rigidbody simulates in world space), but it touches the whole physics
crate, and the decomposition is lossy exactly where a hierarchy is interesting
— a non-uniformly scaled parent. Doing it badly to avoid saying no would make
the simulation quietly wrong, which is the one failure mode physics must not
have. A file that already pairs the two is warned about on load and left alone:
dropping either component would be an edit to someone's scene made without
asking.
