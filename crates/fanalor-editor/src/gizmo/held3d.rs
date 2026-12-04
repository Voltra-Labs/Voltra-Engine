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
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use fanalor_scene::SceneId;

    use super::super::grip3d::{Basis3D, Grip3D};
    use super::super::handle3d::{Axis3, Handle3D};
    use super::super::screen3d::tests::same_turn;
    use super::*;

    fn spawn(world: &mut World, at: Vec3) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Transform3D::from_translation(at));
        e
    }

    fn basis() -> Basis3D {
        Basis3D {
            forward: Vec3::NEG_Z,
            right: Vec3::X,
            up: Vec3::Y,
            per_point: 0.01,
        }
    }

    fn held(
        world: &World,
        selection: &Selection,
        tool: Tool,
        handle: Handle3D,
        pivot: HandlePivot,
    ) -> Held3D {
        let carried =
            Carried3D::of(world, selection, tool, HandleSpace::Global, pivot).expect("a primary");
        let grip = Grip3D {
            tool,
            handle,
            frame: carried.frame,
            space: HandleSpace::Global,
            basis: basis(),
            start_scale: carried.primary.scale,
        };
        let drag = Drag3D::begin_at(grip, carried.frame.origin + Vec3::X);
        Held3D::new(drag, carried.entities, world, &mut EulerHints::default())
    }

    fn at(world: &World, e: Entity) -> Vec3 {
        hierarchy::world_transform_3d(world, e).translation
    }

    #[test]
    fn the_selection_moves_together_and_a_child_through_its_parent() {
        let mut world = World::new();
        let (a, b) = (
            spawn(&mut world, Vec3::ZERO),
            spawn(&mut world, Vec3::new(2.0, 0.0, 0.0)),
        );
        let parent = spawn(&mut world, Vec3::new(0.0, 5.0, 0.0));
        world.insert(
            parent,
            Transform3D::from_translation(Vec3::new(0.0, 5.0, 0.0))
                .with_rotation(Quat::from_rotation_y(FRAC_PI_2)),
        );
        let child = spawn(&mut world, Vec3::new(1.0, 0.0, 0.0));
        hierarchy::set_parent(&mut world, child, parent).expect("parents");
        let child_at = at(&world, child);
        let mut selection = Selection::default();
        selection.add(b);
        selection.add(child);
        selection.add(a);
        let mut held = held(
            &world,
            &selection,
            Tool::Translate,
            Handle3D::Axis(Axis3::X),
            HandlePivot::Pivot,
        );
        let change = held.drag.change_at(Vec3::new(4.0, 0.0, 0.0), None);
        let mut hints = EulerHints::default();
        assert!(held.apply(&mut world, change, &mut hints));
        assert!(at(&world, a).distance(Vec3::new(3.0, 0.0, 0.0)) < 1e-5);
        assert!(at(&world, b).distance(Vec3::new(5.0, 0.0, 0.0)) < 1e-5);
        assert!(at(&world, child).distance(child_at + Vec3::new(3.0, 0.0, 0.0)) < 1e-4);
        assert_eq!(
            hierarchy::parent_of(&world, child),
            Some(parent),
            "still parented"
        );
        // Its local value is what puts it there: the parent's quarter turn
        // carries a world +X of three to a local +Z of three.
        let local = world
            .get::<Transform3D>(child)
            .expect("a transform")
            .translation;
        assert!(local.distance(Vec3::new(1.0, 0.0, 3.0)) < 1e-4, "{local}");
    }

    #[test]
    fn the_centre_stands_between_the_origins_and_turns_them_about_it() {
        let mut world = World::new();
        let (a, b) = (
            spawn(&mut world, Vec3::ZERO),
            spawn(&mut world, Vec3::new(2.0, 0.0, 0.0)),
        );
        let mut selection = Selection::default();
        selection.add(b);
        selection.add(a);
        let carried = Carried3D::of(
            &world,
            &selection,
            Tool::Rotate,
            HandleSpace::Global,
            HandlePivot::Centre,
        )
        .expect("a primary");
        assert!(carried.frame.origin.distance(Vec3::new(1.0, 0.0, 0.0)) < 1e-6);
        let pivot = Carried3D::of(
            &world,
            &selection,
            Tool::Rotate,
            HandleSpace::Global,
            HandlePivot::Pivot,
        )
        .expect("a primary");
        assert_eq!(pivot.frame.origin, Vec3::ZERO, "on the primary");
        let mut held = held(
            &world,
            &selection,
            Tool::Rotate,
            Handle3D::Ring(Axis3::Y),
            HandlePivot::Centre,
        );
        // From +X of the centre to −Z of it: a quarter about +Y.
        held.drag
            .change_at(Vec3::new(1.0, 0.0, 0.0) + Vec3::new(1.0, 0.0, -1.0), None);
        let change = held.drag.change_at(Vec3::new(1.0, 0.0, -1.0), None);
        assert!(held.apply(&mut world, change, &mut EulerHints::default()));
        assert!(at(&world, a).distance(Vec3::new(1.0, 0.0, 1.0)) < 1e-5);
        assert!(at(&world, b).distance(Vec3::new(1.0, 0.0, -1.0)) < 1e-5);
    }

    #[test]
    fn a_despawn_mid_drag_ends_it_and_a_lost_follower_is_left_behind() {
        let mut world = World::new();
        let (a, b) = (
            spawn(&mut world, Vec3::ZERO),
            spawn(&mut world, Vec3::new(2.0, 0.0, 0.0)),
        );
        let mut selection = Selection::default();
        selection.add(b);
        selection.add(a);
        let mut held = held(
            &world,
            &selection,
            Tool::Translate,
            Handle3D::Axis(Axis3::X),
            HandlePivot::Pivot,
        );
        let change = held.drag.change_at(Vec3::new(2.0, 0.0, 0.0), None);
        world.despawn(b);
        assert!(
            held.apply(&mut world, change, &mut EulerHints::default()),
            "a follower gone"
        );
        world.despawn(a);
        assert!(
            !held.apply(&mut world, change, &mut EulerHints::default()),
            "the primary gone"
        );
    }

    #[test]
    fn nothing_is_carried_without_a_3d_primary() {
        let mut world = World::new();
        let flat = world.spawn();
        let mut selection = Selection::default();
        assert!(Carried3D::of(
            &world,
            &selection,
            Tool::Translate,
            HandleSpace::Global,
            HandlePivot::Pivot
        )
        .is_none());
        selection.add(flat);
        assert!(Carried3D::of(
            &world,
            &selection,
            Tool::Translate,
            HandleSpace::Global,
            HandlePivot::Pivot
        )
        .is_none());
    }

    #[test]
    fn local_space_and_the_scale_tool_take_the_primary_s_axes() {
        let mut world = World::new();
        let a = spawn(&mut world, Vec3::ZERO);
        let turn = Quat::from_rotation_y(0.5);
        world.insert(a, Transform3D::default().with_rotation(turn));
        let mut selection = Selection::default();
        selection.add(a);
        let of = |tool, space| {
            Carried3D::of(&world, &selection, tool, space, HandlePivot::Pivot)
                .expect("a primary")
                .frame
                .rotation
        };
        assert_eq!(of(Tool::Translate, HandleSpace::Global), Quat::IDENTITY);
        assert!(same_turn(
            of(Tool::Translate, HandleSpace::Local),
            turn,
            1e-6
        ));
        assert!(same_turn(of(Tool::Scale, HandleSpace::Global), turn, 1e-6));
    }
}
