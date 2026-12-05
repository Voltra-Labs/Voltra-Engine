//! What the physics steps reported that the per-frame tick has not been
//! handed yet.

use fanalor_physics2d::{CollisionEvent2D, JointBroken, PhysicsWorld2D};
use fanalor_physics3d::{CollisionEvent3D, PhysicsWorld3D};

/// Every step's events since the per-frame tick's last turn.
///
/// A frame can owe two steps, and each world only keeps the last step's: without this the per-frame tick would miss the pickup taken, or
/// the bridge broken, on the first of them. Emptied once the tick has had
/// it.
#[derive(Debug, Default)]
pub(super) struct PendingPhysics {
    /// What began and ended touching.
    pub(super) collisions: Vec<CollisionEvent2D>,
    /// The joints that broke.
    pub(super) broken: Vec<JointBroken>,
    /// What began and ended touching in the 3D world.
    pub(super) collisions_3d: Vec<CollisionEvent3D>,
}

impl PendingPhysics {
    /// Adds what the step both worlds just ran reported.
    pub(super) fn gather(&mut self, physics: &PhysicsWorld2D, physics_3d: &PhysicsWorld3D) {
        self.collisions.extend_from_slice(physics.events());
        self.broken.extend_from_slice(physics.broken_joints());
        self.collisions_3d.extend_from_slice(physics_3d.events());
    }

    /// Forgets everything: handed out, or naming a world that is gone.
    pub(super) fn clear(&mut self) {
        self.collisions.clear();
        self.broken.clear();
        self.collisions_3d.clear();
    }
}
