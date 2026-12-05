//! What F frames in the 3D view: the selection's 3D entities and what is
//! under them, as one sphere — or, with none selected, every 3D entity.
//!
//! Unity frames the selection's renderer bounds with their children, Godot
//! its `AABB`s; both fall back to the whole scene. A mesh's box is the
//! mesh store's bounds of what is drawn ([`UiFrame::mesh_bounds`](fanalor_core::UiFrame::mesh_bounds));
//! one the store has not read — a model's primitive not loaded (yet, or
//! at all), or any mesh before the first 3D frame — falls back to its
//! stand-in's: the built-in's shape, or the 1 m cube a file is drawn as. An entity with no
//! mesh is a point, which the camera frames as a small sphere.

use fanalor_assets::{BuiltinMesh, MeshPath};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Aabb3;
use fanalor_scene::{hierarchy, MeshInstance3D, Transform3D};

/// What F frames in a world with no 3D entity: the origin, 5 m round —
/// where a first entity will be made.
pub const NOTHING_TO_FRAME: (Vec3, f32) = (Vec3::ZERO, 5.0);

/// What reads a mesh's bounds about its origin, `None` for one not read:
/// the frame's store, through [`UiFrame::mesh_bounds`](fanalor_core::UiFrame::mesh_bounds).
pub type MeshBounds<'a> = &'a dyn Fn(&MeshPath) -> Option<Aabb3>;

/// The sphere round `selected`'s 3D entities and their descendants —
/// every 3D entity of `world` when `selected` holds none — as a centre and
/// a radius, each mesh's box read through `bounds`; `None` when there is
/// no 3D entity to frame.
pub fn framed(
    world: &World,
    selected: impl IntoIterator<Item = Entity>,
    bounds: MeshBounds<'_>,
) -> Option<(Vec3, f32)> {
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
        let local = local_box(world.get::<MeshInstance3D>(entity), bounds);
        let placed = local.transformed(&hierarchy::world_matrix_3d(world, entity));
        placed.is_finite().then_some(placed)
    });
    let corners = boxes.flat_map(|b| [b.min, b.max]);
    let all = Aabb3::from_points(corners)?;
    Some((all.center(), all.half_extents().length()))
}

/// The box a mesh instance's mesh fills about its origin: what `bounds`
/// reads for it, else its [`stand_in`]'s; a point for no mesh.
pub fn local_box(mesh: Option<&MeshInstance3D>, bounds: MeshBounds<'_>) -> Aabb3 {
    let Some(mesh) = mesh else {
        return Aabb3::new(Vec3::ZERO, Vec3::ZERO);
    };
    bounds(&mesh.mesh)
        .filter(Aabb3::is_finite)
        .unwrap_or_else(|| stand_in(&mesh.mesh))
}

/// The box of a mesh whose bounds were not read: a built-in's shape, and
/// the 1 m cube a mesh file not read is drawn as.
pub fn stand_in(mesh: &MeshPath) -> Aabb3 {
    let half = match mesh {
        MeshPath::Builtin(BuiltinMesh::Plane) => Vec3::new(0.5, 0.0, 0.5),
        MeshPath::Builtin(BuiltinMesh::Capsule) => Vec3::new(0.5, 1.0, 0.5),
        MeshPath::Builtin(_) | MeshPath::File(_) => Vec3::splat(0.5),
    };
    Aabb3::new(-half, half)
}

/// Reads no bounds: every mesh is its stand-in's box.
#[cfg(test)]
pub fn no_bounds(_: &MeshPath) -> Option<Aabb3> {
    None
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
        let (center, radius) = framed(&world, [a, b], &no_bounds).expect("framed");
        // From x −2.5 to 3, y and z ±1.
        assert!((center - Vec3::new(0.25, 0.0, 0.0)).length() < 1.0e-5);
        let half = Vec3::new(2.75, 1.0, 1.0);
        assert!((radius - half.length()).abs() < 1.0e-5);
        let (alone, r) = framed(&world, [a], &no_bounds).expect("framed");
        assert_eq!(alone, Vec3::new(-2.0, 0.0, 0.0));
        assert!((r - Vec3::splat(0.5).length()).abs() < 1.0e-5);
    }

    #[test]
    fn nothing_selected_frames_every_3d_entity_and_an_empty_scene_nothing() {
        let mut world = World::new();
        assert_eq!(framed(&world, [], &no_bounds), None);
        let point = spawn(&mut world, Vec3::new(0.0, 4.0, 0.0), 1.0, None);
        spawn(&mut world, Vec3::ZERO, 1.0, Some(BuiltinMesh::Plane));
        let (center, _) = framed(&world, [], &no_bounds).expect("framed");
        assert!((center - Vec3::new(0.0, 2.0, 0.0)).length() < 1.0e-5);
        let (at, radius) = framed(&world, [point], &no_bounds).expect("a point");
        assert_eq!((at, radius), (Vec3::new(0.0, 4.0, 0.0), 0.0));
        // A despawned selection falls back to the scene.
        world.despawn(point);
        assert!(framed(&world, [point], &no_bounds).is_some());
    }

    #[test]
    fn a_mesh_s_read_bounds_win_over_its_stand_in() {
        let mut world = World::new();
        let file =
            MeshPath::File(fanalor_assets::AssetPath::new("models/tall.glb").expect("a path"));
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Transform3D::from_translation(Vec3::ZERO));
        world.insert(
            e,
            MeshInstance3D {
                mesh: file.clone(),
                ..MeshInstance3D::default()
            },
        );
        // Not read: the 1 m cube it is drawn as.
        let (_, cube) = framed(&world, [e], &no_bounds).expect("framed");
        assert!((cube - Vec3::splat(0.5).length()).abs() < 1.0e-5);
        // Read: a 4 m tall mesh standing on its origin.
        let tall = |path: &MeshPath| {
            (path == &file)
                .then(|| Aabb3::new(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 4.0, 0.5)))
        };
        let (center, radius) = framed(&world, [e], &tall).expect("framed");
        assert!((center - Vec3::new(0.0, 2.0, 0.0)).length() < 1.0e-5);
        assert!((radius - Vec3::new(0.5, 2.0, 0.5).length()).abs() < 1.0e-5);
        // A broken read falls back too.
        let broken = |_: &MeshPath| Some(Aabb3::new(Vec3::NAN, Vec3::NAN));
        let (_, fallback) = framed(&world, [e], &broken).expect("framed");
        assert!((fallback - cube).abs() < 1.0e-5);
    }
}
