//! The sample platformer, as a game crate: what the editor loads and plays,
//! and what `fanalor-platformer` ships.
//!
//! What the two turns are for, in the smallest game that shows it. The edge
//! — the frame the jump key went down — is read in [`Game::update`], because
//! that is the only place an edge is seen exactly once. The walker is
//! moved in [`Game::fixed_update`], because a move made per frame is scaled
//! by the frame rate. Unity and Godot split `Update`/`FixedUpdate`
//! and `_process`/`_physics_process` over the same two facts.
//!
//! The level is `scenes/platformer.ron`, authored like any scene; the game
//! finds what it acts on there by its own components ([`components`]): the
//! [`Walker`](components::Walker) the keys move — a `CharacterBody2D` that
//! pushes the level's crates — every
//! [`Coin`](components::Coin), the [`Goal`](components::Goal) and the
//! [`CoinCounter`](components::CoinCounter). `A`/`D` or the arrows walk,
//! `Space` jumps, `R` starts the run again from the first level, F5 saves,
//! F9 loads, F1 then a key rebinds the jump — and keeps it for the next
//! run — and F11 (or the HUD's button) goes fullscreen and back. Falling
//! off the world returns to that level's start. Escape pauses, and the
//! pause menu opens the engine's options screen ([`menu`]): display,
//! volumes, controls.

#![warn(missing_docs)]

use fanalor_assets::AssetPath;
use fanalor_core::{Binding, Game, KeyCode, Tick, Touch};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{ComponentRegistry, Transform};

pub mod camera;
pub mod coins;
pub mod components;
pub mod display;
pub mod jump;
pub mod ladder;
pub mod menu;
pub mod progress;
pub mod touch_hints;
pub mod walker;

use components::{Goal, SaveButton};

/// The first level, under the asset root.
pub const FIRST_LEVEL: &str = "scenes/platformer.ron";

/// Below this the walker fell out of the level and is put back at the start.
///
/// Well under the ground the first level stands on: a step that only checks
/// the walker has started to fall must not catch it here.
const PIT: f32 = -8.0;

/// The game's state between two turns: made fresh for every play in the
/// editor, and again when its code is reloaded. What must outlive both —
/// the coins taken — is on the scene's [`CoinCounter`](components::CoinCounter).
#[derive(Debug, Default)]
pub struct Platformer {
    /// A jump asked for this frame, kept for the steps to spend: the one
    /// piece of state the two turns share. Without it the fixed turn would
    /// have to read the key edge itself and would miss it on a frame that
    /// owes no step. It also forgives a press a moment early or late
    /// ([`jump`]).
    jump: jump::JumpTiming,
    /// F1 was pressed: the next key becomes jump.
    rebinding: bool,
    /// The pause menu or the options screen, when one is over the level.
    menu: menu::Menu,
    /// The walker was found to be no character, and that was said.
    warned_not_character: bool,
    /// [`Tick::load_scene`] was asked for. The next update counts the new
    /// scene's coins: [`Game::start`] does not run again after a load.
    scene_loaded: bool,
    /// The last goal was touched. `R` clears it and loads [`FIRST_LEVEL`].
    won: bool,
}

impl Game for Platformer {
    fn register(&self, registry: &mut ComponentRegistry) {
        components::register(registry);
    }

