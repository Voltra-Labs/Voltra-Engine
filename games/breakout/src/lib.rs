//! Breakout: a paddle, a ball and a wall of bricks — the physics, its
//! collision events and a HUD, in a game of its own.
//!
//! The ball waits on the paddle until the player launches it, so a page
//! that is not focused yet does not spend the three balls. It leaves the
//! way the paddle is being steered, then keeps a speed that rises as the
//! wall comes down and an angle off both axes, tilts off the paddle's top, and
//! takes each brick it begins touching. A cleared wall or a spent last ball
//! stops play until the player starts the same level again.

#![warn(missing_docs)]

mod fx;
mod physics;

use fanalor_assets::AssetPath;
use fanalor_core::{Game, Tick, Touch};
use fanalor_ecs::{Entity, World};
use fanalor_scene::{ComponentRegistry, Sprite2D, Text, Transform2D};
use serde::{Deserialize, Serialize};

/// The first scene, under the game's asset root.
pub const FIRST_SCENE: &str = "scenes/main.ron";

/// Below this the ball is lost and held for another serve.
const FLOOR: f32 = -6.0;

/// The paddle: steered by the move actions at `speed` world units a
/// second, kept within `reach` of the middle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paddle {
    /// World units a second.
    pub speed: f32,
    /// How far from the middle it may go.
    pub reach: f32,
}

impl Paddle {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Paddle";
}

impl Default for Paddle {
    fn default() -> Self {
        Self {
            speed: 10.0,
            reach: 7.0,
        }
    }
}

/// The ball: always moving once launched, at `speed` against a full wall
/// and quickening to `top_speed` as the wall comes down.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ball {
    /// World units a second, held steady, while the wall is whole.
    pub speed: f32,
    /// World units a second as the last brick goes.
    pub top_speed: f32,
    /// Where a new ball used to start. The serve now sits on the paddle;
    /// the field stays so older scenes still read.
    pub serve: fanalor_render::glam::Vec2,
}

impl Ball {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Ball";

    /// The speed with `left` of a wall of `wall` bricks standing: `speed`
    /// for a whole wall, `top_speed` for an empty one, evenly between.
    pub fn speed_with(&self, left: usize, wall: usize) -> f32 {
        if wall == 0 {
            return self.speed;
        }
        let gone = 1.0 - (left.min(wall) as f32 / wall as f32);
        self.speed + (self.top_speed - self.speed) * gone
    }
}

impl Default for Ball {
    fn default() -> Self {
        Self {
            speed: 7.0,
            top_speed: 10.0,
            serve: fanalor_render::glam::Vec2::new(0.0, -3.0),
        }
    }
}

/// A brick, worth `points` when the ball breaks it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brick {
    /// Added to the score when it breaks.
    pub points: u32,
}

impl Brick {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Brick";
}

impl Default for Brick {
    fn default() -> Self {
        Self { points: 10 }
    }
}

/// The score and the balls left, shown in its entity's text. On a
/// component, so it lives through the editor reloading this code.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Score {
    /// Points so far.
    pub points: u32,
    /// Balls left, the one in play included.
    pub balls: u32,
}

impl Score {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Score";
}

impl Default for Score {
    fn default() -> Self {
        Self {
            points: 0,
            balls: 3,
        }
    }
}

/// The game. Made afresh for every play in the editor.
///
/// Each match, and each ball after a life, starts waiting on the paddle.
#[derive(Debug)]
pub struct Breakout {
    /// The ball is held on the paddle until launch.
    serving: bool,
    /// Launch was asked for this frame, where the key edge is visible.
    launch: bool,
    /// The most bricks seen standing: the whole wall the ball quickens
    /// against.
    wall: usize,
}

impl Default for Breakout {
    fn default() -> Self {
        Self {
            serving: true,
            launch: false,
            wall: 0,
        }
    }
}

