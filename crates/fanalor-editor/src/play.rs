//! Whether the editor is authoring the scene or simulating it.
//!
//! The state machine, the snapshot Stop puts back, and the transitions between
//! them. Kept apart from the panel that drives it because all of this is pure
//! logic over a `World`: the toolbar is layout and dispatch, and everything
//! here that can be got wrong is testable without egui or a GPU.
//!
//! Splits into `play.rs` + `play/` the moment it grows a second concept — the
//! likely one being the per-entity diff a future "keep simulation changes"
//! would need.

use fanalor_core::UiFrame;
use fanalor_ecs::{Entity, World};
use fanalor_scene::format::{from_scene_file, to_scene_file, SceneFile};
use fanalor_scene::{ComponentRegistry, SceneId};

use crate::gizmo::Gizmo;
use crate::selection::Selection;

/// Whether the editor is authoring the scene or simulating it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayState {
    #[default]
    Editing,
    Playing,
    Paused,
}

/// The scene as it was when play began, and what Stop puts back.
#[derive(Debug)]
pub struct PlaySnapshot {
    scene: SceneFile,
    /// What was selected, by scene identity rather than by `Entity` — the
    /// restore despawns and respawns, so every handle is stale after it.
    selected: Vec<SceneId>,
}

/// What a play transition needs from the running application.
///
/// A trait rather than [`UiFrame`] itself, for two reasons. It is what makes
/// the transitions testable at all — a `UiFrame` cannot exist without a
/// `wgpu::Device` — and it names exactly what play is allowed to touch, which
/// is narrower than what a panel can reach.
pub trait PlayHost {
    /// The scene: snapshotted, despawned and respawned by a transition.
    fn world(&mut self) -> &mut World;
    /// Whether each frame runs the physics steps it owes.
    fn set_simulating(&mut self, simulating: bool);
    /// Runs `count` fixed steps on the next frame regardless of the switch.
    fn request_steps(&mut self, count: u32);
    /// Forgets the accumulated impulses and the clock's banked time.
    fn reset_physics(&mut self);
    /// Re-resolves every sprite's GPU handle from its path.
    ///
    /// A restore respawns every entity, and `Sprite2D::texture_handle` is
    /// `#[serde(skip)]` — a handle addresses a slot in this session's
    /// `Textures` and means nothing across a round trip. Without this every
    /// textured sprite draws flat white after Stop.
    fn resolve_scene_assets(&mut self);
}

impl PlayHost for UiFrame<'_> {
    fn world(&mut self) -> &mut World {
        self.world
    }

    fn set_simulating(&mut self, simulating: bool) {
        UiFrame::set_simulating(self, simulating);
    }

    fn request_steps(&mut self, count: u32) {
        UiFrame::request_steps(self, count);
    }

    fn reset_physics(&mut self) {
        UiFrame::reset_physics(self);
    }

    fn resolve_scene_assets(&mut self) {
        UiFrame::resolve_scene_assets(self);
    }
}

/// The editor state a transition reads or writes besides the world.
pub struct PlayContext<'a> {
    /// Snapshot and restore must use the same registry as each other. The
    /// editor owns one and passes it here rather than building one per call,
    /// so that is guaranteed rather than remembered.
    pub registry: &'a ComponentRegistry,
    pub selected: &'a mut Selection,
    pub gizmo: &'a mut Gizmo,
}

/// The editor's play state and the scene it will put back.
#[derive(Debug, Default)]
pub struct Play {
    state: PlayState,
    /// `Some` from the Play that left `Editing` until the Stop that consumes it.
    snapshot: Option<PlaySnapshot>,
}

impl Play {
    pub fn state(&self) -> PlayState {
        self.state
    }

