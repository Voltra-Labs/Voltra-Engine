//! A pick's answer out of what came back: the entity under the pointer
//! (if it is still alive), the world point at its depth, and the
//! pointer's ray — for a drop over nothing, which lands along it.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, Vec2, Vec3};
use fanalor_render::render3d::{unproject, PickPixels};

use super::super::editor_view::Picked3D;

/// `pixels` answered: the drawn pixel nearest the pointer, its entity —
/// `None` when that entity is no longer alive in `world` (despawned
/// between the pass and the readback) or its id names none of `entities`
/// — and the world point at its depth through `view_projection`. The
/// ray runs through the exact pointer, not its pixel's centre.
pub(super) fn answer(
    pixels: &PickPixels,
    entities: &[Entity],
    view_projection: Mat4,
    world: &World,
) -> Picked3D {
    let empty = nothing(pixels.tag, view_projection, pixels.window.pointer_ndc());
    let Some((pixel, texel)) = pixels.nearest() else {
        return empty;
    };
    let entity = (texel.id as usize)
        .checked_sub(1)
        .and_then(|at| entities.get(at))
        .copied()
        .filter(|&e| world.is_alive(e));
    let Some(entity) = entity else {
        return empty;
    };
    Picked3D {
        entity: Some(entity),
        point: unproject(view_projection, pixels.window.ndc_of(pixel), texel.depth),
        ..empty
    }
}

/// The answer that found nothing — a pick over empty space, one that
/// could not be drawn or never came back — with the ray through `ndc`
/// (normalised device coordinates) of `view_projection`, along which a
/// drop still lands.
pub(super) fn nothing(tag: u64, view_projection: Mat4, ndc: Vec2) -> Picked3D {
    let (ray_origin, ray_direction) = ray(view_projection, ndc);
    Picked3D {
        tag,
        entity: None,
        point: None,
        ray_origin,
        ray_direction,
    }
}

/// The ray through `ndc`: from the near plane (depth 1, reversed Z) toward
/// depth ½ — on both projections a point further along. A view with no
/// inverse gives the origin looking down −Z.
pub(super) fn ray(view_projection: Mat4, ndc: Vec2) -> (Vec3, Vec3) {
    let near = unproject(view_projection, ndc, 1.0);
    let further = unproject(view_projection, ndc, 0.5);
    match (near, further) {
        (Some(near), Some(further)) => match (further - near).try_normalize() {
            Some(direction) => (near, direction),
            None => (near, Vec3::NEG_Z),
        },
        _ => (Vec3::ZERO, Vec3::NEG_Z),
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Affine3A;
    use fanalor_render::render3d::{PickTexel, PICK_NONE};

    use fanalor_render::glam::UVec2;
    use fanalor_render::render3d::{PickWindow, View3D};

    use super::*;

    fn pixels_with(id: u32, depth: f32) -> PickPixels {
        let side = fanalor_render::render3d::pick::PICK_SIDE as usize;
        let mut texels = vec![
            PickTexel {
                id: PICK_NONE,
                depth: 0.0
            };
            side * side
        ];
        texels[side * side / 2] = PickTexel { id, depth };
        PickPixels {
            window: PickWindow::new(Vec2::new(32.0, 32.0), UVec2::splat(64)).expect("inside"),
            tag: 5,
            texels,
        }
    }

    #[test]
    fn a_despawn_between_the_pass_and_the_readback_is_ignored() {
        let mut world = World::new();
        let a = world.spawn();
        let b = world.spawn();
        let view = View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, None);
        let vp = view.view_projection();
        let hit = answer(&pixels_with(2, 0.05), &[a, b], vp, &world);
        assert_eq!(hit.entity, Some(b));
        assert_eq!(hit.tag, 5);
        // The centre pixel at depth 0.05 under a 0.1 m near plane: 2 m out.
        let point = hit.point.expect("a point");
        assert!((point.z + 2.0).abs() < 1.0e-3, "{point:?}");
        assert!(
            (hit.ray_direction - Vec3::NEG_Z).length() < 1.0e-5,
            "through the pointer"
        );
        world.despawn(b);
        let gone = answer(&pixels_with(2, 0.05), &[a, b], vp, &world);
        assert_eq!(gone.entity, None, "despawned: nothing picked");
        assert_eq!(gone.point, None);
        // A slot reused by a new entity is not the old one.
        let c = world.spawn();
        let reused = answer(&pixels_with(2, 0.05), &[a, b], vp, &world);
        assert_eq!(reused.entity, None, "{c:?} is not {b:?}");
        // An id past the list, and nothing drawn.
        assert_eq!(answer(&pixels_with(9, 0.5), &[a], vp, &world).entity, None);
        assert_eq!(
            answer(&pixels_with(PICK_NONE, 0.0), &[a], vp, &world).entity,
            None
        );
    }

    #[test]
    fn the_ray_runs_through_the_exact_pointer_not_its_pixel_s_centre() {
        let mut world = World::new();
        let a = world.spawn();
        let view = View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, None);
        let vp = view.view_projection();
        let mut pixels = pixels_with(1, 0.05);
        // The pointer at a pixel's corner: the ray through the corner.
        pixels.window = PickWindow::new(Vec2::new(32.0, 16.0), UVec2::splat(64)).expect("inside");
        let picked = answer(&pixels, &[a], vp, &world);
        let (_, through_corner) = ray(vp, Vec2::new(0.0, 0.5));
        assert!((picked.ray_direction - through_corner).length() < 1.0e-6);
        let (_, through_centre) = ray(vp, pixels.window.ndc_of(pixels.window.pixel.as_vec2()));
        assert!((picked.ray_direction - through_centre).length() > 1.0e-4);
    }

    #[test]
    fn the_ray_runs_from_the_near_plane_through_the_pointer() {
        let eye = Affine3A::from_translation(Vec3::new(0.0, 5.0, 0.0));
        for view in [
            View3D::perspective(eye, 1.0, 1.0, 0.1, None),
            View3D::orthographic(eye, 2.0, 1.0, 0.0, 100.0),
        ] {
            let (origin, direction) = ray(view.view_projection(), Vec2::ZERO);
            assert!((origin - Vec3::new(0.0, 5.0, origin.z)).length() < 1.0e-4);
            assert!(
                origin.z <= 0.0 && origin.z > -0.11,
                "on the near plane: {origin:?}"
            );
            assert!((direction - Vec3::NEG_Z).length() < 1.0e-4);
        }
    }
}
