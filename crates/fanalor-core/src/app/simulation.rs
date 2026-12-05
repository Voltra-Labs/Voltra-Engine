//! Whether a frame simulates, and the one-off requests an editor can make.
//!
//! Deliberately not called "play mode". Play, pause and stop are an editor's
//! vocabulary and a shipped game has one mode; all the platform layer ever
//! needs to know is whether this frame steps. Keeping the editor's concept out
//! of here is what stops a game binary carrying it forever.

use crate::app::App;

/// The simulation switch, plus the requests that override it for one frame.
#[derive(Debug, Default)]
pub(crate) struct Simulation {
    /// Whether each frame runs the fixed steps it owes.
    running: bool,
    /// Fixed steps to run on the next frame regardless of `running`.
    ///
    /// Additive: two requests in one frame run two steps, rather than one.
    pending_steps: u32,
    /// Whether to forget the impulses and the clock's debt before stepping.
    pending_reset: bool,
}

impl Simulation {
    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    pub(crate) fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    pub(crate) fn request_steps(&mut self, count: u32) {
        // Saturating rather than wrapping: a caller that asked for four billion
        // steps has a bug, and wrapping to zero would hide it.
        self.pending_steps = self.pending_steps.saturating_add(count);
    }

    pub(crate) fn request_reset(&mut self) {
        self.pending_reset = true;
    }

    /// The steps owed, consumed. A request is honoured exactly once.
    fn take_steps(&mut self) -> u32 {
        std::mem::take(&mut self.pending_steps)
    }

    /// Whether a reset is owed, consumed.
    fn take_reset(&mut self) -> bool {
        std::mem::take(&mut self.pending_reset)
    }
}

impl App {
    /// Runs the fixed steps this frame owes, plus any asked for outright.
    ///
    /// The contacts kept are the last step's — the state the frame ends in,
    /// which is what the debug overlay should show. Earlier steps' contacts
    /// describe positions nothing was ever drawn at.
    ///
    /// **One frame of latency, by construction.** A UI callback runs *after*
    /// [`App::update`], so a step or a switch asked for from a panel first
    /// takes effect on the next frame. At 60 Hz nobody can see it, and the
    /// alternative — the UI reaching back into the frame that already ran — is
    /// worse. Do not "fix" it.
    pub(super) fn step_physics(&mut self, delta: f32) {
        // Before any step: a restored scene must never have the previous
        // session's impulses warm-starting its first contact, nor its debt.
        if self.simulation.take_reset() {
            self.physics_world.reset();
            self.physics_world_3d.reset();
        }

        // Requested steps run unconditionally: a Step press while paused must
        // advance the world by exactly one step, and the clock would owe zero.
        // They are counted in with the owed ones rather than looped separately
        // so there is one place a step runs from, and so the game's fixed tick
        // cannot be forgotten on one of two paths.
        let requested = self.simulation.take_steps();
        // Nor while a scene change is underway: the level is half built,
        // and a body stepped now could fall through a floor still to come.
        let owed = if self.simulation.is_running() && !self.is_changing_scene() {
            // Only while running: a stopped world must not bank the frames it
            // spent stopped and run them all at once when Play is pressed.
            self.physics_world.owed_steps(delta)
        } else {
            0
        };

        let step = self.physics_world.step();
        let steps = requested.saturating_add(owed);
        // A model a mesh collider names is loaded before the first step
        // that would build it, not by this frame's draw after the step: a
        // level's floor that collides from its second frame on has already
        // let its first frame's bodies through.
        if steps > 0
            && self
                .world
                .components::<fanalor_scene::Collider3D>()
                .is_some()
        {
            self.resolve_models();
        }
        for _ in 0..steps {
            // Before the step, not after: a force the tick applies is meant to
            // act during the step that follows it, which is the whole reason
            // the hook is per step rather than per frame.
            // The server's tick, and each client's input for it.
            self.net.begin_fixed_step();
            {
                let _fixed = fanalor_profile::scope("fixed tick");
                self.run_fixed_update(step);
            }
            // A layer the fixed tick just painted or moved is solid where it
            // is now, not where it was a step ago.
            fanalor_scene::tilemap::sync_colliders(&mut self.world);
            {
                let _step = fanalor_profile::scope("step");
                self.physics_world.step_once(&mut self.world, self.gravity);
            }
            // The 3D world after the 2D one, in the same tick: the two never
            // interact, and a world with no 3D body (every 2D game) pays
            // nothing for it — unless the last body just went, and what it
            // touched must still end.
            if self.physics_world_3d.needs_step(&self.world) {
                let _step = fanalor_profile::scope("step 3d");
                // A big 3D world spreads its step over the engine's pool rather
                // than starting threads of its own.
                let big = self
                    .world
                    .components::<fanalor_scene::Collider3D>()
                    .map_or(0, |all| all.len())
                    >= fanalor_physics3d::broad::PARALLEL_COLLIDERS;
                let (meshes, jobs) = self.world3d.physics_inputs(big);
                self.physics_world_3d
                    .step_on(&mut self.world, meshes, self.gravity_3d, step, jobs);
            } else {
                self.physics_world_3d.skip_step();
            }
            // Where the lag-compensated colliders ended this step: the
            // server's tick, as its snapshot will say.
            self.net.record_poses(&self.world);
            // Every step's events, not just the last one's: the per-frame tick
            // gets one turn per frame and a frame can owe several steps.
            self.pending_physics
                .gather(&self.physics_world, &self.physics_world_3d);
        }
    }
}

#[cfg(test)]
mod tests;
