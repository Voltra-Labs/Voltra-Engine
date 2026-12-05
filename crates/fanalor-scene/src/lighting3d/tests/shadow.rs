//! Which directional light casts a view's shadow.

use super::*;
use crate::Shadows3D;

fn sun(world: &mut World, shadows: Option<Shadows3D>) -> Entity {
    let e = spawn(world);
    world.insert(
        e,
        Transform3D::default().with_rotation(Quat::from_rotation_x(-1.0)),
    );
    world.insert(
        e,
        DirectionalLight3D {
            shadows,
            ..DirectionalLight3D::default()
        },
    );
    e
}

#[test]
fn the_first_sun_that_would_casts_and_a_second_is_listed_unshadowed() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    sun(&mut world, None);
    sun(&mut world, Some(Shadows3D::default()));
    let second = sun(&mut world, Some(Shadows3D::default()));
    let mut gathered = gather(&world, camera, &view());
    assert_eq!(gathered.lighting.directional.len(), 3);
    let (light, settings) = gathered.shadow.expect("one casts");
    assert_eq!(light, 1, "the first by entity that would");
    assert_eq!(settings, Shadows3D::default().settings());
    assert_eq!(gathered.unshadowed, [second]);
    assert!(gathered.lighting.shadow.is_none(), "not fitted yet");
    gathered.fit_shadow(&view(), 1024);
    let cascades = gathered.lighting.shadow.as_ref().expect("fitted");
    assert_eq!(cascades.light, 1);
    assert_eq!(cascades.cascades.len(), 3);
    assert_eq!(cascades.resolution, 1024);
    assert_eq!(
        cascades.direction,
        gathered.lighting.directional[1].direction
    );
}

#[test]
fn a_shadow_it_cannot_draw_is_said_and_the_next_sun_casts() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    let nowhere = sun(
        &mut world,
        Some(Shadows3D {
            max_distance: -1.0,
            ..Shadows3D::default()
        }),
    );
    let wild = sun(
        &mut world,
        Some(Shadows3D {
            cascades: 9,
            ..Shadows3D::default()
        }),
    );
    let gathered = gather(&world, camera, &view());
    assert_eq!(gathered.shadow.map(|(light, _)| light), Some(1));
    assert_eq!(
        gathered.shadow.map(|(_, s)| s.cascades),
        Some(4),
        "drawn kept in range"
    );
    let said: Vec<Entity> = gathered.shadow_problems.iter().map(|(e, _)| *e).collect();
    assert_eq!(said, [nowhere, wild]);
    assert!(gathered.unshadowed.is_empty());
}

#[test]
fn no_sun_casting_fits_nothing() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    sun(&mut world, None);
    let mut gathered = gather(&world, camera, &view());
    assert!(gathered.shadow.is_none());
    gathered.fit_shadow(&view(), 2048);
    assert!(gathered.lighting.shadow.is_none());
}
