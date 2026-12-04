//! Making an app and handing it the event loop.

use fanalor_render::glam::{Vec2, Vec3};
use winit::event_loop::EventLoop;

use super::platform;
use super::App;
use crate::window::WindowConfig;

/// Earth-ish gravity, in world units per second squared.
///
/// Negative y is down, matching the scene's axes. Not zero, because a physics
/// world that does nothing until a magic number is typed teaches nothing about
/// whether physics is working.
const DEFAULT_GRAVITY: Vec2 = Vec2::new(0.0, -9.81);

/// Earth's gravity in the 3D world: y is up there too, and a unit is a metre.
const DEFAULT_GRAVITY_3D: Vec3 = Vec3::new(0.0, -9.81, 0.0);

impl App {
    /// An app opening a window as `config` describes, saving under a
    /// directory named after its title until told otherwise.
    pub fn new(config: WindowConfig) -> Self {
        Self {
            // Named after the window until the game says otherwise: the
            // title is the one name every app already has.
            saves: crate::saves::Saves::for_game(&config.title),
            config,
            // Set here rather than in `Default`, which cannot express a
            // non-zero field without hand-writing the whole impl for a struct
            // that is otherwise all `None`.
            gravity: DEFAULT_GRAVITY,
            gravity_3d: DEFAULT_GRAVITY_3D,
            ..Default::default()
        }
    }

    /// Runs the game until its window closes.
    ///
    /// On the web this returns at once, the browser driving the loop from
    /// then on; natively it returns when the loop ends.
    pub fn run(self) {
        let event_loop = EventLoop::new().expect("failed to create event loop");
        platform::run(self, event_loop);
    }
}
