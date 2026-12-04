//! Trees glTF composes in ways TRS alone does not show: a node given as a
//! matrix, a mirrored one, a rotated child under a parent scaled unevenly
//! (a shear no single TRS holds, but the chain of them does).

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AssetPath, ModelImport};
use fanalor_render::glam::{Mat4, Quat, Vec3};
use fanalor_testkit::gltf::GltfBuilder;

use super::{largest_difference, part, registry};
use crate::hierarchy::world_matrix_3d;
use crate::prefab::{self, Prefab};
use crate::Transform3D;

/// The world matrix of each path of `gltf`'s tree once spawned, beside
/// what glTF composes it to.
fn spawned_against(gltf: &str, want: &[(&str, Mat4)]) {
    let outline =
        fanalor_assets::fanalor_gltf::outline(gltf.as_bytes(), &Limits::DEFAULT).expect("outlined");
    let model = AssetPath::new("models/m.gltf").expect("valid");
    let file = super::super::scene_file(&model, &outline, &ModelImport::default(), &registry())
        .expect("a scene file");
    let mut world = fanalor_ecs::World::new();
    prefab::spawn(
        &mut world,
        &registry(),
        &Prefab::new(file).expect("current").with_source(model),
        Transform3D::default(),
    )
    .expect("spawns");
    for (path, want) in want {
        let got = Mat4::from(world_matrix_3d(&world, part(&world, path)));
        let error = largest_difference(got, *want);
        assert!(error < 1e-5, "{path}: off by {error}\n{got}\n{want}");
    }
}

fn matrix_json(m: Mat4) -> String {
    let cols: Vec<String> = m.to_cols_array().iter().map(f32::to_string).collect();
    cols.join(",")
}

#[test]
fn a_matrix_node_and_a_mirrored_one_compose_as_given() {
    let turned = Mat4::from_scale_rotation_translation(
        Vec3::new(2.0, 1.0, 0.5),
        Quat::from_rotation_y(0.7),
        Vec3::new(1.0, 2.0, 3.0),
    );
    let mirrored = Mat4::from_scale_rotation_translation(
        Vec3::new(-1.0, 1.0, 1.0),
        Quat::from_rotation_z(0.4),
        Vec3::new(0.0, -1.0, 0.0),
    );
    let mut builder = GltfBuilder::new();
    builder.add_node_json(format!(
        r#"{{"name":"Mirror","matrix":[{}]}}"#,
        matrix_json(mirrored)
    ));
    builder.add_node_json(format!(
        r#"{{"name":"Turned","matrix":[{}],"children":[0]}}"#,
        matrix_json(turned)
    ));
    spawned_against(
        &builder.to_gltf(),
        &[("Turned", turned), ("Turned/Mirror", turned * mirrored)],
    );
}

#[test]
fn a_rotated_child_of_an_unevenly_scaled_parent_shears_as_gltf_does() {
    let parent = Mat4::from_scale(Vec3::new(3.0, 1.0, 1.0));
    let child = Mat4::from_rotation_translation(Quat::from_rotation_z(0.6), Vec3::X);
    let mut builder = GltfBuilder::new();
    builder.add_node_json(
        r#"{"name":"Child","rotation":[0,0,0.29552022,0.9553365],"translation":[1,0,0]}"#,
    );
    builder.add_node_json(r#"{"name":"Parent","scale":[3,1,1],"children":[0]}"#);
    spawned_against(
        &builder.to_gltf(),
        &[("Parent", parent), ("Parent/Child", parent * child)],
    );
}
