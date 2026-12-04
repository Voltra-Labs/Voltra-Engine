//! What F frames in the 3D view: the selection's 3D entities and what is
//! under them, as one sphere — or, with none selected, every 3D entity.
//!
//! Unity frames the selection's renderer bounds with their children, Godot
//! its `AABB`s; both fall back to the whole scene. A mesh's box is its
//! built-in shape's; a mesh file's is a 1 m cube until the editor reads
//! mesh files' bounds (stage 143's models), and an entity with no mesh is
//! a point, which the camera frames as a small sphere.

use fanalor_assets::{BuiltinMesh, MeshPath};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Aabb3;
use fanalor_scene::{hierarchy, MeshInstance3D, Transform3D};

/// What F frames in a world with no 3D entity: the origin, 5 m round —
/// where a first entity will be made.
pub const NOTHING_TO_FRAME: (Vec3, f32) = (Vec3::ZERO, 5.0);

/// The sphere round `selected`'s 3D entities and their descendants —
/// every 3D entity of `world` when `selected` holds none — as a centre and
/// a radius; `None` when there is no 3D entity to frame.
pub fn framed(world: &World, selected: impl IntoIterator<Item = Entity>) -> Option<(Vec3, f32)> {
    let mut chosen: Vec<Entity> = Vec::new();
    for entity in selected {
        if !world.is_alive(entity) {
            continue;
        }
        chosen.push(entity);
        chosen.extend(hierarchy::descendants(world, entity));
    }
    chosen.retain(|&e| world.get::<Transform3D>(e).is_some());
    if chosen.is_empty() {
        chosen = world.query::<Transform3D>().map(|(e, _)| e).collect();
    }
    let boxes = chosen.iter().filter_map(|&entity| {
        let local = local_box(world.get::<MeshInstance3D>(entity));
        let placed = local.transformed(&hierarchy::world_matrix_3d(world, entity));
        placed.is_finite().then_some(placed)
    });
    let corners = boxes.flat_map(|b| [b.min, b.max]);
    let all = Aabb3::from_points(corners)?;
    Some((all.center(), all.half_extents().length()))
}

/// The box a mesh instance's mesh fills about its origin; a point for no
/// mesh.
pub fn local_box(mesh: Option<&MeshInstance3D>) -> Aabb3 {
    let half = match mesh.map(|m| &m.mesh) {
        None => return Aabb3::new(Vec3::ZERO, Vec3::ZERO),
        Some(MeshPath::Builtin(BuiltinMesh::Plane)) => Vec3::new(0.5, 0.0, 0.5),
        Some(MeshPath::Builtin(BuiltinMesh::Capsule)) => Vec3::new(0.5, 1.0, 0.5),
        Some(MeshPath::Builtin(_) | MeshPath::File(_)) => Vec3::splat(0.5),
    };
    Aabb3::new(-half, half)
}

#[cfg(test)]
mod tests {
    use fanalor_scene::SceneId;

    use super::*;

    fn spawn(world: &mut World, at: Vec3, scale: f32, mesh: Option<BuiltinMesh>) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(
            e,
            Transform3D::from_translation(at).with_scale(Vec3::splat(scale)),
        );
        if let Some(mesh) = mesh {
            world.insert(
                e,
                MeshInstance3D {
                    mesh: MeshPath::Builtin(mesh),
                    ..MeshInstance3D::default()
                },
            );
        }
        e
    }

    #[test]
    fn the_selection_s_boxes_make_one_sphere() {
        let mut world = World::new();
        let a = spawn(
            &mut world,
            Vec3::new(-2.0, 0.0, 0.0),
            1.0,
            Some(BuiltinMesh::Cube),
        );
        let b = spawn(
            &mut world,
            Vec3::new(2.0, 0.0, 0.0),
            2.0,
            Some(BuiltinMesh::Cube),
        );
        let (center, radius) = framed(&world, [a, b]).expect("framed");
        // From x −2.5 to 3, y and z ±1.
        assert!((center - Vec3::new(0.25, 0.0, 0.0)).length() < 1.0e-5);
        let half = Vec3::new(2.75, 1.0, 1.0);
        assert!((radius - half.length()).abs() < 1.0e-5);
        let (alone, r) = framed(&world, [a]).expect("framed");
        assert_eq!(alone, Vec3::new(-2.0, 0.0, 0.0));
        assert!((r - Vec3::splat(0.5).length()).abs() < 1.0e-5);
    }

    #[test]
    fn nothing_selected_frames_every_3d_entity_and_an_empty_scene_nothing() {
        let mut world = World::new();
        assert_eq!(framed(&world, []), None);
        let point = spawn(&mut world, Vec3::new(0.0, 4.0, 0.0), 1.0, None);
        spawn(&mut world, Vec3::ZERO, 1.0, Some(BuiltinMesh::Plane));
        let (center, _) = framed(&world, []).expect("framed");
        assert!((center - Vec3::new(0.0, 2.0, 0.0)).length() < 1.0e-5);
        let (at, radius) = framed(&world, [point]).expect("a point");
        assert_eq!((at, radius), (Vec3::new(0.0, 4.0, 0.0), 0.0));
        // A despawned selection falls back to the scene.
        world.despawn(point);
        assert!(framed(&world, [point]).is_some());
    }
}
