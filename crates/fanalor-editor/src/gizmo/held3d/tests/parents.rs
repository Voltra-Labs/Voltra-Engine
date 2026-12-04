//! A drag under parents: an uneven parent's shear is not written into
//! the child, a primary under a selected parent moves once, a turn's
//! angles leave the typed ones for an undo, an Escape puts all back.

use super::*;

/// A child turned about Z under a parent scaled (1, 3, 1): the case a
/// world round trip shears.
fn under_uneven_parent(world: &mut World) -> (Entity, Entity) {
    let parent = spawn(world, Vec3::ZERO);
    world.insert(
        parent,
        Transform3D::default().with_scale(Vec3::new(1.0, 3.0, 1.0)),
    );
    let child = spawn(world, Vec3::ZERO);
    world.insert(
        child,
        Transform3D::default().with_rotation(Quat::from_rotation_z(0.7)),
    );
    hierarchy::set_parent(world, child, parent).expect("parents");
    (parent, child)
}

fn local(world: &World, e: Entity) -> Transform3D {
    *world.get::<Transform3D>(e).expect("a transform")
}

#[test]
fn a_move_under_an_uneven_parent_changes_only_the_translation() {
    let mut world = World::new();
    let (_, child) = under_uneven_parent(&mut world);
    let before = local(&world, child);
    let mut selection = Selection::default();
    selection.add(child);
    let mut held = held(
        &world,
        &selection,
        Tool::Translate,
        Handle3D::Axis(Axis3::Y),
        HandlePivot::Pivot,
    );
    // Nowhere first: nothing at all changes.
    let still = held.drag.change_at(held.drag.frame.origin + Vec3::X, None);
    assert!(held.apply(&mut world, still, &mut EulerHints::default()));
    assert_eq!(
        local(&world, child),
        before,
        "a zero move writes nothing new"
    );
    // Up three metres of world: one of the parent's (three-times) units.
    let up = held
        .drag
        .change_at(held.drag.frame.origin + Vec3::X + Vec3::Y * 3.0, None);
    assert!(held.apply(&mut world, up, &mut EulerHints::default()));
    let after = local(&world, child);
    assert!(after.translation.distance(Vec3::Y) < 1e-5, "{after:?}");
    assert_eq!(after.rotation, before.rotation);
    assert_eq!(after.scale, before.scale);
    assert!(at(&world, child).distance(Vec3::Y * 3.0) < 1e-5);
}

#[test]
fn a_turn_under_an_uneven_parent_keeps_the_scale() {
    let mut world = World::new();
    let (_, child) = under_uneven_parent(&mut world);
    let before = local(&world, child);
    let mut selection = Selection::default();
    selection.add(child);
    let mut held = held(
        &world,
        &selection,
        Tool::Rotate,
        Handle3D::Ring(Axis3::Y),
        HandlePivot::Pivot,
    );
    // From +X to −Z through the eighth between: a quarter about +Y.
    held.drag.change_at(Vec3::new(1.0, 0.0, -1.0), None);
    let quarter = held.drag.change_at(Vec3::NEG_Z, None);
    assert!(held.apply(&mut world, quarter, &mut EulerHints::default()));
    let after = local(&world, child);
    assert_eq!(after.scale, before.scale, "no scale out of the parent's");
    // The parent has no turn: the local turn is the world one.
    let expected = Quat::from_rotation_y(FRAC_PI_2) * before.rotation;
    assert!(same_turn(after.rotation, expected, 1e-5), "{after:?}");
}

#[test]
fn a_turn_under_a_turned_parent_turns_about_the_world_axis() {
    let mut world = World::new();
    let parent = spawn(&mut world, Vec3::ZERO);
    world.insert(
        parent,
        Transform3D::default().with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
    );
    let child = spawn(&mut world, Vec3::ZERO);
    hierarchy::set_parent(&mut world, child, parent).expect("parents");
    let mut selection = Selection::default();
    selection.add(child);
    let mut held = held(
        &world,
        &selection,
        Tool::Rotate,
        Handle3D::Ring(Axis3::Y),
        HandlePivot::Pivot,
    );
    held.drag.change_at(Vec3::new(1.0, 0.0, -1.0), None);
    let quarter = held.drag.change_at(Vec3::NEG_Z, None);
    assert!(held.apply(&mut world, quarter, &mut EulerHints::default()));
    let world_rotation = hierarchy::world_transform_3d(&world, child).rotation;
    let expected = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2);
    assert!(same_turn(world_rotation, expected, 1e-5));
}

