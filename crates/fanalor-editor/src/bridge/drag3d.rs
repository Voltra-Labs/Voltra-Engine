//! The bridge's `drag` on a 3D entity: what a gizmo drag from one world
//! point to another does, through the viewport's own arithmetic
//! ([`Drag3D`]) and snapping — the 3D twin of [`crate::gizmo::drag_to`].
//!
//! The bridge names points, not a pointer, so each is brought onto the
//! handle `axis` names (its line or plane) rather than met by a ray; with
//! no axis a move goes by the points' difference and a scale by the ratio
//! of their distances from the entity. The entity named is dragged alone,
//! about its own origin, as the 2D `drag` drags it. A turn goes the
//! shorter way round from `from` to `to`, so one drag turns less than
//! 180°; more takes two.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::hierarchy;

use crate::euler_hint::EulerHints;
use crate::gizmo::drag3d::Drag3D;
use crate::gizmo::grip3d::{Basis3D, Grip3D};
use crate::gizmo::handle3d::{Axis3, GizmoFrame3D, Handle3D, HandleSpace};
use crate::gizmo::held3d::Held3D;
use crate::gizmo::screen3d::Screen3D;
use crate::snap::Snap;
use crate::tool::Tool;
use crate::view3d::Viewport3D;

/// The view size the bridge's drags measure the view's handles in: only
/// the view ring and the view plane use the editor camera's facing, and
/// nothing the bridge can name uses its size.
const NOMINAL_VIEW: Vec2 = Vec2::new(1280.0, 720.0);

/// What of the editor a bridge drag reads and writes.
pub(super) struct Tools<'a> {
    /// The 3D view: its camera and its handle space.
    pub view: &'a Viewport3D,
    /// The snapping settings.
    pub snap: &'a Snap,
    /// The inspector's Euler angles, which a turn writes.
    pub hints: &'a mut EulerHints,
}

/// Drags `target` with `tool` from `from` to `to` by the handle `axis`
/// names in `space` (the toolbar's when `None`), snapped as the viewport
/// is, its Euler hint following a turn. Refuses, changing nothing, a
/// handle or space it does not know.
pub(super) fn drag(
    tools: Tools<'_>,
    world: &mut World,
    target: Entity,
    tool: Tool,
    (from, to): (Vec3, Vec3),
    axis: Option<&str>,
    space: Option<&str>,
) -> Result<(), String> {
    if !(from.is_finite() && to.is_finite()) {
        return Err("the points must be numbers".into());
    }
    let space = match space {
        None => tools.view.space,
        Some("global") => HandleSpace::Global,
        Some("local") => HandleSpace::Local,
        Some(other) => return Err(format!("{other:?} is no space: global or local")),
    };
    let handle = handle(tool, axis)?;
    let start = hierarchy::world_transform_3d(world, target);
    let rotation = if tool == Tool::Scale || space == HandleSpace::Local {
        start.rotation.normalize()
    } else {
        Quat::IDENTITY
    };
    let frame = GizmoFrame3D {
        origin: start.translation,
        rotation,
    };
    let camera = tools.view.camera;
    let basis = Screen3D::new(tools.view.view(NOMINAL_VIEW), NOMINAL_VIEW)
        .and_then(|screen| Basis3D::of(&screen, frame.origin))
        .unwrap_or(Basis3D {
            forward: camera.forward(),
            right: camera.right(),
            up: camera.up(),
            per_point: 1.0e-3,
        });
    let grip = Grip3D {
        tool,
        handle: handle.unwrap_or(match tool {
            Tool::Scale => Handle3D::Uniform,
            _ => Handle3D::Screen,
        }),
        frame,
        space,
        basis,
        start_scale: world
            .get::<fanalor_scene::Transform3D>(target)
            .map_or(start.scale, |local| local.scale),
    };
    let mut drag = match handle {
        Some(_) => Drag3D::begin_at(grip, from),
        None => grip.free(from),
    };
    // Through the middle as well, so a turn knows which way it went round:
    // the two points are all the bridge names, so a turn is the shorter
    // way from one to the other — less than half a turn. A turn of more
    // is two drags.
    drag.change_at(from.lerp(to, 0.5), None);
    let change = drag.change_at(to, tools.snap.increment(tool, false));
    let mut held = Held3D::new(drag, target, vec![(target, start)], world, tools.hints);
    if held.apply(world, change, tools.hints) {
        Ok(())
    } else {
        Err("its transform could not be set".into())
    }
}

/// The handle `axis` names for `tool`; `None` for a free move or scale.
fn handle(tool: Tool, axis: Option<&str>) -> Result<Option<Handle3D>, String> {
    let along = |name: &str| match name {
        "x" => Some(Axis3::X),
        "y" => Some(Axis3::Y),
        "z" => Some(Axis3::Z),
        _ => None,
    };
    let handle = match (tool, axis) {
        (Tool::Translate | Tool::Scale, None) => None,
        (Tool::Rotate, None) => Some(Handle3D::Ring(Axis3::Y)),
        (Tool::Rotate, Some("view")) => Some(Handle3D::ViewRing),
        (Tool::Translate, Some("view")) => Some(Handle3D::Screen),
        (Tool::Translate, Some("xy" | "yx")) => Some(Handle3D::Plane(Axis3::Z)),
        (Tool::Translate, Some("yz" | "zy")) => Some(Handle3D::Plane(Axis3::X)),
        (Tool::Translate, Some("xz" | "zx")) => Some(Handle3D::Plane(Axis3::Y)),
        (Tool::Rotate, Some(name)) => along(name).map(Handle3D::Ring),
        (_, Some(name)) => along(name).map(Handle3D::Axis),
    };
    match (axis, handle) {
        (Some(name), None) => Err(format!(
            "{name:?} is no handle of {}: x, y or z{}",
            tool.label(),
            match tool {
                Tool::Translate => ", xy, yz, xz or view",
                Tool::Rotate => " or view",
                Tool::Scale => "",
            }
        )),
        _ => Ok(handle),
    }
}

#[cfg(test)]
mod tests;
