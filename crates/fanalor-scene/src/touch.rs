//! Whether a pair began or ended touching: the edge both physics worlds
//! report their collision events by.

/// Whether a pair started touching or stopped.
///
/// There is no `Stayed`: that is what a physics world's contacts already
/// are, and emitting one per resting pair per step would mean a stack of
/// crates generating events forever for standing still. Unity, Godot and
/// Box2D all report the two edges and leave the middle to whoever wants it.
///
/// Shared by `CollisionEvent2D` and `CollisionEvent3D`: an edge has no
/// dimension, and one enum means one `match` in a game that reads both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// The pair started touching during the step.
    Began,
    /// The pair stopped touching during the step.
    Ended,
}
