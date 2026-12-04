//! What a 3D drag carries: the selection's tops with their world
//! transforms when it began, where the gizmo stands over them, and the
//! one change written to them all each frame.
//!
//! The 2D [`follow`](super::follow) rule with the pivot made a choice:
//! the gizmo stands on the primary (Pivot) or at the middle of the carried
//! origins (Centre, Godot's), and every carried entity — the primary
//! among them — takes the same [`Change3D`] about that point. World
//! transforms throughout, written back as local ones through
//! [`hierarchy::set_world_transform_3d`], so a parented entity keeps its
//! parent and stores what puts it where the drag says.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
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
    /// The primary's world transform.
    pub primary: Transform3D,
    /// Every carried entity with its world transform, the primary first:
    /// the selection's [`tops`](Selection::tops) — what hangs under a
    /// selected entity already moves with it — that have a `Transform3D`.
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
        let primary = selection.live_primary(world)?;
        world.get::<Transform3D>(primary)?;
        let mut entities = vec![(primary, hierarchy::world_transform_3d(world, primary))];
        entities.extend(
            selection
                .tops(world)
                .into_iter()
                .filter(|&e| e != primary && world.get::<Transform3D>(e).is_some())
                .map(|e| (e, hierarchy::world_transform_3d(world, e))),
        );
        let start = entities[0].1;
        let origin = match pivot {
            HandlePivot::Pivot => start.translation,
            HandlePivot::Centre => {
                entities.iter().map(|(_, t)| t.translation).sum::<Vec3>() / entities.len() as f32
            }
        };
        // Scale is always along the primary's own axes; see `HandleSpace`.
        let rotation = if tool == Tool::Scale || space == HandleSpace::Local {
            start.rotation.normalize()
        } else {
            Quat::IDENTITY
        };
        Some(Self {
            frame: GizmoFrame3D { origin, rotation },
            primary: start,
            entities,
        })
    }
}

/// A drag and what it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Held3D {
    /// The grab.
    pub drag: Drag3D,
    /// What it carries; its first is the primary.
    pub carried: Vec<(Entity, Transform3D)>,
    /// The Euler angles last shown for each carried entity's local
    /// rotation, beside it: what a turn keeps the inspector's angles
    /// continuous from.
    shown: Vec<Vec3>,
}

impl Held3D {
    /// `drag` carrying `carried`, the angles each shows now read from
    /// `hints` so a turn carries on from what the inspector shows.
    pub fn new(
        drag: Drag3D,
        carried: Vec<(Entity, Transform3D)>,
        world: &World,
        hints: &mut EulerHints,
    ) -> Self {
        let shown = carried
            .iter()
            .map(|&(entity, _)| {
                world
                    .get::<Transform3D>(entity)
                    .map_or(Vec3::ZERO, |local| hints.degrees(entity, local.rotation))
            })
            .collect();
        Self {
            drag,
            carried,
            shown,
        }
    }

    /// The primary.
    pub fn primary(&self) -> Entity {
        self.carried[0].0
    }

    /// Writes `change` to everything carried, each from where it was when
    /// the drag began; `false` when the primary could not be written —
    /// despawned mid-drag, its `Transform3D` removed, its parent collapsed
    /// to a point — and the drag is over. Another carried entity that
    /// went away is left behind. A turn shows each one's new angles in
    /// `hints`, carried on from the last.
    pub fn apply(&mut self, world: &mut World, change: Change3D, hints: &mut EulerHints) -> bool {
        let frame = self.drag.frame;
        for (index, &(entity, from)) in self.carried.iter().enumerate() {
            let to = change.apply(&frame, &from);
            if !hierarchy::set_world_transform_3d(world, entity, &to) {
                if index == 0 {
                    return false;
                }
                continue;
            }
            if self.drag.tool == Tool::Rotate {
                if let Some(local) = world.get::<Transform3D>(entity) {
                    let degrees = nearest_degrees(local.rotation, self.shown[index]);
                    self.shown[index] = degrees;
                    hints.shown(entity, local.rotation, degrees);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
