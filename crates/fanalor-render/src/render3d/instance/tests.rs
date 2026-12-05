use glam::{Quat, Vec3};

use super::*;
use crate::render3d::Vertex3D;

/// What WebGL2 guarantees (`Limits::downlevel_webgl2_defaults`).
const WEBGL2_ATTRIBUTES: usize = 16;
const WEBGL2_STRIDE: u64 = 255;
/// Attributes later stages add to the same draws: the skin's joints
/// and weights (155).
const LATER: usize = 2;

#[test]
fn the_webgl2_attribute_budget_holds() {
    let limits = wgpu::Limits::downlevel_webgl2_defaults();
    assert_eq!(limits.max_vertex_attributes as usize, WEBGL2_ATTRIBUTES);
    assert_eq!(
        u64::from(limits.max_vertex_buffer_array_stride),
        WEBGL2_STRIDE
    );
    let now = Vertex3D::ATTRIBUTES.len() + Instance3D::ATTRIBUTES.len();
    assert_eq!(now, 12);
    assert_eq!(
        now + LATER,
        14,
        "the budget docs/decisions/3d-overview.md records"
    );
    assert!(now + LATER <= WEBGL2_ATTRIBUTES);
    for layout in [Vertex3D::layout(), Instance3D::layout()] {
        assert!(
            layout.array_stride <= WEBGL2_STRIDE,
            "{}",
            layout.array_stride
        );
    }
    assert_eq!(Vertex3D::layout().array_stride, 48);
    assert_eq!(Instance3D::layout().array_stride, 124);
    assert_eq!(
        Instance3D::ATTRIBUTES[7].format,
        wgpu::VertexFormat::Uint32x3,
        "the light list"
    );
    // Locations are unique across the two buffers, as one draw binds both.
    let mut locations: Vec<u32> = Vertex3D::ATTRIBUTES
        .iter()
        .chain(&Instance3D::ATTRIBUTES)
        .map(|a| a.shader_location)
        .collect();
    locations.sort_unstable();
    locations.dedup();
    assert_eq!(locations.len(), now);
    assert!(locations.iter().all(|&l| (l as usize) < WEBGL2_ATTRIBUTES));
}

#[test]
fn the_rows_rebuild_the_model_and_the_normal_stays_perpendicular() {
    let model = Affine3A::from_scale_rotation_translation(
        Vec3::new(4.0, 1.0, 1.0),
        Quat::from_rotation_z(0.6),
        Vec3::new(1.0, -2.0, 3.0),
    );
    let instance = Instance3D::new(model, [1.0; 4]).expect("invertible");
    let p = Vec3::new(0.3, -0.7, 2.0);
    let rows = instance.model.map(glam::Vec4::from);
    let moved = Vec3::new(
        rows[0].dot(p.extend(1.0)),
        rows[1].dot(p.extend(1.0)),
        rows[2].dot(p.extend(1.0)),
    );
    assert!((moved - model.transform_point3(p)).length() < 1e-5);
    // A surface along (1, 1, 0) with normal (1, −1, 0), stretched.
    let along = model.transform_vector3(Vec3::new(1.0, 1.0, 0.0));
    let n = instance.normal.map(|r| glam::Vec4::from(r).truncate());
    let normal = Vec3::new(1.0, -1.0, 0.0);
    let normal = Vec3::new(n[0].dot(normal), n[1].dot(normal), n[2].dot(normal));
    assert!(along.dot(normal).abs() < 1e-5);
}

#[test]
fn a_flat_or_tiny_model_is_drawn_and_a_line_or_a_broken_one_is_not() {
    for drawn in [
        Vec3::new(10.0, 0.0, 10.0),
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::splat(1.0e-4),
        Vec3::new(-1.0, 1.0, 1.0),
    ] {
        let model = Affine3A::from_scale(drawn);
        assert!(Instance3D::new(model, [1.0; 4]).is_ok(), "{drawn}");
    }
    // A plane flattened along Y keeps its normal along Y.
    let flat = Instance3D::new(Affine3A::from_scale(Vec3::new(10.0, 0.0, 10.0)), [1.0; 4])
        .expect("a plane");
    let n = flat.normal.map(|r| glam::Vec4::from(r).truncate());
    let up = Vec3::new(n[0].dot(Vec3::Y), n[1].dot(Vec3::Y), n[2].dot(Vec3::Y));
    assert!(up.normalize().abs_diff_eq(Vec3::Y, 1e-6), "{up}");
    for line in [Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO] {
        let model = Affine3A::from_scale(line);
        assert_eq!(
            Instance3D::new(model, [1.0; 4]),
            Err(InstanceRefused::Degenerate)
        );
    }
    let broken = Affine3A::from_translation(Vec3::splat(f32::NAN));
    assert_eq!(
        Instance3D::new(broken, [1.0; 4]),
        Err(InstanceRefused::NotFinite)
    );
    let overflowing = Affine3A::from_scale(Vec3::splat(1.0e20));
    assert_eq!(
        Instance3D::new(overflowing, [1.0; 4]),
        Err(InstanceRefused::NotFinite)
    );
}

#[test]
fn receiving_shadows_is_a_bit_beside_the_lights_kept_as_they_change() {
    let mut instance = Instance3D::new(Affine3A::IDENTITY, [1.0; 4]).expect("drawn");
    assert!(instance.receives_shadows(), "by default");
    instance.set_receives_shadows(false);
    assert!(!instance.receives_shadows());
    instance.set_lights(&LightList3D::new(0b11, &[2]));
    assert!(!instance.receives_shadows(), "kept");
    assert_eq!(instance.lights[2], 0b11);
    instance.set_receives_shadows(true);
    assert_eq!(instance.lights[2], 0b11 | Instance3D::RECEIVES_SHADOWS);
    // Above every directional light's bit.
    assert_eq!(Instance3D::RECEIVES_SHADOWS.trailing_zeros(), 8);
}

#[test]
fn a_mirrored_model_keeps_its_normals_pointing_out() {
    let model = Affine3A::from_scale(Vec3::new(-2.0, 1.0, 1.0));
    assert_eq!(Instance3D::winding(&model), Winding::Clockwise);
    assert_eq!(
        Instance3D::winding(&Affine3A::from_scale(Vec3::splat(2.0))),
        Winding::CounterClockwise
    );
    let instance = Instance3D::new(model, [1.0; 4]).expect("invertible");
    // The +X face is now at −X; its normal must point to −X.
    let n = instance.normal.map(|r| glam::Vec4::from(r).truncate());
    let out = Vec3::new(n[0].dot(Vec3::X), n[1].dot(Vec3::X), n[2].dot(Vec3::X));
    assert!(out.x < 0.0, "{out}");
}
