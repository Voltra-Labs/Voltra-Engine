//! The editor's pick and outline in its 3D view: drawn after the view's
//! picture from the same draw list, so a click selects what is seen and
//! the outline follows what is drawn; the pick is answered a frame or
//! more later, never waited for.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, UVec2, Vec2, Vec3};
use fanalor_render::render3d::{
    unproject, IdScene3D, Instance3D, MeshDraw3D, Outline3D, PickPixels, PickWindow, View3D,
};
use fanalor_render::{RenderTarget, Renderer};

use super::editor_view::{PickRequest3D, Picked3D, Selection3D};

/// What a pick in flight was drawn with: the entity of each id (id `n` is
/// `entities[n − 1]`) and the view, to turn its pixels into an answer.
#[derive(Debug)]
struct Flight {
    entities: Vec<Entity>,
    view_projection: Mat4,
}

/// The editor view's picks and outline, kept from frame to frame.
#[derive(Debug, Default)]
pub(in crate::app) struct Picker3D {
    /// The pick asked for and not drawn yet: another was in flight.
    queued: Option<PickRequest3D>,
    /// What the pick in flight was drawn with.
    flight: Option<Flight>,
    /// Answered, not yet taken by a layout.
    answer: Option<Picked3D>,
    /// The ids of the pick's instances; kept for its storage.
    ids: Vec<u32>,
    /// The outlined instances and their ids; kept for their storage.
    outlined: Vec<Instance3D>,
    outlined_ids: Vec<u32>,
}

impl Picker3D {
    /// After the editor view's picture is drawn into `output` through
    /// `view` from `draws` over `instances` (each drawing the entity
    /// beside it in `entities`): the outline of `selection` over it, and
    /// the pick `asked` — or the one queued — when no pick is in flight.
    #[allow(clippy::too_many_arguments)]
    pub fn after_view(
        &mut self,
        renderer: &mut Renderer,
        output: &RenderTarget,
        view: &View3D,
        time: f32,
        (instances, entities): (&[Instance3D], &[Entity]),
        draws: &[MeshDraw3D<'_>],
        asked: Option<PickRequest3D>,
        selection: &Selection3D,
    ) {
        let outline_draws = outlined(
            instances,
            entities,
            draws,
            selection,
            &mut self.outlined,
            &mut self.outlined_ids,
        );
        renderer.outline_3d(
            output,
            &IdScene3D {
                view: *view,
                instances: &self.outlined,
                ids: &self.outlined_ids,
                draws: &outline_draws,
                time,
            },
            &selection.outline,
        );
        if asked.is_some() {
            self.queued = asked;
        }
        let Some(request) = self.queued else {
            return;
        };
        if renderer.pick_3d_busy() {
            return;
        }
        let size = UVec2::new(output.width(), output.height());
        let pointer = request.pointer * size.as_vec2();
        let Some(window) = PickWindow::new(pointer, size) else {
            // Off the view by the time it was drawn: nothing there.
            self.queued = None;
            self.answer = Some(nothing(request.tag, view, pointer, size));
            return;
        };
        self.ids.clear();
        self.ids.extend(1..=instances.len() as u32);
        let scene = IdScene3D {
            view: *view,
            instances,
            ids: &self.ids,
            draws,
            time,
        };
        if renderer.pick_3d(&scene, window, request.tag) {
            self.queued = None;
            self.flight = Some(Flight {
                entities: entities.to_vec(),
                view_projection: view.view_projection(),
            });
        }
    }

    /// The pick in flight, once it is back, answered against `world`.
    /// Never waits.
    pub fn collect(&mut self, renderer: &mut Renderer, world: &World) {
        let Some(pixels) = renderer.picked_3d() else {
            return;
        };
        let Some(flight) = self.flight.take() else {
            return;
        };
        self.answer = Some(answer(
            &pixels,
            &flight.entities,
            flight.view_projection,
            world,
        ));
    }

    /// The last answer, taken.
    pub fn take(&mut self) -> Option<Picked3D> {
        self.answer.take()
    }
}

/// `pixels` answered: the drawn pixel nearest the pointer, its entity —
/// `None` when that entity is no longer alive in `world` (despawned
/// between the pass and the readback) or its id names none of `entities`
/// — and the world point at its depth through `view_projection`.
fn answer(
    pixels: &PickPixels,
    entities: &[Entity],
    view_projection: Mat4,
    world: &World,
) -> Picked3D {
    let pointer = pixels.window.pixel.as_vec2();
    let (ray_origin, ray_direction) = ray(view_projection, pixels.window.ndc_of(pointer));
    let empty = Picked3D {
        tag: pixels.tag,
        entity: None,
        point: None,
        ray_origin,
        ray_direction,
    };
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

/// The answer of a pick that could not be drawn: nothing, and the ray.
fn nothing(tag: u64, view: &View3D, pointer: Vec2, size: UVec2) -> Picked3D {
    let size = size.as_vec2().max(Vec2::ONE);
    let ndc = Vec2::new(
        2.0 * pointer.x / size.x - 1.0,
        1.0 - 2.0 * pointer.y / size.y,
    );
    let (ray_origin, ray_direction) = ray(view.view_projection(), ndc);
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
fn ray(view_projection: Mat4, ndc: Vec2) -> (Vec3, Vec3) {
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

/// The outline's scene out of the view's: the instances whose entity
/// `selection` names, into `instances` with their ids in `ids`
/// ([`Outline3D::PRIMARY`] or [`Outline3D::OTHER`]), and the draws over
/// them — each of `draws` keeping only its selected instances.
fn outlined<'a>(
    all: &[Instance3D],
    entities: &[Entity],
    draws: &[MeshDraw3D<'a>],
    selection: &Selection3D,
    instances: &mut Vec<Instance3D>,
    ids: &mut Vec<u32>,
) -> Vec<MeshDraw3D<'a>> {
    instances.clear();
    ids.clear();
    if selection.is_empty() {
        return Vec::new();
    }
    let mut id_of: HashMap<Entity, u32> = HashMap::new();
    for &e in &selection.others {
        id_of.insert(e, Outline3D::OTHER);
    }
    // The primary's after, so an entity in both is edged as the primary.
    for &e in &selection.primary {
        id_of.insert(e, Outline3D::PRIMARY);
    }
    let mut out = Vec::new();
    for draw in draws {
        let first = instances.len() as u32;
        for at in draw.instances.clone() {
            let (Some(instance), Some(entity)) = (all.get(at as usize), entities.get(at as usize))
            else {
                continue;
            };
            if let Some(&id) = id_of.get(entity) {
                instances.push(*instance);
                ids.push(id);
            }
        }
        let last = instances.len() as u32;
        if last > first {
            out.push(MeshDraw3D {
                mesh: draw.mesh,
                material: draw.material,
                instances: first..last,
                winding: draw.winding,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Affine3A;
    use fanalor_render::render3d::{PickTexel, PICK_NONE};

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
        assert!((hit.ray_direction - Vec3::NEG_Z).length() < 0.02);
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
