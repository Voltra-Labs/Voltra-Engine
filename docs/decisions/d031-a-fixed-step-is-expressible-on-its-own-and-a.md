# A fixed step is expressible on its own, and a reset clears the debt

`PhysicsWorld::step_once` runs exactly one fixed step with no accumulator and no
cap, and `advance` is written in terms of it, so there is one place in the crate
where a step happens. The editor's Step button needs the single step; `advance`
would run zero, because a paused frame owes nothing.

`PhysicsWorld::reset` also calls `PhysicsClock::reset`. The clock's accumulator
can hold up to one step of banked time, and leaving it behind meant the next
Play would open by running a step of the *previous* session's owed time against
the restored scene. The step length and the cap are configuration, not state,
and stay.

Requests reach the simulation through `App`'s switch rather than by the editor
calling `PhysicsWorld` itself: `App::update` runs before the UI callback and
`PhysicsWorld` is `App`'s, so a panel can only ask. Steps are additive and
consumed exactly once; the reset is a flag consumed at the top of the next
`step_physics`, before any step, which is the ordering Stop requires.
