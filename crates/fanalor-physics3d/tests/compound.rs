//! Stage 149's compounds: every collider on a body and under it is one
//! rigid shape, weighed as one and moved as one.
//!
//! Acceptance 1: a two-collider compound's centre of mass and inertia
//! match the analytic values to 1e-4 — and, with a part turned obliquely,
//! parry's own compound. Acceptance 2: a compound crate tumbles as one.

mod common;

use common::Scene;
use fanalor_physics3d::colliders::ShapeCache;
use fanalor_physics3d::mass;
use fanalor_physics3d::SolverParams;
use fanalor_render::glam::{EulerRot, Mat3, Quat, Vec3};
use fanalor_scene::hierarchy;
use fanalor_scene::{BodyMass3D, Collider3D, Sensor, Transform3D};

/// A body away from the origin and turned, so its mass is read in its own
/// frame: a 1 m cube on the body itself, and a 2 × 1 × 1 m box on a child
/// two metres along the body's x, turned a quarter about z so its long side
/// runs along the body's y. With a sensor sphere on another child, which
/// weighs nothing.
fn two_box_body(scene: &mut Scene) -> fanalor_ecs::Entity {
    let body = scene.body(
        Vec3::new(5.0, 1.0, -2.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        3.0,
    );
    if let Some(transform) = scene.world.get_mut::<Transform3D>(body) {
        transform.rotation = Quat::from_rotation_y(0.7);
    }
    let long = scene.spawn(Transform3D {
        rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ..Transform3D::from_translation(Vec3::new(2.0, 0.0, 0.0))
    });
    scene
        .world
        .insert(long, Collider3D::cuboid(Vec3::new(1.0, 0.5, 0.5)));
    hierarchy::set_parent(&mut scene.world, long, body).expect("a part under its body");
    let trigger = scene.spawn(Transform3D::from_translation(Vec3::new(-3.0, 0.0, 0.0)));
    scene.world.insert(trigger, Collider3D::sphere(2.0));
    scene.world.insert(trigger, Sensor);
    hierarchy::set_parent(&mut scene.world, trigger, body).expect("a sensor under its body");
    body
}

#[test]
fn acceptance_1_a_two_collider_compound_weighs_as_the_analytic_sum() {
    let mut scene = Scene::new();
    let body = two_box_body(&mut scene);
    let placed = ShapeCache::default().place(
        &scene.world,
        &scene.meshes,
        SolverParams::default().margin(),
    );
    let parts: Vec<_> = placed
        .iter()
        .filter(|collider| collider.owner == body && !collider.sensor)
        .collect();
    assert_eq!(
        parts.len(),
        2,
        "both boxes join the body; the sensor too, but weighs nothing"
    );
    assert_eq!(placed.iter().filter(|c| c.owner == body).count(), 3);

    let mass = mass::of(BodyMass3D::Total(3.0), &parts);

    // Volumes 1 and 2 at one density for 3 kg: 1 kg at x = 0, 2 kg at x = 2.
    assert!((1.0 / mass.inverse_mass - 3.0).abs() < 1e-4, "{mass:?}");
    let centre = Vec3::new(4.0 / 3.0, 0.0, 0.0);
    assert!(
        (mass.local_centre - centre).length() < 1e-4,
        "{:?} centre, {centre:?} expected",
        mass.local_centre
    );
    // About its own centre, the cube is m/6 on every axis; the long box,
    // its 2 m side along y, is 2·(1+1)/12 about y and 2·(4+1)/12 about x
    // and z. Moved to the compound's centre (parallel axis): the cube is
    // 4/3 m away along x, the box 2/3 m, adding m·d² about y and z.
    let cube = Vec3::splat(1.0 / 6.0);
    let long = Vec3::new(5.0 / 6.0, 1.0 / 3.0, 5.0 / 6.0);
    let shift = Vec3::new(0.0, 1.0, 1.0) * (16.0 / 9.0 + 2.0 * 4.0 / 9.0);
    let expected = Mat3::from_diagonal(cube + long + shift);
    let inertia = mass.inverse_inertia_local.inverse();
    for (column, (got, want)) in [
        (inertia.x_axis, expected.x_axis),
        (inertia.y_axis, expected.y_axis),
        (inertia.z_axis, expected.z_axis),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            (got - want).abs().max_element() < 1e-4,
            "column {column}: {got:?}, {want:?} expected (I_xx 1, I_yy 19/6, I_zz 11/3)"
        );
    }
}

