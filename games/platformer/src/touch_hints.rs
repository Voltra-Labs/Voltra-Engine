//! The on-screen touch controls' outlines, shown only to a player who
//! touches: on a desktop they are clutter over the level.

use fanalor_core::Tick;
use fanalor_scene::ui::hidden::set_hidden;

use crate::components::TouchHint;

/// Shows every [`TouchHint`] once a finger is on the screen. They start
/// hidden in the level file and stay shown from then on.
pub fn reveal_on_touch(tick: &mut Tick<'_>) {
    if tick.input.touches().is_empty() {
        return;
    }
    let hints: Vec<_> = tick.world.query::<TouchHint>().map(|(e, _)| e).collect();
    for hint in hints {
        set_hidden(tick.world, hint, false);
    }
}
