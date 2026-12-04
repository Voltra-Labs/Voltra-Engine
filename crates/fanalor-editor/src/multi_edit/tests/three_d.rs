//! 3D components across a selection: lights and transforms show what
//! differs and take only what was edited, as 2D ones do.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::format::ComponentRegistry;
use fanalor_scene::{PointLight3D, SceneId, SpotLight3D, Transform3D};

use super::begin;

fn lamp(world: &mut World, range: f32, at: Vec3) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Transform3D::from_translation(at));
    world.insert(
        entity,
        PointLight3D {
            range,
            ..PointLight3D::default()
        },
    );
    entity
}

#[test]
fn lights_of_three_ranges_show_the_range_mixed_and_take_one_energy() {
    let registry = ComponentRegistry::with_defaults();
    let mut world = World::new();
    let lamps: Vec<Entity> = [2.0, 4.0, 8.0]
        .into_iter()
        .zip([Vec3::ZERO, Vec3::X, Vec3::Y])
        .map(|(range, at)| lamp(&mut world, range, at))
        .collect();
    let edit = begin(&world, &registry, &lamps);
    assert!(edit.is_mixed(PointLight3D::NAME, &[Step::Field("range")]));
    assert!(!edit.is_mixed(PointLight3D::NAME, &[Step::Field("energy")]));
    assert!(edit.is_mixed(
        Transform3D::NAME,
        &[Step::Field("translation"), Step::Index(0)]
    ));
    assert!(!edit.is_mixed(
        Transform3D::NAME,
        &[Step::Field("translation"), Step::Index(2)]
    ));

    world
        .get_mut::<PointLight3D>(lamps[2])
        .expect("a light")
        .energy = 3.5;
    edit.finish(&mut world, &registry);

    for (&entity, range) in lamps.iter().zip([2.0, 4.0, 8.0]) {
        let light = world.get::<PointLight3D>(entity).expect("a light");
        assert_eq!(light.energy, 3.5, "the energy edited goes to all");
        assert_eq!(light.range, range, "each keeps its own range");
    }
}

#[test]
fn a_spot_cone_edited_on_the_primary_moves_only_that_angle() {
    let registry = ComponentRegistry::with_defaults();
    let mut world = World::new();
    let spots: Vec<Entity> = [20.0, 35.0]
        .into_iter()
        .map(|inner| {
            let entity = world.spawn();
            world.insert(entity, SceneId::new());
            world.insert(entity, Transform3D::default());
            world.insert(
                entity,
                SpotLight3D {
                    inner_angle: inner,
                    ..SpotLight3D::default()
                },
            );
            entity
        })
        .collect();
    let edit = begin(&world, &registry, &spots);
    assert!(edit.is_mixed(SpotLight3D::NAME, &[Step::Field("inner_angle")]));
    world
        .get_mut::<SpotLight3D>(spots[1])
        .expect("a spot")
        .outer_angle = 60.0;
    edit.finish(&mut world, &registry);
    let first = world.get::<SpotLight3D>(spots[0]).expect("a spot");
    assert_eq!((first.inner_angle, first.outer_angle), (20.0, 60.0));
}
