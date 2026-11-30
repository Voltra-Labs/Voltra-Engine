//! Which lights each instance is given: the eight that matter most.

use super::*;

#[test]
fn nine_lights_on_one_mesh_keep_the_eight_brightest() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    // Nine about a box at the origin, 2 m off, energies 1 to 9.
    let lamps: Vec<Entity> = (0..9)
        .map(|i| {
            let angle = i as f32 / 9.0 * std::f32::consts::TAU;
            lamp(
                &mut world,
                Vec3::new(angle.cos(), angle.sin(), 0.0) * 2.5,
                PointLight3D {
                    energy: 1.0 + i as f32,
                    range: 10.0,
                    ..PointLight3D::default()
                },
            )
        })
        .collect();
    let lit = gather(&world, camera, &view());
    let picked = pick(
        &lit.punctual,
        &lit.directional_layers,
        &unit_box(Vec3::ZERO),
        crate::light::default_light_layers(),
    );
    assert_eq!(picked.reached, 9);
    let chosen: Vec<u32> = picked
        .list
        .punctual()
        .map(|i| lit.punctual[usize::from(i)].entity)
        .collect();
    assert_eq!(chosen.len(), 8);
    assert!(!chosen.contains(&lamps[0].index()), "the dimmest dropped");
    // Brightest first.
    assert_eq!(chosen[0], lamps[8].index());
}

#[test]
fn the_choice_holds_as_the_camera_moves_and_ties_go_to_the_lower_entity() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    // Ten equal lights 3 m out along the axes, two to a place: all ten
    // estimated alike, a tie for the eighth place.
    let places = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y];
    let lamps: Vec<Entity> = (0..10)
        .map(|i| {
            lamp(
                &mut world,
                places[i % places.len()] * 3.0,
                PointLight3D {
                    range: 10.0,
                    ..PointLight3D::default()
                },
            )
        })
        .collect();
    let bounds = unit_box(Vec3::ZERO);
    let chosen_from = |eye: Vec3| {
        let view = View3D::perspective(
            Transform3D::from_translation(eye)
                .looking_at(Vec3::ZERO, Vec3::Y)
                .matrix(),
            1.2,
            1.0,
            0.1,
            None,
        );
        let lit = gather(&world, camera, &view);
        let picked = pick(&lit.punctual, &lit.directional_layers, &bounds, 1);
        let mut chosen: Vec<u32> = picked
            .list
            .punctual()
            .map(|i| lit.punctual[usize::from(i)].entity)
            .collect();
        chosen.sort_unstable();
        chosen
    };
    let first = chosen_from(Vec3::new(0.0, 2.0, 12.0));
    // The eight lowest entities win the tie.
    let lowest: Vec<u32> = lamps[..8].iter().map(|e| e.index()).collect();
    assert_eq!(first, lowest);
    for eye in [
        Vec3::new(5.0, 1.0, 8.0),
        Vec3::new(-7.0, 3.0, 2.0),
        Vec3::new(0.5, 9.0, 0.5),
    ] {
        assert_eq!(chosen_from(eye), first, "from {eye}");
    }
}

#[test]
fn layers_exclude_and_reach_and_cones_bound_the_choice() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    let sun = spawn(&mut world);
    world.insert(
        sun,
        DirectionalLight3D {
            layers: 0b10,
            ..DirectionalLight3D::default()
        },
    );
    let every = spawn(&mut world);
    world.insert(every, DirectionalLight3D::default());
    lamp(
        &mut world,
        Vec3::new(1.5, 0.0, 0.0),
        PointLight3D {
            layers: 0b10,
            ..PointLight3D::default()
        },
    );
    // Out of reach of the box: 6 m off, range 5.
    lamp(
        &mut world,
        Vec3::new(-6.6, 0.0, 0.0),
        PointLight3D::default(),
    );
    // A spot above, pointing away (up): its cone misses the box.
    let away = spawn(&mut world);
    world.insert(
        away,
        Transform3D::from_translation(Vec3::new(0.0, 2.0, 0.0))
            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
    );
    world.insert(away, SpotLight3D::default());
    // One pointing down at it.
    let down = spawn(&mut world);
    world.insert(
        down,
        Transform3D::from_translation(Vec3::new(0.0, 2.0, 0.0))
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    );
    world.insert(down, SpotLight3D::default());
    let lit = gather(&world, camera, &view());
    let bounds = unit_box(Vec3::ZERO);
    let first = pick(&lit.punctual, &lit.directional_layers, &bounds, 0b01);
    assert_eq!(first.list.directional(), 0b10, "the second sun alone");
    let chosen: Vec<u32> = first
        .list
        .punctual()
        .map(|i| lit.punctual[usize::from(i)].entity)
        .collect();
    assert_eq!(chosen, [down.index()]);
    let second = pick(&lit.punctual, &lit.directional_layers, &bounds, 0b10);
    assert_eq!(second.list.directional(), 0b11);
    assert_eq!(
        second.list.punctual().count(),
        2,
        "the layer-2 lamp and the spot"
    );
    let none = pick(&lit.punctual, &lit.directional_layers, &bounds, 0);
    assert_eq!(none.list.directional(), 0);
    assert_eq!(none.list.punctual().count(), 0);
}
