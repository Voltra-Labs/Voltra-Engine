use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{Aabb3, View3D, MAX_DIRECTIONAL, MAX_PUNCTUAL};

use super::*;
use crate::{
    DirectionalLight3D, Environment3D, Fog3D, PointLight3D, SceneId, SpotLight3D, Transform3D,
};

mod environment;
mod gather;
mod pick;
mod shadow;

fn spawn(world: &mut World) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    e
}

/// From 10 m back on +Z, looking down −Z at the origin.
fn view() -> View3D {
    View3D::perspective(
        Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0)),
        1.0,
        1.0,
        0.1,
        None,
    )
}

fn lamp(world: &mut World, at: Vec3, light: PointLight3D) -> Entity {
    let e = spawn(world);
    world.insert(e, Transform3D::from_translation(at));
    world.insert(e, light);
    e
}

fn unit_box(at: Vec3) -> Aabb3 {
    Aabb3::new(at - Vec3::splat(0.5), at + Vec3::splat(0.5))
}
