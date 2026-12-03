//! What casts into each of the view's shadow cascades.

use fanalor_render::render3d::{Instance3D, ShadowCascades3D, MAX_CASCADES};

use super::group::{draw_of, opaque_order};
use super::{Draw3D, DrawList3D};

impl DrawList3D {
    /// Fills the list's casters for `shadow`'s cascades — each cascade's
    /// instances that cast ([`MeshInstance3D::cast_shadows`](crate::MeshInstance3D::cast_shadows),
    /// never a blended one) and may shadow its box
    /// ([`Cascade3D::may_shadow`](fanalor_render::render3d::Cascade3D::may_shadow)),
    /// seen by the view or not — grouped into a draw per pipeline,
    /// material and mesh, as the opaque are. One in two cascades is drawn
    /// in both. `None` empties them. Call after
    /// [`rebuild`](Self::rebuild), whose candidates it reads.
    pub fn cast_shadows(&mut self, shadow: Option<&ShadowCascades3D>) {
        self.casters.clear();
        self.caster_draws.clear();
        self.cascade_draws = Default::default();
        let Some(shadow) = shadow else {
            return;
        };
        let candidates = &self.candidates;
        for (at, cascade) in shadow.cascades.iter().enumerate().take(MAX_CASCADES) {
            let first = self.caster_draws.len() as u32;
            self.caster_keys.clear();
            self.caster_keys.extend(
                candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.cast_shadows && cascade.may_shadow(&c.world_bounds))
                    .map(|(i, c)| (opaque_order(c), c.mesh.index(), i as u32)),
            );
            self.caster_keys.sort_unstable();
            let mut run: Option<(u32, u32, u32)> = None;
            for &(_, _, i) in &self.caster_keys {
                let candidate = &candidates[i as usize];
                // Seen, it has its instance; out of view, it is made here.
                let Some(instance) = candidate
                    .instance
                    .or_else(|| Instance3D::new(candidate.model, candidate.tint).ok())
                else {
                    continue;
                };
                let draw = draw_of(candidate);
                if run != Some(draw) {
                    run = Some(draw);
                    let start = self.casters.len() as u32;
                    self.caster_draws.push(Draw3D {
                        mesh: candidate.mesh,
                        material: candidate.material,
                        instances: start..start,
                        winding: candidate.winding,
                    });
                }
                self.casters.push(instance);
                if let Some(last) = self.caster_draws.last_mut() {
                    last.instances.end = self.casters.len() as u32;
                }
            }
            self.cascade_draws[at] = first..self.caster_draws.len() as u32;
        }
    }
}
