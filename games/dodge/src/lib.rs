//! Dodge: steer through falling rocks for as long as you can — timers,
//! tweens and sensor events in a game of its own.
//!
//! Nothing falls until the player moves or presses start, so an unfocused
//! page cannot end the run. A repeating timer then drops a rock from a
//! random place along the top, a little more often each time; rocks are
//! kinematic sensors falling at their own speed. The first one the player
//! begins touching ends the run: the player dims to red on a tween, the score
//! — seconds survived — stops, and Space or Enter starts another run that
//! remembers the best.

#![warn(missing_docs)]

mod fx;
mod rocks;

use fanalor_assets::AssetPath;
use fanalor_core::{Game, Tick, Touch};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::keyframes::{Ease, Property, Value};
use fanalor_scene::{ComponentRegistry, RigidBody2D, Text, TimerId, Transform2D};
use serde::{Deserialize, Serialize};

/// The first scene, under the game's asset root.
pub const FIRST_SCENE: &str = "scenes/main.ron";

/// What the player fades to once a rock has caught it.
pub const HIT_COLOR: [f32; 4] = [1.0, 0.3, 0.3, 0.35];

/// What the move actions steer, at `speed`, inside `arena` (half its width
/// and height, from the middle).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// World units a second.
    pub speed: f32,
    /// Half the box the player keeps inside, from the middle.
    pub arena: Vec2,
}

impl Player {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Player";
}

impl Default for Player {
    fn default() -> Self {
        Self {
            speed: 6.0,
            arena: Vec2::new(8.0, 4.5),
        }
    }
}

/// A falling rock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Rock;

impl Rock {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Rock";
}

/// How the rocks come: one every `every` seconds at first, a little more
/// often each time down to `fastest`, falling between `speeds`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rockfall {
    /// Seconds between the first rocks.
    pub every: f32,
    /// The shortest gap the rocks quicken to.
    pub fastest: f32,
    /// The slowest and fastest fall, world units a second.
    pub speeds: Vec2,
    /// The height they start at.
    pub top: f32,
    /// Half the width they start across, from the middle.
    pub width: f32,
}

impl Rockfall {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Rockfall";
}

impl Default for Rockfall {
    fn default() -> Self {
        Self {
            every: 0.7,
            fastest: 0.2,
            speeds: Vec2::new(3.0, 7.0),
            top: 6.0,
            width: 8.0,
        }
    }
}

/// Seconds survived, and whether the run is over. On a component, so it
/// lives through the editor reloading this code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    /// Seconds survived so far.
    pub seconds: f32,
    /// A rock has hit the player.
    pub over: bool,
}

impl Run {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Run";
}

/// The game. Made afresh for every play in the editor.
#[derive(Debug, Default)]
pub struct Dodge {
    /// The rock timer, made once the run has started.
    timer: Option<TimerId>,
    /// Rocks dropped so far, which quickens the next.
    dropped: u32,
    /// A small random walk for where rocks fall. Stirred by how long the
    /// player waited before each run, so no two runs fall alike, yet a test
    /// that waits the same frames sees the same rocks. Kept across a retry.
    seed: u32,
    /// Frames this play has drawn so far: the stir for `seed`.
    waited: u32,
    /// The player has asked the rocks to start.
    started: bool,
    /// The longest run this play, in seconds. Kept across a retry.
    best: f32,
    /// Seconds left before a retry is accepted, so the key that was held
    /// as the rock hit does not skip the score.
    over_cooldown: f32,
}

