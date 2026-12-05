//! The selection outline's scene: the editor view's selected instances
//! picked out of its draw list, each named primary or other.

use std::collections::HashMap;

use fanalor_ecs::Entity;
use fanalor_render::render3d::{Instance3D, MeshDraw3D, Outline3D};

use super::editor_view::Selection3D;

/// The outline's scene out of the view's: the instances whose entity
/// `selection` names, into `instances` with their ids in `ids`
/// ([`Outline3D::PRIMARY`] or [`Outline3D::OTHER`]), and the draws over
/// them — each of `draws` keeping only its selected instances.
pub(super) fn outlined<'a>(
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
