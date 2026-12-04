//! What a caller steers and reads of the simulation: the run switch, single
//! steps, and the last step's contacts, events and broken joints.

use fanalor_physics2d::{CollisionEvent2D, Contact2D, PhysicsWorld2D};

use super::App;

impl App {
    /// Whether each frame runs the physics steps it owes.
    pub fn set_simulating(&mut self, simulating: bool) {
        self.simulation.set_running(simulating);
    }

    /// Whether the physics steps run each frame.
    pub fn is_simulating(&self) -> bool {
        self.simulation.is_running()
    }

    /// Runs `count` fixed steps on the next frame regardless of the switch.
    ///
    /// What a paused editor's Step button asks for. Additive, so two presses in
    /// one frame run two steps rather than one.
    pub fn request_steps(&mut self, count: u32) {
        self.simulation.request_steps(count);
    }

    /// The last physics step's contacts.
    pub fn contacts(&self) -> &[Contact2D] {
        self.physics_world.contacts()
    }

    /// What began and ended touching in the last physics step.
    pub fn events(&self) -> &[CollisionEvent2D] {
        self.physics_world.events()
    }

    /// The joints the last physics step broke.
    pub fn broken_joints(&self) -> &[fanalor_physics2d::JointBroken] {
        self.physics_world.broken_joints()
    }

    /// The simulation, to tune or to reset after loading a scene.
    pub fn physics_mut(&mut self) -> &mut PhysicsWorld2D {
        &mut self.physics_world
    }

    /// The 3D simulation: what its last step found touching, its tuning.
    pub fn physics_3d(&self) -> &fanalor_physics3d::PhysicsWorld3D {
        &self.physics_world_3d
    }

    /// The 3D simulation, to tune or to reset.
    pub fn physics_3d_mut(&mut self) -> &mut fanalor_physics3d::PhysicsWorld3D {
        &mut self.physics_world_3d
    }
}
