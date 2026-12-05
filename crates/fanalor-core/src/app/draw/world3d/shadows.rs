//! What casts a 3D shot's shadow, as the renderer draws it: the draw
//! list's casters with their meshes and materials on the GPU.

use std::ops::Range;

use fanalor_assets::Meshes;
use fanalor_render::render3d::{MeshDraw3D, MAX_CASCADES};
use fanalor_scene::DrawList3D;

use super::surfaces::Surfaces;

/// The caster draws of `list` — its meshes from `meshes`, its materials
/// from `surfaces` — and which of them each cascade draws. A draw whose
/// mesh is not on the GPU yet is left out, as the view's are, the
/// cascades' ranges counted over what is kept.
pub(super) fn caster_draws<'a>(
    list: &DrawList3D,
    meshes: &'a Meshes,
    surfaces: &'a Surfaces,
) -> (Vec<MeshDraw3D<'a>>, [Range<u32>; MAX_CASCADES]) {
    let mut draws = Vec::with_capacity(list.caster_draws.len());
    let mut cascades: [Range<u32>; MAX_CASCADES] = Default::default();
    for (range, kept) in list.cascade_draws.iter().zip(cascades.iter_mut()) {
        let first = draws.len() as u32;
        let named = list
            .caster_draws
            .get(range.start as usize..range.end as usize)
            .unwrap_or(&[]);
        draws.extend(named.iter().filter_map(|draw| {
            Some(MeshDraw3D {
                mesh: meshes.gpu(draw.mesh)?,
                material: surfaces.get(draw.material)?,
                instances: draw.instances.clone(),
                winding: draw.winding,
            })
        }));
        *kept = first..draws.len() as u32;
    }
    (draws, cascades)
}