#[test]
fn a_primary_under_a_selected_parent_moves_once() {
    let mut world = World::new();
    let parent = spawn(&mut world, Vec3::ZERO);
    let child = spawn(&mut world, Vec3::new(1.0, 0.0, 0.0));
    hierarchy::set_parent(&mut world, child, parent).expect("parents");
    let before = at(&world, child);
    let mut selection = Selection::default();
    selection.add(parent);
    selection.add(child);
    assert_eq!(selection.primary(), Some(child));
    let mut held = held(
        &world,
        &selection,
        Tool::Translate,
        Handle3D::Axis(Axis3::X),
        HandlePivot::Pivot,
    );
    assert_eq!(held.primary(), child, "the gizmo is on the primary");
    assert_eq!(held.carried().collect::<Vec<_>>(), vec![parent]);
    let change = held
        .drag
        .change_at(held.drag.frame.origin + Vec3::new(3.0, 0.0, 0.0), None);
    assert!(held.apply(&mut world, change, &mut EulerHints::default()));
    assert!(at(&world, child).distance(before + Vec3::new(2.0, 0.0, 0.0)) < 1e-5);
    assert!(at(&world, parent).distance(Vec3::new(2.0, 0.0, 0.0)) < 1e-5);
    // The primary despawned: over, though it is not what is written.
    world.despawn(child);
    assert!(!held.apply(&mut world, change, &mut EulerHints::default()));
}

#[test]
fn a_long_turn_leaves_the_typed_angles_for_an_undo() {
    let mut world = World::new();
    let a = spawn(&mut world, Vec3::ZERO);
    let mut hints = EulerHints::default();
    let typed = hints.typed(a, Vec3::new(0.0, 180.0, 0.0));
    world.insert(a, Transform3D::default().with_rotation(typed));
    let mut selection = Selection::default();
    selection.add(a);
    let carried = Carried3D::of(
        &world,
        &selection,
        Tool::Rotate,
        HandleSpace::Global,
        HandlePivot::Pivot,
    )
    .expect("a primary");
    let grip = Grip3D {
        tool: Tool::Rotate,
        handle: Handle3D::Ring(Axis3::Y),
        frame: carried.frame,
        space: HandleSpace::Global,
        basis: basis(),
        start_scale: carried.primary.scale,
    };
    let drag = Drag3D::begin_at(grip, carried.frame.origin + Vec3::X);
    let mut held = Held3D::new(drag, a, carried.entities, &world, &mut hints);
    for i in 1..=20 {
        let angle = i as f32 * 0.02;
        let change = held
            .drag
            .change_at(Vec3::new(angle.cos(), 0.0, -angle.sin()), None);
        assert!(held.apply(&mut world, change, &mut hints));
    }
    let shown = hints.degrees(a, local(&world, a).rotation);
    assert!(
        (shown.y - (180.0 + 0.4f32.to_degrees())).abs() < 1e-2,
        "{shown}"
    );
    // Undo: the typed rotation back, and the typed angles with it.
    world.insert(a, Transform3D::default().with_rotation(typed));
    assert_eq!(hints.degrees(a, typed), Vec3::new(0.0, 180.0, 0.0));
}

#[test]
fn a_restore_puts_everything_back() {
    let mut world = World::new();
    let (_, child) = under_uneven_parent(&mut world);
    let other = spawn(&mut world, Vec3::new(4.0, 0.0, 0.0));
    let before = (local(&world, child), local(&world, other));
    let mut selection = Selection::default();
    selection.add(other);
    selection.add(child);
    let mut held = held(
        &world,
        &selection,
        Tool::Scale,
        Handle3D::Uniform,
        HandlePivot::Centre,
    );
    let change = Change3D::Stretch(Vec3::splat(2.0));
    assert!(held.apply(&mut world, change, &mut EulerHints::default()));
    assert_ne!(local(&world, other), before.1);
    held.restore(&mut world);
    assert_eq!((local(&world, child), local(&world, other)), before);
}
