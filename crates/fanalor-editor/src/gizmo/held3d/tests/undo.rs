//! A 3D drag in the history: N entities, one entry; an Escape, none.

use fanalor_scene::format::{entity_with_id, ComponentRegistry};

use super::*;
use crate::gizmo::Gizmo;
use crate::undo::{History, SceneView, UndoContext, UndoHost};

/// An [`UndoHost`] with no `App` and no GPU behind it.
struct Host(World);

impl UndoHost for Host {
    fn world(&mut self) -> &mut World {
        &mut self.0
    }
    fn reset_physics(&mut self) {}
    fn resolve_scene_assets(&mut self) {}
}

/// Two entities selected, and a move drag along X on them.
fn two(world: &mut World) -> (Selection, Held3D) {
    let a = spawn(world, Vec3::ZERO);
    let b = spawn(world, Vec3::new(2.0, 0.0, 0.0));
    let mut selection = Selection::default();
    selection.add(b);
    selection.add(a);
    let held = held(
        world,
        &selection,
        Tool::Translate,
        Handle3D::Axis(Axis3::X),
        HandlePivot::Pivot,
    );
    (selection, held)
}

/// One editor frame: watched, `drag` run on the world, ended — with a
/// claim when `claim` (the view's while the drag holds).
fn frame(
    history: &mut History,
    host: &mut Host,
    registry: &ComponentRegistry,
    selection: &Selection,
    claim: bool,
    drag: impl FnOnce(&mut World),
) {
    let ids = selection.ids(&host.0);
    history.watch(
        SceneView {
            world: &host.0,
            registry,
            selected: ids.clone(),
        },
        ids.iter().copied(),
    );
    drag(&mut host.0);
    if claim {
        history.claim("Move");
    }
    history.end_frame(SceneView {
        world: &host.0,
        registry,
        selected: ids,
    });
}

#[test]
fn a_drag_of_two_entities_is_one_undo_that_puts_both_back() {
    let registry = ComponentRegistry::with_defaults();
    let mut host = Host(World::new());
    let (mut selection, mut held) = two(&mut host.0);
    let ids = selection.ids(&host.0);
    let mut history = History::default();
    for x in [1.5, 2.0, 3.0, 4.0] {
        frame(
            &mut history,
            &mut host,
            &registry,
            &selection,
            true,
            |world| {
                let change = held.drag.change_at(Vec3::new(x, 0.0, 0.0), None);
                assert!(held.apply(world, change, &mut EulerHints::default()));
            },
        );
    }
    // Let go: a frame with no claim closes the entry.
    frame(
        &mut history,
        &mut host,
        &registry,
        &selection,
        false,
        |_| {},
    );
    assert_eq!(
        history.len(),
        1,
        "one entry for four frames and two entities"
    );

    let mut gizmo = Gizmo::default();
    let ctx = UndoContext {
        registry: &registry,
        selected: &mut selection,
        gizmo: &mut gizmo,
    };
    assert!(history.undo(ctx, &mut host));
    for (&id, x) in ids.iter().zip([2.0, 0.0]) {
        let entity = entity_with_id(&host.0, id).expect("there");
        assert!(at(&host.0, entity).distance(Vec3::new(x, 0.0, 0.0)) < 1e-6);
    }
}

#[test]
fn an_escaped_drag_leaves_everything_as_it_was_and_no_entry() {
    let registry = ComponentRegistry::with_defaults();
    let mut host = Host(World::new());
    let (selection, mut held) = two(&mut host.0);
    let before: Vec<Vec3> = selection.iter().map(|e| at(&host.0, e)).collect();
    let mut history = History::default();
    for x in [2.0, 3.0] {
        frame(
            &mut history,
            &mut host,
            &registry,
            &selection,
            true,
            |world| {
                let change = held.drag.change_at(Vec3::new(x, 0.0, 0.0), None);
                assert!(held.apply(world, change, &mut EulerHints::default()));
            },
        );
    }
    // Escape: put back, and no claim that frame.
    frame(
        &mut history,
        &mut host,
        &registry,
        &selection,
        false,
        |world| {
            held.restore(world);
        },
    );
    assert_eq!(history.len(), 0, "nothing to undo");
    let after: Vec<Vec3> = selection.iter().map(|e| at(&host.0, e)).collect();
    assert_eq!(after, before);
}