    fn start(&mut self, tick: &mut Tick<'_>) {
        // The display and the volumes the options screen kept; the
        // controls the loop has laid over the map already.
        fanalor_core::options::Settings::apply_saved(tick);
        coins::start(tick.world);
        if walker::find(tick.world).is_none() {
            log::warn!("the scene has no Walker: nothing for the keys to move");
        }
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        if self.scene_loaded {
            coins::extend_total(tick.world);
            self.scene_loaded = false;
        }
        touch_hints::reveal_on_touch(tick);
        if self.menu.update(tick) {
            return;
        }
        let Some(walker) = walker::find(tick.world) else {
            return;
        };
        let save_clicked = tick
            .world
            .query::<SaveButton>()
            .any(|(button, _)| tick.ui.clicked(button));
        if self.rebinding {
            if let Some(binding) = tick.input.pressed_binding() {
                tick.actions.rebind("jump", 0, binding);
                log::info!("jump is now {binding:?}");
                // Kept for the next run, in the player's folder — or the
                // page's storage, in a browser.
                if let Err(e) = tick.save_controls() {
                    log::error!("could not keep the new jump: {e}");
                }
                self.rebinding = false;
            }
        } else if tick.input.was_binding_pressed(Binding::Key(KeyCode::F1)) {
            log::info!("press a key for jump");
            self.rebinding = true;
        } else if save_clicked || tick.input.was_binding_pressed(Binding::Key(KeyCode::F5)) {
            let taken = coins::taken(tick.world);
            progress::save(tick, walker, taken);
            // Let go of the focus a click gave it, or the pad's South —
            // jump — would press it again on the next jump.
            tick.ui.focus(None);
        } else if display::asked(tick) {
            display::toggle(tick);
            tick.ui.focus(None);
        } else if tick.input.was_binding_pressed(Binding::Key(KeyCode::F9)) {
            if let Some(loaded) = progress::load(tick, walker) {
                coins::set(tick.world, loaded);
            }
        } else if tick.input.was_binding_pressed(Binding::Key(KeyCode::KeyR)) {
            self.won = false;
            self.jump.clear();
            coins::reset(tick.world);
            self.scene_loaded = true;
            walker::place(tick.world, walker, Vec2::ZERO);
            match AssetPath::new(FIRST_LEVEL) {
                Ok(path) => tick.load_scene(&path),
                Err(e) => log::error!("could not open {FIRST_LEVEL}: {e}"),
            }
        } else if tick.input.action("jump").pressed() {
            self.jump.ask();
        }
        if self.won {
            coins::show_victory(tick.world);
        }
        camera::follow(tick, walker);
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        let Some(walker) = walker::find(tick.world) else {
            return;
        };
        if tick
            .world
            .get::<Transform>(walker)
            .is_some_and(|transform| transform.translation.y < PIT)
        {
            walker::place(tick.world, walker, Vec2::ZERO);
            self.jump.clear();
        }
        // A load asked for this frame swaps the scene at the end of it.
        // Scoring the scene we are leaving would count its coins twice.
        if self.scene_loaded {
            self.jump.clear();
            return;
        }
        if self.menu.is_open() {
            // Paused: the walker stands where it is, whatever is held.
            self.jump.clear();
            let moved = walker::halt(tick, walker);
            self.warn_unless(moved);
            return;
        }
        let worth = coins::take(tick, walker);
        if worth > 0 {
            coins::add(tick.world, worth);
        }
        if let Some((goal, next)) = reached_goal(tick, walker) {
            if next.is_empty() {
                // An empty path is the last level, not a scene to load.
                tick.world.despawn(goal);
                self.won = true;
            } else {
                // The walker, camera and HUD are `Persistent` and come along;
                // everything else is replaced once this frame is over.
                match AssetPath::new(&next) {
                    Ok(path) => {
                        tick.load_scene(&path);
                        self.scene_loaded = true;
                        walker::place(tick.world, walker, Vec2::ZERO);
                    }
                    Err(e) => log::error!("the goal names no scene: {e}"),
                }
            }
        }
        // Spent, not read: a jump is taken once, whether it was asked for
        // one step ago or three, on the floor or just off it.
        let jump = self
            .jump
            .step(tick.delta, walker::grounded(tick.world, walker));
        let held = tick.input.action("jump").is_held();
        walker::steer(tick, walker, jump, |rise| self.jump.shape(rise, held));
        ladder::climb(tick, walker);
        let moved = walker::step(tick, walker);
        self.warn_unless(moved);
        if self.won {
            coins::show_victory(tick.world);
        }
    }
}

impl Platformer {
    /// Says once, not every step, that the walker could not be moved.
    fn warn_unless(&mut self, moved: bool) {
        if !moved && !self.warned_not_character {
            log::warn!("the walker needs a CharacterBody2D, a Collider and a Transform to move");
        }
        self.warned_not_character |= !moved;
    }
}

/// The goal `walker` began touching this step, and the scene it names.
/// An empty scene is the last level.
fn reached_goal(tick: &Tick<'_>, walker: Entity) -> Option<(Entity, String)> {
    tick.events
        .iter()
        .filter(|event| event.touch == Touch::Began)
        .filter_map(|event| event.other(walker))
        .find_map(|other| {
            tick.world
                .get::<Goal>(other)
                .map(|goal| (other, goal.next.clone()))
        })
}

fanalor_core::export_game!(Platformer::default());