impl Game for Breakout {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Paddle>(Paddle::NAME).with_template();
        registry.register::<Ball>(Ball::NAME).with_template();
        registry.register::<Brick>(Brick::NAME).with_template();
        registry.register::<Score>(Score::NAME).with_template();
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        physics::steer_paddle(tick);
        let Some((ball, settings)) = first::<Ball>(tick.world) else {
            return;
        };
        if match_over(tick.world) {
            physics::freeze(tick.world, ball);
            return;
        }
        let standing = tick.world.query::<Brick>().count();
        self.wall = self.wall.max(standing);
        if self.serving {
            physics::park_on_paddle(tick.world, ball);
            if self.launch {
                self.serving = false;
                self.launch = false;
                // Sent the way the paddle is being steered, right if not.
                let lean = tick.input.action_axis("move_left", "move_right");
                let speed = settings.speed_with(standing, self.wall);
                physics::launch(tick.world, ball, speed, lean);
            }
            return;
        }
        let broken = break_bricks(tick, ball);
        let standing = tick.world.query::<Brick>().count();
        if standing == 0 {
            add_points(tick.world, broken, false);
            physics::freeze(tick.world, ball);
            return;
        }
        let tilt = physics::paddle_tilt(tick, ball);
        physics::keep_moving(
            tick.world,
            ball,
            settings.speed_with(standing, self.wall),
            tilt,
        );
        let lost = tick
            .world
            .get::<Transform2D>(ball)
            .is_some_and(|t| t.translation.y < FLOOR);
        if lost {
            let left = balls_left(tick.world).saturating_sub(1);
            add_points(tick.world, broken, true);
            if left == 0 {
                physics::freeze(tick.world, ball);
            } else {
                self.serving = true;
                physics::park_on_paddle(tick.world, ball);
            }
        } else if broken > 0 {
            add_points(tick.world, broken, false);
        }
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        let Some((entity, score)) = first::<Score>(tick.world) else {
            return;
        };
        let over = match_over(tick.world);
        let go = tick.input.action("jump").pressed() || tick.input.action("ui_accept").pressed();
        if over && go {
            if let Ok(path) = AssetPath::new(FIRST_SCENE) {
                tick.load_scene(&path);
            } else {
                log::error!("could not open {FIRST_SCENE}");
            }
            *self = Self::default();
        } else if self.serving && go {
            self.launch = true;
        }
        let left = tick.world.query::<Brick>().count();
        let words = if left == 0 {
            format!(
                "Cleared! {} pts — Space / Enter to play again",
                score.points
            )
        } else if score.balls == 0 {
            format!(
                "Game over: {} pts — Space / Enter to play again",
                score.points
            )
        } else if self.serving {
            format!(
                "Score {}   Balls {} — Space / Up to launch",
                score.points, score.balls
            )
        } else {
            format!("Score {}   Balls {}", score.points, score.balls)
        };
        if let Some(text) = tick.world.get_mut::<Text>(entity) {
            if text.content != words {
                text.content = words;
            }
        }
    }
}

/// The first entity with a `T`, and a copy of it.
pub(crate) fn first<T: Copy + 'static>(world: &World) -> Option<(Entity, T)> {
    world.query::<T>().next().map(|(e, t)| (e, *t))
}

/// No bricks left, or no balls left.
fn match_over(world: &World) -> bool {
    world.query::<Brick>().next().is_none() || balls_left(world) == 0
}

/// Balls on the score, or `0` when the level has no score yet.
fn balls_left(world: &World) -> u32 {
    first::<Score>(world).map_or(0, |(_, score)| score.balls)
}

/// Writes `broken` onto the score, and spends a ball when `lost`.
fn add_points(world: &mut World, broken: u32, lost: bool) {
    let Some((entity, mut score)) = first::<Score>(world) else {
        return;
    };
    score.points += broken;
    if lost {
        score.balls = score.balls.saturating_sub(1);
    }
    if let Some(stored) = world.get_mut::<Score>(entity) {
        *stored = score;
    }
}

/// Takes every brick the ball began touching this step, and sprays a burst
/// of its colour. What they were worth.
fn break_bricks(tick: &mut Tick<'_>, ball: Entity) -> u32 {
    let hit: Vec<Entity> = tick
        .events
        .iter()
        .filter(|event| event.touch == Touch::Began)
        .filter_map(|event| event.other(ball))
        .filter(|other| tick.world.get::<crate::Brick>(*other).is_some())
        .collect();
    let mut worth = 0;
    for brick in hit {
        let points = tick.world.get::<Brick>(brick).map_or(0, |b| b.points);
        let at = tick.world.get::<Transform2D>(brick).map(|t| t.translation);
        let color = tick.world.get::<Sprite2D>(brick).map(|s| s.color);
        if tick.world.despawn(brick) {
            worth += points;
            if let (Some(at), Some(color)) = (at, color) {
                fx::brick_burst(tick.world, at, color);
            }
        }
    }
    worth
}

fanalor_core::export_game!(Breakout::default());