    /// Enters `Playing`, snapshotting the scene if there is not one already.
    ///
    /// From `Paused` this must **not** re-snapshot: that would silently make
    /// the paused mid-air scene the thing Stop restores.
    ///
    /// A snapshot that cannot be taken refuses the transition. `to_scene_file`
    /// returns a `Result` and the failure is real — a component whose
    /// `Serialize` fails — and entering play without a way back is the one
    /// outcome this whole mode exists to prevent. So the error path is the
    /// design, not an afterthought: it logs and stays in `Editing`.
    ///
    /// Illegal transitions are no-ops rather than errors. The toolbar shows
    /// Play or Pause and never both, so a no-op here keeps the buttons from
    /// having to know the state twice.
    pub fn play(&mut self, ctx: PlayContext<'_>, host: &mut dyn PlayHost) {
        match self.state {
            PlayState::Playing => return,
            PlayState::Paused => {}
            PlayState::Editing => {
                let scene = match to_scene_file(host.world(), ctx.registry) {
                    Ok(scene) => scene,
                    Err(e) => {
                        log::error!(
                            "staying in edit mode: the scene could not be snapshotted: {e}"
                        );
                        return;
                    }
                };
                let selected = ctx.selected.ids(host.world());
                self.snapshot = Some(PlaySnapshot { scene, selected });
            }
        }

        self.state = PlayState::Playing;
        host.set_simulating(true);
    }

    /// Stops stepping and leaves the scene exactly where it is.
    ///
    /// No snapshot is taken or consumed. Pause is a switch on simulation, not
    /// on state that has to be saved.
    pub fn pause(&mut self, host: &mut dyn PlayHost) {
        if self.state != PlayState::Playing {
            return;
        }
        self.state = PlayState::Paused;
        host.set_simulating(false);
    }

    /// Runs exactly one fixed step, in `Paused` and nowhere else.
    ///
    /// Step outside play is not a stepper: there would be no snapshot to put
    /// back, so a single step would be an edit nothing can undo.
    pub fn step(&mut self, host: &mut dyn PlayHost) {
        if self.state != PlayState::Paused {
            return;
        }
        host.request_steps(1);
    }

    /// Leaves play and puts the snapshot back, discarding everything play did.
    ///
    /// Not undo, and it must not be described as one: there is no undo stack in
    /// this editor. It restores the snapshot, and nothing else.
    ///
    /// The order is load-bearing:
    ///
    /// 1. **Simulation off**, before anything is despawned, so no step can run
    ///    against a half-restored world.
    /// 2. **Cancel any gizmo drag** — a `Drag` holds an `Entity` and a grab
    ///    offset, and both are stale the moment step 3 runs.
    /// 3. **Despawn** every entity carrying a [`SceneId`], which is the same
    ///    rule `Scene ▸ Clear` uses and the same one the snapshot captured by.
    /// 4. **Restore** the snapshot.
    /// 5. **Reset physics**: impulses and the clock's banked time.
    /// 6. **Re-resolve textures**, because every handle died with step 3.
    /// 7. **Re-resolve the selection** by identity.
    ///
    /// An entity with no `SceneId` is transient by that same definition and is
    /// left alone in both directions — never captured, never despawned.
    pub fn stop(&mut self, ctx: PlayContext<'_>, host: &mut dyn PlayHost) {
        if self.state == PlayState::Editing {
            return;
        }

        host.set_simulating(false);
        self.state = PlayState::Editing;
        ctx.gizmo.cancel_drag();

        let Some(snapshot) = self.snapshot.take() else {
            // Unreachable: `Editing` returned above, and every other state was
            // entered by a Play that stored one. Logged rather than asserted,
            // because the alternative is panicking an editor over a scene that
            // is still perfectly usable where it stands.
            log::error!("stopped play with no snapshot; the scene is left as it is");
            ctx.selected.clear();
            return;
        };

        let scene_entities: Vec<Entity> = host.world().query::<SceneId>().map(|(e, _)| e).collect();
        for entity in scene_entities {
            host.world().despawn(entity);
        }

        if let Err(e) = from_scene_file(&snapshot.scene, ctx.registry, host.world()) {
            // Cannot happen in practice: this file was produced in this
            // process, by this build, with this registry, moments ago, so
            // neither the version check nor an unknown component can trip.
            // Logged loudly rather than swallowed all the same — at this point
            // the scene is gone, and the user needs telling rather than an
            // empty viewport to wonder at.
            log::error!("could not restore the scene after stopping play: {e}");
        }

        host.reset_physics();
        host.resolve_scene_assets();

        // An entity selected during play that did not exist at snapshot time
        // leaves the selection empty. There is nothing left for it to name.
        *ctx.selected = Selection::from_ids(host.world(), &snapshot.selected);
    }
}

#[cfg(test)]
mod tests;
