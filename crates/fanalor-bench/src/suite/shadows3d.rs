//! The shadow's CPU side: a sun's three cascades fitted to the view and
//! the casters of ten thousand mesh instances — in view or not — culled
//! against each cascade's box and grouped into draws.

use fanalor_assets::Meshes;
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{ShadowCascades3D, ShadowSettings3D, View3D};
use fanalor_scene::DrawList3D;

use super::Bench;
use crate::harness::{iter, measure, Config};

pub(super) fn benches() -> Vec<Bench> {
    vec![Bench::new("shadows3d/fit-cast/10k", 30.0, fit_and_cast)]
}

/// The draw list's field (`draw3d`), seen from its edge as there, lit by a
/// low sun across it: each iteration fits the cascades and lists their
/// casters.
fn fit_and_cast(config: &Config) -> super::Outcome {
    let world = super::draw3d::field();
    let mut meshes = Meshes::new();
    let placement = Affine3A::from_translation(Vec3::new(0.0, 4.0, 8.0));
    let view = View3D::perspective(placement, 1.0, 16.0 / 9.0, 0.1, Some(150.0));
    let mut list = DrawList3D::default();
    list.rebuild(&world, &view, &mut meshes, None, None);
    let sun = Vec3::new(-0.4, -0.6, -0.7).normalize();
    let settings = ShadowSettings3D::default();
    let stats = measure(
        config,
        1,
        iter(|| {
            let shadow = ShadowCascades3D::fit(&view, 0, sun, &settings, 2048);
            list.cast_shadows(shadow.as_ref());
            list.casters.len()
        }),
    );
    debug_assert!(!list.casters.is_empty());
    stats.into()
}
