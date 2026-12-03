//! Which environment a camera sees by.

use super::*;

#[test]
fn a_camera_s_own_environment_wins_over_the_world_s() {
    let mut world = World::new();
    let camera = spawn(&mut world);
    world.insert(camera, Camera3D::default());
    let other = spawn(&mut world);
    world.insert(other, Camera3D::default());
    world.insert(other, Environment3D::with_ambient([9.0; 3]));
    let a = spawn(&mut world);
    world.insert(
        a,
        Environment3D {
            ambient_energy: 2.0,
            fog: Some(Fog3D::default()),
            background: crate::Background3D::DAYLIGHT,
            ..Environment3D::with_ambient([0.3; 3])
        },
    );
    let b = spawn(&mut world);
    world.insert(b, Environment3D::with_ambient([0.6; 3]));
    let shared = gather(&world, camera, &view());
    assert_eq!(
        shared.lighting.ambient, [0.6; 3],
        "the world's, lowest index, times 2"
    );
    assert!(shared.lighting.fog.is_some() && shared.lighting.sky.is_some());
    assert_eq!(
        (shared.environment, shared.unused_environments),
        (Some(a), 1),
        "another camera's is not the world's"
    );
    world.insert(camera, Environment3D::with_ambient([0.0; 3]));
    let own = gather(&world, camera, &view());
    assert_eq!(own.lighting.ambient, [0.0; 3]);
    assert!(own.lighting.fog.is_none() && own.lighting.sky.is_none());
    assert_eq!(
        (own.environment, own.unused_environments),
        (Some(camera), 0)
    );
}