#[test]
fn acceptance_2_a_compound_crate_tumbles_as_one() {
    let mut scene = Scene::new();
    scene.floor(20.0);
    // A dumbbell: two 1 m cubes 1.5 m apart, the second on a child — no
    // collider joins them, only the body. Dropped tilted 40° about z, it
    // lands on one end and must fall over onto both.
    let crate_body = scene.body(
        Vec3::new(0.0, 3.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        2.0,
    );
    let start = Quat::from_rotation_z(40f32.to_radians());
    if let Some(transform) = scene.world.get_mut::<Transform3D>(crate_body) {
        transform.rotation = start;
    }
    let end = scene.spawn(Transform3D::from_translation(Vec3::new(1.5, 0.0, 0.0)));
    scene
        .world
        .insert(end, Collider3D::cuboid(Vec3::splat(0.5)));
    hierarchy::set_parent(&mut scene.world, end, crate_body).expect("a part under its body");

    let mut lowest = f32::INFINITY;
    for _ in 0..(4.0 / common::DT) as usize {
        scene.step();
        for part in [crate_body, end] {
            let at = hierarchy::world_transform_3d(&scene.world, part).translation;
            lowest = lowest.min(at.y);
        }
        // Rigid: the far cube stays 1.5 m from the body, wherever it turns.
        let far = hierarchy::world_transform_3d(&scene.world, end).translation;
        let gap = (far - scene.position(crate_body)).length();
        assert!((gap - 1.5).abs() < 1e-4, "the parts drifted apart: {gap}");
    }

    let turned = scene.rotation(crate_body).angle_between(start).to_degrees();
    assert!(
        turned > 30.0,
        "it landed and stayed tilted: turned {turned}°"
    );
    for part in [crate_body, end] {
        let y = hierarchy::world_transform_3d(&scene.world, part)
            .translation
            .y;
        assert!(
            (y - 0.5).abs() < 0.03,
            "both cubes rest on the floor: one at y = {y}"
        );
    }
    // Neither end sank through: the child is solid, not carried along.
    assert!(lowest > 0.5 - 0.05, "a cube's centre went down to {lowest}");
    assert!(scene.velocity(crate_body).length() < 0.05);
}

#[test]
fn an_obliquely_turned_part_weighs_as_parrys_own_compound() {
    // A part turned about all three axes puts inertia off the diagonal; the
    // sum is checked against parry's compound of the same two boxes.
    use parry3d::math::Pose;
    use parry3d::shape::SharedShape;

    let mut scene = Scene::new();
    let body = scene.body(
        Vec3::new(-1.0, 4.0, 2.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        5.0,
    );
    let turn = Quat::from_euler(EulerRot::XYZ, 0.3, 0.7, -0.4);
    let offset = Vec3::new(2.0, 0.5, -1.0);
    let part = scene.spawn(Transform3D {
        rotation: turn,
        ..Transform3D::from_translation(offset)
    });
    let half = Vec3::new(1.0, 0.25, 0.5);
    scene.world.insert(part, Collider3D::cuboid(half));
    hierarchy::set_parent(&mut scene.world, part, body).expect("a part under its body");
    let placed = ShapeCache::default().place(
        &scene.world,
        &scene.meshes,
        SolverParams::default().margin(),
    );
    let parts: Vec<_> = placed.iter().filter(|c| c.owner == body).collect();

    let ours = mass::of(BodyMass3D::Total(5.0), &parts);

    let volume = 1.0 + 8.0 * half.x * half.y * half.z;
    let theirs = SharedShape::compound(vec![
        (Pose::IDENTITY, SharedShape::cuboid(0.5, 0.5, 0.5)),
        (
            Pose::from_parts(offset, turn),
            SharedShape::cuboid(half.x, half.y, half.z),
        ),
    ])
    .mass_properties(5.0 / volume);
    assert!((1.0 / ours.inverse_mass - theirs.mass()).abs() < 1e-4);
    assert!(
        (ours.local_centre - theirs.local_com).length() < 1e-4,
        "{:?} centre, parry's {:?}",
        ours.local_centre,
        theirs.local_com
    );
    let tensor = ours.inverse_inertia_local.inverse();
    let expected = theirs.reconstruct_inertia_matrix();
    assert!(
        expected.x_axis.y.abs() > 0.05,
        "the turn puts inertia off the diagonal: {expected:?}"
    );
    for (got, want) in [
        (tensor.x_axis, expected.x_axis),
        (tensor.y_axis, expected.y_axis),
        (tensor.z_axis, expected.z_axis),
    ] {
        assert!(
            (got - want).abs().max_element() < 1e-5 * want.abs().max_element().max(1.0),
            "{tensor:?}, parry's {expected:?}"
        );
    }
}
