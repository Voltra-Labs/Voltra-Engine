//! A whole gizmo drag done at once from two world points: what the
//! bridge's 2D `drag` does.

use fanalor_render::glam::Vec2;
use fanalor_scene::Transform2D;

use super::drag::Drag;
use super::handle;
use crate::tool::Tool;

/// Where a drag of `entity` with `tool` from `from` to `to`, world units,
/// leaves it from `start`, snapped by `snap`: what the viewport does over
/// a whole drag, done at once — the move handle grabbed in its centre, the
/// scale handle on both axes, the ring for a turn.
pub(crate) fn drag_to(
    entity: fanalor_ecs::Entity,
    tool: Tool,
    start: Transform2D,
    from: Vec2,
    to: Vec2,
    snap: &crate::snap::Snap,
) -> Transform2D {
    let handle = match tool {
        Tool::Rotate => handle::Handle::Ring,
        Tool::Translate | Tool::Scale => handle::Handle::Both,
    };
    let mut drag = Drag::begin(entity, tool, handle, from, start);
    // Through the middle as well, so a turn knows which way it went round.
    drag.transform(from.lerp(to, 0.5));
    snap.apply(tool, drag.transform(to), false)
}
