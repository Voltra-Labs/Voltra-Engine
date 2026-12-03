//! Running the scene's sprite clocks and clip players once per frame.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_scene::{animation, animator, keyframes, AnimationClips, StateMachines};

use crate::app::App;

impl App {
    /// Advances every playing [`SpriteAnimation`] and [`AnimationPlayer`] by
    /// the frame's delta — the players second, so a clip that keys a frame
    /// wins over a flipbook on the same sprite.
    ///
    /// Per *frame*, not per fixed step: what is drawn is not what is
    /// simulated, and a clip on the physics clock would show two frames at
    /// once whenever a frame owed two steps and none when it owed zero.
    ///
    /// Gated on the simulation switch, like the game's tick and for the same
    /// reason: an editor that is authoring must not animate the sprite being
    /// placed. Unity draws the line in the same place — an `Animator` runs in
    /// play mode, and previewing a clip while editing is a deliberate,
    /// separate action.
    ///
    /// [`SpriteAnimation`]: fanalor_scene::SpriteAnimation
    /// [`AnimationPlayer`]: fanalor_scene::AnimationPlayer
    pub(super) fn advance_animations(&mut self, delta: f32) {
        if !self.simulation.is_running() {
            return;
        }
        animation::advance(&mut self.world, delta);
        let clips = clip_store(&mut self.animation_clips, &self.asset_root);
        // The animators choose the clips first, so a clip a transition
        // starts plays from this frame.
        let machines = machine_store(&mut self.state_machines, &self.asset_root);
        animator::evaluate(&mut self.world, machines, clips);
        keyframes::advance(&mut self.world, clips, delta);
        // After the clips: a clip poses a limb, and IK has the last word on
        // the bones it bends.
        fanalor_scene::skeleton::ik::apply(&mut self.world);
    }

    /// The state machines the animators run, made on first use.
    pub fn state_machines(&mut self) -> &mut StateMachines {
        machine_store(&mut self.state_machines, &self.asset_root)
    }

    /// Re-reads `path` if it is a state machine the store has loaded.
    pub(super) fn reload_state_machine(&mut self, path: &AssetPath) -> bool {
        self.state_machines
            .as_mut()
            .is_some_and(|machines| machines.reload(path))
    }

    /// The clips the players read, made on first use.
    pub fn animation_clips(&mut self) -> &mut AnimationClips {
        clip_store(&mut self.animation_clips, &self.asset_root)
    }

    /// Re-reads `path` if it is a clip the store has loaded. Answers whether
    /// it was one.
    pub(super) fn reload_animation_clip(&mut self, path: &AssetPath) -> bool {
        self.animation_clips
            .as_mut()
            .is_some_and(|clips| clips.reload(path))
    }
}

/// The state machine store, made on first use, at the clips' root.
pub(super) fn machine_store<'a>(
    machines: &'a mut Option<StateMachines>,
    asset_root: &Option<PathBuf>,
) -> &'a mut StateMachines {
    machines.get_or_insert_with(|| {
        StateMachines::new(
            asset_root
                .clone()
                .unwrap_or_else(fanalor_assets::default_root),
        )
    })
}

/// The clip store, made on first use: a clip is a file and nothing else, so
/// a headless run plays one. The root is the one the prefabs use.
pub(super) fn clip_store<'a>(
    clips: &'a mut Option<AnimationClips>,
    asset_root: &Option<PathBuf>,
) -> &'a mut AnimationClips {
    clips.get_or_insert_with(|| {
        AnimationClips::new(
            asset_root
                .clone()
                .unwrap_or_else(fanalor_assets::default_root),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_ecs::Entity;
    use fanalor_scene::{Sprite2D, SpriteAnimation};

    /// An app holding one animated sprite, with no window.
    ///
    /// `App::default` never touches the event loop, so a clock that writes a
    /// component is reachable without a device or a surface.
    fn app_with_a_clip() -> (App, Entity) {
        let mut app = App::default();
        let entity = app.world.spawn();
        app.world.insert(entity, Sprite2D::default());
        app.world
            .insert(entity, SpriteAnimation::new(vec![0, 1, 2, 3], 4.0));
        (app, entity)
    }

    fn frame_of(app: &App, entity: Entity) -> u32 {
        app.world
            .get::<Sprite2D>(entity)
            .expect("the sprite is there")
            .frame
    }

    #[test]
    fn a_frame_does_not_animate_while_simulation_is_off() {
        let (mut app, entity) = app_with_a_clip();

        app.advance_animations(0.3);

        assert_eq!(frame_of(&app, entity), 0, "the sprite being placed holds");
    }

    #[test]
    fn a_running_frame_advances_the_clip() {
        let (mut app, entity) = app_with_a_clip();
        app.set_simulating(true);

        app.advance_animations(0.3);

        assert_eq!(frame_of(&app, entity), 1);
    }

    #[test]
    fn a_player_plays_its_clip_only_while_simulating_and_takes_a_reload() {
        use fanalor_scene::{AnimationPlayer, Transform2D};
        let root = fanalor_testkit::scratch_root();
        let write = |y: f32| {
            let text = format!(
                "(tracks: [(property: Translation, keys: [(time: 0.0, value: Vec2((0.0, {y})))])])"
            );
            std::fs::write(root.join("pose.anim.ron"), text).expect("writes");
        };
        write(3.0);
        let mut app = App {
            asset_root: Some(root.to_path_buf()),
            ..App::default()
        };
        let path = AssetPath::new("pose.anim.ron").expect("valid");
        let entity = app.world.spawn();
        app.world.insert(entity, Transform2D::default());
        app.world.insert(entity, AnimationPlayer::new(path.clone()));
        let y = |app: &App| {
            app.world
                .get::<Transform2D>(entity)
                .expect("t")
                .translation
                .y
        };

        app.advance_animations(0.1);
        assert_eq!(y(&app), 0.0, "authoring holds still");
        app.set_simulating(true);
        app.advance_animations(0.1);
        assert_eq!(y(&app), 3.0);

        write(5.0);
        assert!(app.reload_animation_clip(&path));
        app.world
            .get_mut::<AnimationPlayer>(entity)
            .expect("p")
            .restart();
        app.advance_animations(0.1);
        assert_eq!(y(&app), 5.0);
    }
}
