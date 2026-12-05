//! What a 3D drag carries: the selection's tops with their transforms
//! when it began, where the gizmo stands over them, and the one change
//! written to them all each frame.
//!
//! The 2D [`follow`](super::follow) rule with the pivot made a choice:
//! the gizmo stands on the primary (Pivot) or at the middle of the carried
//! origins (Centre, Godot's), and every carried entity takes the same
//! [`Change3D`] about that point. What is carried is the selection's
//! [`tops`](Selection::tops): a primary under another selected entity
//! places the gizmo but is carried by that ancestor, never moved twice.
//! The change is worked out in world space and written in each entity's
//! parent's space ([`Change3D::local`]), so a parented entity keeps its
//! parent and stores what puts it where the drag says.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_scene::{hierarchy, Transform3D};

use super::change3d::Change3D;
use super::drag3d::Drag3D;
use super::handle3d::{GizmoFrame3D, HandlePivot, HandleSpace};
use crate::euler_hint::{nearest_degrees, EulerHints};
use crate::selection::Selection;
use crate::tool::Tool;

/// The selection a drag would carry, and where its gizmo stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Carried3D {
    /// The gizmo's frame: where it stands and which way its axes point.
    pub frame: GizmoFrame3D,
    /// The primary: what the gizmo stands on with Pivot, and whose axes
    /// Local uses. Carried itself only when it is one of `entities`.
    pub primary_entity: Entity,
    /// The primary's world transform.
    pub primary: Transform3D,
    /// Every carried entity with its world transform: the selection's
    /// [`tops`](Selection::tops) — what hangs under a selected entity
    /// already moves with it — that have a `Transform3D`, in selection
    /// order.
    pub entities: Vec<(Entity, Transform3D)>,
}

impl Carried3D {
    /// What a `tool` drag would carry of `selection` in `world`, and the
    /// gizmo over it; `None` with no live primary, or one with no
    /// `Transform3D`.
    pub fn of(
        world: &World,
        selection: &Selection,
        tool: Tool,
        space: HandleSpace,
        pivot: HandlePivot,
    ) -> Option<Self> {
        let primary_entity = selection.live_primary(world)?;
        world.get::<Transform3D>(primary_entity)?;
        let entities: Vec<(Entity, Transform3D)> = selection
            .tops(world)
            .into_iter()
            .filter(|&e| world.get::<Transform3D>(e).is_some())
            .map(|e| (e, hierarchy::world_transform_3d(world, e)))
            .collect();
        let start = hierarchy::world_transform_3d(world, primary_entity);
        let origin = match pivot {
            HandlePivot::Centre if !entities.is_empty() => {
                entities.iter().map(|(_, t)| t.translation).sum::<Vec3>() / entities.len() as f32
            }
            _ => start.translation,
        };
        // Scale is always along the primary's own axes; see `HandleSpace`.
        let rotation = if tool == Tool::Scale || space == HandleSpace::Local {
            start.rotation.normalize()
        } else {
            Quat::IDENTITY
        };
        Some(Self {
            frame: GizmoFrame3D { origin, rotation },
            primary_entity,
            primary: start,
            entities,
        })
    }
}

/// One carried entity as the drag found it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Start3D {
    entity: Entity,
    /// Its world transform: what the change applies to.
    world: Transform3D,
    /// Its own transform: what an Escape puts back, and what a move or a
    /// turn changes.
    local: Transform3D,
    /// Every ancestor's matrix: the space it is written in.
    parent: Affine3A,
    /// The Euler angles last shown for its rotation: what a turn keeps
    /// the inspector's angles continuous from.
    shown: Vec3,
    /// The rotation the drag last wrote, whose hint the next frame's
    /// replaces: one hint a drag, not one a frame.
    written: Option<Quat>,
}

/// A drag and what it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Held3D {
    /// The grab.
    pub drag: Drag3D,
    primary: Entity,
    carried: Vec<Start3D>,
}

impl Held3D {
    /// `drag` on `primary` carrying `carried` (each with its world
    /// transform), the angles each shows now read from `hints` so a turn
    /// carries on from what the inspector shows.
    pub fn new(
        drag: Drag3D,
        primary: Entity,
        carried: Vec<(Entity, Transform3D)>,
        world: &World,
        hints: &mut EulerHints,
    ) -> Self {
        let carried = carried
            .into_iter()
            .filter_map(|(entity, from)| {
                let local = *world.get::<Transform3D>(entity)?;
                Some(Start3D {
                    entity,
                    world: from,
                    local,
                    parent: hierarchy::parent_matrix_3d(world, entity),
                    shown: hints.degrees(entity, local.rotation),
                    written: None,
                })
            })
            .collect();
        Self {
            drag,
            primary,
            carried,
        }
    }

    /// The primary.
    pub fn primary(&self) -> Entity {
        self.primary
    }

    /// The entities carried, in order.
    #[cfg(test)]
    pub fn carried(&self) -> impl Iterator<Item = Entity> + '_ {
        self.carried.iter().map(|start| start.entity)
    }

    /// Writes `change` to everything carried, each from where it was when
    /// the drag began; `false` when the primary is gone — despawned
    /// mid-drag, its `Transform3D` removed — or could not be written (its
    /// parent collapsed to a point), and the drag is over. Another carried
    /// entity that went away is left behind. A turn shows each one's new
    /// angles in `hints`, carried on from the last.
    pub fn apply(&mut self, world: &mut World, change: Change3D, hints: &mut EulerHints) -> bool {
        if world.get::<Transform3D>(self.primary).is_none() {
            return false;
        }
        let frame = self.drag.frame;
        let turning = self.drag.tool == Tool::Rotate;
        for start in &mut self.carried {
            let written = change
                .local(&frame, &start.world, &start.local, &start.parent)
                .and_then(|to| {
                    let transform = world.get_mut::<Transform3D>(start.entity)?;
                    *transform = to;
                    Some(to)
                });
            let Some(to) = written else {
                if start.entity == self.primary {
                    return false;
                }
                continue;
            };
            if turning {
                let degrees = nearest_degrees(to.rotation, start.shown);
                start.shown = degrees;
                hints.shown(start.entity, start.written, to.rotation, degrees);
                start.written = Some(to.rotation);
            }
        }
        true
    }

    /// Puts everything carried back where the drag found it: an Escape.
    /// What went away mid-drag stays gone.
    pub fn restore(&self, world: &mut World) {
        for start in &self.carried {
            if let Some(transform) = world.get_mut::<Transform3D>(start.entity) {
                *transform = start.local;
            }
        }
    }
}

#[cfg(test)]
mod tests;
