//! The draw list a 3D view turns the world into: the twin of
//! [`batch`](crate::batch) — every visible [`MeshInstance3D`], culled
//! against the view's frustum on the CPU, sorted and grouped into
//! instanced draws.
//!
//! **Order**: opaque and masked instances grouped by pipeline → material
//! → mesh, front to back within a mesh, the meshes of one pipeline and
//! material by their nearest instance — opaque draws front to back is what
//! lets the depth test reject hidden fragments early; then the blended,
//! back to front by view depth, since what blends over must come after what
//! it covers. Over [`JobPool`] when the list is long ([`PARALLEL_FROM`]).
//!
//! **Lights**: [`DrawList3D::light`] then gives each instance the lights
//! that matter most to it ([`lighting3d::pick`](crate::lighting3d::pick)).
//!
//! **Shadows**: [`DrawList3D::cast_shadows`] lists what casts into each
//! of the view's shadow cascades, in view or not.

mod casters;
#[cfg(test)]
mod casters_tests;
mod cull;
mod group;
mod lights;
#[cfg(test)]
mod material_tests;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::ops::Range;

use fanalor_assets::{Handle, Material, Materials, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::render3d::{Aabb3, Instance3D, Mesh3D, View3D, Winding, MAX_CASCADES};

use crate::mesh_instance3d::MeshInstance3D;

pub use lights::{Crowded3D, LIGHT_PARALLEL_FROM};

/// From how many instances culling is split across a [`JobPool`].
pub const PARALLEL_FROM: usize = 4096;

/// One instanced draw: `mesh` through `material`, once for each of the
/// list's `instances` — all of one winding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draw3D {
    /// The mesh drawn.
    pub mesh: Handle<Mesh3D>,
    /// Its surface material; `None` for the default white standard.
    pub material: Option<Handle<Material>>,
    /// Which of [`DrawList3D::instances`] draw it.
    pub instances: Range<u32>,
    /// Which way their fronts wind
    /// ([`Winding::of`](fanalor_render::render3d::Winding::of)): mirrored
    /// ones clockwise, flattened ones with no face culled.
    pub winding: Winding,
}

/// What a 3D view draws this frame. Kept from frame to frame and rebuilt
/// in place, so its vectors are allocated once.
#[derive(Debug, Default)]
pub struct DrawList3D {
    /// The instances drawn, in draw order.
    pub instances: Vec<Instance3D>,
    /// The entity each of `instances` draws, beside it: what the editor's
    /// ID pass (stage 146) names a picked pixel by.
    pub entities: Vec<Entity>,
    /// The draws over them, in order.
    pub draws: Vec<Draw3D>,
    /// The shadow casters' instances, a cascade's after another's
    /// ([`cast_shadows`](Self::cast_shadows)).
    pub casters: Vec<Instance3D>,
    /// The draws over them.
    pub caster_draws: Vec<Draw3D>,
    /// Which of `caster_draws` each cascade draws, nearest first.
    pub cascade_draws: [Range<u32>; MAX_CASCADES],
    /// A cascade's casters sorted: order, mesh, candidate. Kept for its
    /// storage.
    caster_keys: Vec<(u64, u32, u32)>,
    /// Each instance's world box and light layers, beside it: what its
    /// lights are chosen by.
    reach: Vec<(Aabb3, u32)>,
    /// What this frame's rebuild looked at; kept for its storage.
    candidates: Vec<cull::Candidate>,
    /// The seen candidates' sort keys; kept for its storage.
    keys: Vec<group::Key>,
    /// The runs of one mesh the keys sort into; kept for its storage.
    runs: Vec<group::Run>,
    /// How many mesh instances the last rebuild culled.
    culled: usize,
    /// Entities already warned about, so a broken one is said once.
    warned: HashSet<Entity>,
    /// Entities whose material was warned about, once each.
    warned_materials: HashSet<Entity>,
}

impl DrawList3D {
    /// The draw list of `world` through `view`, its meshes from `meshes`
    /// and its materials from `materials` (`None`: every mesh the default
    /// white standard).
    pub fn from_world(
        world: &World,
        view: &View3D,
        meshes: &mut Meshes,
        materials: Option<&Materials>,
        jobs: Option<&JobPool>,
    ) -> Self {
        let mut list = Self::default();
        list.rebuild(world, view, meshes, materials, jobs);
        list
    }

    /// Rebuilds the list in place for `world` through `view`.
    pub fn rebuild(
        &mut self,
        world: &World,
        view: &View3D,
        meshes: &mut Meshes,
        materials: Option<&Materials>,
        jobs: Option<&JobPool>,
    ) {
        self.instances.clear();
        self.entities.clear();
        self.reach.clear();
        self.draws.clear();
        self.cast_shadows(None);
        self.culled = 0;
        if world.components::<MeshInstance3D>().is_none() {
            self.candidates.clear();
            return;
        }
        cull::gather(
            world,
            meshes,
            materials,
            &mut self.candidates,
            &mut self.warned,
            &mut self.warned_materials,
        );
        cull::cull(&mut self.candidates, view, jobs);
        cull::report(&self.candidates, &mut self.warned);
        self.culled = self
            .candidates
            .iter()
            .filter(|c| c.instance.is_none())
            .count();
        group::group(
            &self.candidates,
            &mut self.keys,
            &mut self.runs,
            &mut self.instances,
            &mut self.entities,
            &mut self.reach,
            &mut self.draws,
        );
    }

    /// How many mesh instances the last rebuild left out: outside the
    /// view, collapsed to nothing, or broken.
    pub fn culled(&self) -> usize {
        self.culled
    }

    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }
}