impl Game for Dodge {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Player>(Player::NAME).with_template();
        registry.register::<Rock>(Rock::NAME).with_template();
        registry
            .register::<Rockfall>(Rockfall::NAME)
            .with_template();
        registry.register::<Run>(Run::NAME).with_template();
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        let Some((run_entity, run)) = first::<Run>(tick.world) else {
            return;
        };
        let fall = first::<Rockfall>(tick.world)
            .map(|(_, settings)| settings)
            .unwrap_or_default();
        if run.over {
            rocks::clear_fallen(tick.world, fall);
            self.over_cooldown = (self.over_cooldown - tick.delta).max(0.0);
            return;
        }
        if !self.started {
            return;
        }
        steer(tick);
        rocks::clear_fallen(tick.world, fall);
        let hit = hit_player(tick);
        if let Some(stored) = tick.world.get_mut::<Run>(run_entity) {
            stored.seconds += tick.delta;
            stored.over = hit.is_some();
        }
        if let Some(player) = hit {
            if let Some(timer) = self.timer.take() {
                tick.timers.cancel(timer);
            }
            let lasted = tick
                .world
                .get::<Run>(run_entity)
                .map_or(run.seconds, |stored| stored.seconds);
            self.best = self.best.max(lasted);
            self.over_cooldown = 0.35;
            let at = tick
                .world
                .get::<Transform2D>(player)
                .map_or(Vec2::ZERO, |t| t.translation);
            fx::hit_burst(tick.world, at);
            // Dimmed and red, not gone: where the rock caught it stays seen.
            tick.tween(
                player,
                Property::SpriteColor,
                Value::Color(HIT_COLOR),
                0.5,
                Ease::EaseOut,
            );
            if let Some(body) = tick.world.get_mut::<RigidBody2D>(player) {
                body.velocity = Vec2::ZERO;
            }
        }
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        let Some((entity, run)) = first::<Run>(tick.world) else {
            return;
        };
        let fall = first::<Rockfall>(tick.world)
            .map(|(_, settings)| settings)
            .unwrap_or_default();
        let go = tick.input.action("jump").pressed() || tick.input.action("ui_accept").pressed();
        let moving = tick.input.action_axis("move_left", "move_right").abs() > 0.0
            || tick.input.action_axis("move_down", "move_up").abs() > 0.0;
        self.waited = self.waited.wrapping_add(1);
        if run.over {
            if self.over_cooldown <= 0.0 && go {
                self.seed = rocks::stir(self.seed, self.waited);
                if let Some(timer) = self.timer.take() {
                    tick.timers.cancel(timer);
                }
                self.dropped = 0;
                self.started = true;
                if let Ok(path) = AssetPath::new(FIRST_SCENE) {
                    tick.load_scene(&path);
                } else {
                    log::error!("could not open {FIRST_SCENE}");
                }
            }
        } else {
            if !self.started && (go || moving) {
                self.started = true;
                self.seed = rocks::stir(self.seed, self.waited);
                rocks::drop(tick.world, fall, &mut self.seed, &mut self.dropped);
                self.timer = Some(tick.timers.after(fall.every, None));
            }
            // Timers advance once per frame before `update`, not per physics
            // step: reading `fired` in `fixed_update` misses every timer that
            // expires on a >60 Hz frame that owes zero fixed steps.
            if self.started {
                let next_gap =
                    |dropped: u32| (fall.every * 0.97f32.powi(dropped as i32)).max(fall.fastest);
                let timer = match self.timer {
                    Some(id) if tick.timers.is_pending(id) || tick.timers.fired(id) => id,
                    _ => {
                        let id = tick.timers.after(next_gap(self.dropped), None);
                        self.timer = Some(id);
                        id
                    }
                };
                if tick.timers.fired(timer) {
                    rocks::drop(tick.world, fall, &mut self.seed, &mut self.dropped);
                    self.timer = Some(tick.timers.after(next_gap(self.dropped), None));
                }
            }
        }
        let words = if run.over {
            format!(
                "Hit! {:.1} s (Best {:.1} s) — Space / Enter to retry",
                run.seconds, self.best
            )
        } else if !self.started {
            if self.best > 0.0 {
                format!("WASD / Arrows to start   Best {:.1} s", self.best)
            } else {
                "WASD / Arrows to start".to_owned()
            }
        } else {
            format!("{:.1} s", run.seconds)
        };
        if let Some(text) = tick.world.get_mut::<Text>(entity) {
            if text.content != words {
                text.content = words;
            }
        }
    }
}

/// The first entity with a `T`, and a copy of it.
fn first<T: Copy + 'static>(world: &World) -> Option<(Entity, T)> {
    world.query::<T>().next().map(|(e, t)| (e, *t))
}

/// The player at the move actions' velocity, held inside the arena even
/// when a step is long.
fn steer(tick: &mut Tick<'_>) {
    let Some((entity, player)) = first::<Player>(tick.world) else {
        return;
    };
    let Some(at) = tick.world.get::<Transform2D>(entity).map(|t| t.translation) else {
        return;
    };
    let at = at.clamp(-player.arena, player.arena);
    if let Some(transform) = tick.world.get_mut::<Transform2D>(entity) {
        transform.translation = at;
    }
    let wish = Vec2::new(
        tick.input.action_axis("move_left", "move_right"),
        tick.input.action_axis("move_down", "move_up"),
    )
    .clamp_length_max(1.0);
    let mut velocity = wish * player.speed;
    if tick.delta > 0.0 {
        for axis in 0..2 {
            let max_step = (player.arena[axis] - at[axis]) / tick.delta;
            let min_step = (-player.arena[axis] - at[axis]) / tick.delta;
            velocity[axis] = velocity[axis].clamp(min_step, max_step);
        }
    }
    if let Some(body) = tick.world.get_mut::<RigidBody2D>(entity) {
        body.velocity = velocity;
    }
}

/// The player, if a rock began touching it this step.
fn hit_player(tick: &Tick<'_>) -> Option<Entity> {
    let (player, _) = first::<Player>(tick.world)?;
    tick.events
        .iter()
        .filter(|event| event.touch == Touch::Began)
        .filter_map(|event| event.other(player))
        .any(|other| tick.world.get::<Rock>(other).is_some())
        .then_some(player)
}

fanalor_core::export_game!(Dodge::default());
