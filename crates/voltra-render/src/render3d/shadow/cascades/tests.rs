use glam::{Affine3A, Quat};

use super::*;
use crate::render3d::bounds::Aabb3;

fn camera(at: Vec3, turn: Quat) -> View3D {
    View3D::perspective(
        Affine3A::from_rotation_translation(turn, at),
        60f32.to_radians(),
        16.0 / 9.0,
        0.1,
        None,
    )
}

fn sun() -> Vec3 {
    Vec3::new(-0.3, -1.0, -0.5).normalize()
}

fn fit(view: &View3D) -> ShadowCascades3D {
    ShadowCascades3D::fit(view, 0, sun(), &ShadowSettings3D::default(), 2048).expect("fits")
}

/// The corners of the view between depths `from` and `to`, in the world.
fn slice_corners(view: &View3D, from: f32, to: f32) -> Vec<Vec3> {
    let unproject = view.projection.inverse();
    let to_world = view.view.inverse();
    let mut out = Vec::new();
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let a = unproject.project_point3(Vec3::new(x, y, 1.0));
        let b = unproject.project_point3(Vec3::new(x, y, 0.5));
        for depth in [from, to] {
            let p = a + (b - a) * ((depth + a.z) / (a.z - b.z));
            out.push(to_world.transform_point3(p));
        }
    }
    out
}

#[test]
fn each_slice_of_the_view_lands_inside_its_cascade() {
    let view = camera(Vec3::new(4.0, 2.0, 7.0), Quat::from_rotation_y(0.7));
    let shadow = fit(&view);
    assert_eq!(shadow.cascades.len(), 3);
    assert_eq!(shadow.end, 100.0);
    let mut from = 0.1;
    for cascade in &shadow.cascades {
        for corner in slice_corners(&view, from, cascade.split) {
            let at = cascade.map_coordinate(corner);
            assert!(
                at.cmpge(Vec3::ZERO).all() && at.cmple(Vec3::ONE).all(),
                "{at} of a slice ending {}",
                cascade.split
            );
        }
        from = cascade.split;
    }
    // Nearer cascades are finer.
    let texels: Vec<f32> = shadow.cascades.iter().map(|c| c.texel).collect();
    assert!(texels.windows(2).all(|w| w[0] < w[1]), "{texels:?}");
}

#[test]
fn turning_the_camera_keeps_each_cascade_s_size() {
    let a = fit(&camera(Vec3::ZERO, Quat::IDENTITY));
    let b = fit(&camera(
        Vec3::new(30.0, 1.0, -9.0),
        Quat::from_rotation_y(2.1),
    ));
    for (a, b) in a.cascades.iter().zip(&b.cascades) {
        assert_eq!(a.texel, b.texel, "the radius is the projection's alone");
        assert!((a.max - a.min).abs_diff_eq(b.max - b.min, a.texel * 1e-2));
    }
}

#[test]
fn a_quarter_texel_s_move_keeps_the_cascade_or_steps_it_a_whole_texel() {
    let base = fit(&camera(
        Vec3::new(0.37, 1.5, 0.81),
        Quat::from_rotation_y(0.3),
    ));
    let texel = base.cascades[0].texel;
    let (mut same, mut stepped) = (0, 0);
    for i in 0..40 {
        let at = Vec3::new(0.37, 1.5, 0.81) + Vec3::X * texel * 0.25 * i as f32;
        let view = camera(at, Quat::from_rotation_y(0.3));
        let moved = fit(&view);
        let next = camera(at + Vec3::X * texel * 0.25, Quat::from_rotation_y(0.3));
        let next = fit(&next);
        let (a, b) = (&moved.cascades[0], &next.cascades[0]);
        if a.view_proj == b.view_proj {
            same += 1;
        } else {
            stepped += 1;
            let steps = (b.min - a.min) / texel;
            let whole = steps.round();
            assert!((steps - whole).abs().max_element() < 1e-2, "{steps}");
            assert!(whole.abs().max_element() <= 1.0, "{steps}");
        }
    }
    assert!(same > stepped, "{same} kept, {stepped} stepped");
}

#[test]
fn nothing_is_fitted_without_a_direction_or_a_distance() {
    let view = camera(Vec3::ZERO, Quat::IDENTITY);
    let settings = ShadowSettings3D::default();
    assert!(ShadowCascades3D::fit(&view, 0, Vec3::ZERO, &settings, 2048).is_none());
    assert!(ShadowCascades3D::fit(&view, 0, Vec3::splat(f32::NAN), &settings, 2048).is_none());
    let nowhere = ShadowSettings3D {
        max_distance: 0.0,
        ..settings
    };
    assert!(ShadowCascades3D::fit(&view, 0, sun(), &nowhere, 2048).is_none());
    // A view ending before shadows would: they end with it.
    let short = View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, Some(20.0));
    let shadow = ShadowCascades3D::fit(&short, 2, sun(), &settings, 8).expect("fits");
    assert!((shadow.end - 20.0).abs() < 1e-3, "{}", shadow.end);
    assert_eq!(shadow.resolution, MIN_SHADOW_RESOLUTION);
    assert_eq!(shadow.light, 2);
    // Straight down: another up, still a fit.
    assert!(ShadowCascades3D::fit(&view, 0, Vec3::NEG_Y, &settings, 2048).is_some());
}

#[test]
fn an_orthographic_view_is_fitted_from_its_near_plane() {
    let view = View3D::orthographic(
        Affine3A::from_translation(Vec3::new(0.0, 10.0, 0.0)),
        5.0,
        1.0,
        0.0,
        40.0,
    );
    let settings = ShadowSettings3D {
        cascades: 2,
        ..ShadowSettings3D::default()
    };
    let shadow = ShadowCascades3D::fit(&view, 0, sun(), &settings, 1024).expect("fits");
    assert_eq!(shadow.cascades.len(), 2);
    assert!((shadow.end - 40.0).abs() < 1e-3);
    for corner in slice_corners(&view, 0.0, shadow.cascades[0].split) {
        let at = shadow.cascades[0].map_coordinate(corner);
        assert!(
            at.cmpge(Vec3::ZERO).all() && at.cmple(Vec3::ONE).all(),
            "{at}"
        );
    }
}

#[test]
fn a_caster_behind_the_camera_is_in_the_first_cascade() {
    // Looking down at the ground from 3 m, the sun low behind the camera:
    // a box 4 m behind and above shadows the ground in view.
    let view = camera(
        Vec3::new(0.0, 3.0, 0.0),
        Quat::from_rotation_x(-60f32.to_radians()),
    );
    let shadow = ShadowCascades3D::fit(
        &view,
        0,
        Vec3::new(0.0, -0.5, -1.0).normalize(),
        &ShadowSettings3D::default(),
        2048,
    )
    .expect("fits");
    let behind = Aabb3::new(Vec3::new(-0.5, 3.0, 4.0), Vec3::new(0.5, 4.0, 5.0));
    assert!(!view.frustum().intersects(&behind), "out of view");
    assert!(shadow.cascades[0].may_shadow(&behind));
}
