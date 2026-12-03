//! What casts into each shadow cascade.

use fanalor_assets::{AssetPath, BuiltinMesh, Materials, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{ShadowCascades3D, ShadowSettings3D, View3D};

use super::DrawList3D;
use crate::{MeshInstance3D, SceneId, Transform3D};

/// 3 m up, looking 60° down along −Z.
fn view() -> View3D {
    View3D::perspective(
        Affine3A::from_rotation_translation(
            Quat::from_rotation_x(-60f32.to_radians()),
            Vec3::new(0.0, 3.0, 0.0),
        ),
        60f32.to_radians(),
        1.0,
        0.1,
        None,
    )
}

/// A sun low behind the camera, three cascades over 100 m.
fn shadow(view: &View3D) -> ShadowCascades3D {
    let direction = Vec3::new(0.0, -1.0, -1.0).normalize();
    ShadowCascades3D::fit(view, 0, direction, &ShadowSettings3D::default(), 1024).expect("fits")
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

fn spawn(world: &mut World, at: Vec3, edit: impl FnOnce(&mut MeshInstance3D)) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    let mut instance = MeshInstance3D::new(BuiltinMesh::Cube);
    edit(&mut instance);
    world.insert(e, instance);
    e
}

/// Where each cascade's casters are, by their x.
fn caster_xs(list: &DrawList3D, cascade: usize) -> Vec<f32> {
    let mut xs: Vec<f32> = list.caster_draws
        [list.cascade_draws[cascade].start as usize..list.cascade_draws[cascade].end as usize]
        .iter()
        .flat_map(|d| d.instances.start..d.instances.end)
        .map(|i| list.casters[i as usize].model[0][3])
        .collect();
    xs.sort_by(f32::total_cmp);
    xs
}

#[test]
fn casters_in_view_and_behind_it_cast_and_those_told_not_to_or_aside_do_not() {
    let mut world = World::new();
    let mut meshes = Meshes::new();
    // In view, on the ground ahead.
    spawn(&mut world, Vec3::new(0.0, 0.5, -3.0), |_| {});
    // Behind and above the camera: out of view, its shadow in it.
    let behind = spawn(&mut world, Vec3::new(1.0, 4.5, 4.0), |_| {});
    // Told not to.
    spawn(&mut world, Vec3::new(2.0, 0.5, -3.0), |m| {
        m.cast_shadows = false
    });
    // Far aside: in no cascade.
    spawn(&mut world, Vec3::new(500.0, 0.5, -3.0), |_| {});
    let view = view();
    let shadow = shadow(&view);
    let mut list = DrawList3D::from_world(&world, &view, &mut meshes, None, None);
    list.cast_shadows(Some(&shadow));
    let behind_box =
        fanalor_render::render3d::Aabb3::new(Vec3::new(0.5, 4.0, 3.5), Vec3::new(1.5, 5.0, 4.5));
    assert!(!view.frustum().intersects(&behind_box), "out of view");
    assert!(
        !list.instances.iter().any(|i| i.model[0][3] == 1.0),
        "not drawn"
    );
    assert_eq!(
        caster_xs(&list, 0),
        [0.0, 1.0],
        "{behind:?} casts from behind"
    );
    for cascade in 0..3 {
        let xs = caster_xs(&list, cascade);
        assert!(
            !xs.contains(&2.0) && !xs.contains(&500.0),
            "{cascade}: {xs:?}"
        );
    }
    assert!(list.cascade_draws[3].is_empty(), "no fourth cascade");
    // One draw a cascade: one mesh, one material.
    assert_eq!(list.cascade_draws[0].len(), 1);
    // Without a shadow, none; a rebuild starts empty too.
    list.cast_shadows(None);
    assert!(list.casters.is_empty() && list.caster_draws.is_empty());
    list.cast_shadows(Some(&shadow));
    list.rebuild(&world, &view, &mut meshes, None, None);
    assert!(list.casters.is_empty());
}

#[test]
fn a_blended_surface_casts_nothing_a_masked_one_casts_and_a_receiver_is_marked() {
    let root = fanalor_testkit::scratch_root();
    std::fs::create_dir_all(root.join("m")).expect("folders");
    std::fs::write(
        root.join("m/leaf.material.ron"),
        "(version: 1, domain: Surface, standard: (alpha: Mask(0.5)))",
    )
    .expect("written");
    std::fs::write(
        root.join("m/glass.material.ron"),
        "(version: 1, domain: Surface, standard: (alpha: Blend))",
    )
    .expect("written");
    let mut materials = Materials::new(root.path());
    for name in ["leaf", "glass"] {
        materials.load(&path(&format!("m/{name}.material.ron")));
    }
    let mut world = World::new();
    let mut meshes = Meshes::new();
    spawn(&mut world, Vec3::new(0.0, 0.5, -3.0), |m| {
        m.material = Some(path("m/leaf.material.ron"));
    });
    spawn(&mut world, Vec3::new(1.0, 0.5, -3.0), |m| {
        m.material = Some(path("m/glass.material.ron"));
    });
    spawn(&mut world, Vec3::new(-1.0, 0.5, -3.0), |m| {
        m.receive_shadows = false
    });
    let view = view();
    let mut list = DrawList3D::from_world(&world, &view, &mut meshes, Some(&materials), None);
    list.cast_shadows(Some(&shadow(&view)));
    assert_eq!(caster_xs(&list, 0), [-1.0, 0.0], "the glass casts nothing");
    assert_eq!(list.cascade_draws[0].len(), 2, "the default and the leaf");
    let receives: Vec<(f32, bool)> = list
        .instances
        .iter()
        .map(|i| (i.model[0][3], i.receives_shadows()))
        .collect();
    assert!(receives.contains(&(-1.0, false)), "{receives:?}");
    assert!(receives.contains(&(0.0, true)));
    assert!(
        receives.contains(&(1.0, true)),
        "a blended one still receives"
    );
}
