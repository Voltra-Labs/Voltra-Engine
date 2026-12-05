//! The selection's 3D colliders drawn as wireframes over the view: each
//! selected entity's and every one under it, since a compound's parts and
//! a level's mesh colliders hang below the entity a user clicks — Godot
//! draws a `CollisionShape3D`'s wireframe the same way, Unity a selected
//! object's colliders and its children's.
//!
//! The edges are the geometry the step collides with
//! ([`fanalor_physics3d::outline`]), so what is drawn is what collides; a
//! collider that cannot be built draws nothing and says why in the
//! inspector. They are kept between frames and forgotten with the
//! selection.

use std::collections::HashSet;

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::outline::OutlineCache;
use fanalor_scene::{hierarchy, Collider3D, Sensor};

use super::overlays::Segment3D;

/// A solid collider's lines: Godot's collision-shape cyan.
pub const SOLID: [u8; 4] = [70, 200, 230, 220];

/// A sensor's: the same, fainter — detected, never solid.
pub const SENSOR: [u8; 4] = [70, 200, 230, 110];

/// The edges kept between frames.
#[derive(Debug)]
pub struct ColliderWires {
    outlines: OutlineCache,
    /// What a mesh collider is read from before the first 3D frame made
    /// the view's own store: built-in meshes only.
    builtin: Meshes,
}

impl Default for ColliderWires {
    fn default() -> Self {
        Self {
            outlines: OutlineCache::new(),
            builtin: Meshes::new(),
        }
    }
}

impl ColliderWires {
    /// The wireframes of every collider on `selected` and under it, once
    /// each, read from `meshes` (the view's store, if it has one yet).
    /// Every entity not drawn this frame is forgotten.
    pub fn segments(
        &mut self,
        world: &World,
        selected: impl IntoIterator<Item = Entity>,
        meshes: Option<&Meshes>,
    ) -> Vec<Segment3D> {
        let meshes = meshes.unwrap_or(&self.builtin);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for root in selected.into_iter().filter(|&e| world.is_alive(e)) {
            let subtree = std::iter::once(root).chain(hierarchy::descendants(world, root));
            for entity in subtree {
                if world.get::<Collider3D>(entity).is_none() || !seen.insert(entity) {
                    continue;
                }
                let color = if world.get::<Sensor>(entity).is_some() {
                    SENSOR
                } else {
                    SOLID
                };
                out.extend(
                    self.outlines
                        .edges(world, entity, meshes)
                        .into_iter()
                        .map(|(a, b)| (a, b, color)),
                );
            }
        }
        self.outlines.sweep();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec3;
    use fanalor_scene::{SceneId, Transform3D};

    #[test]
    fn a_selected_body_draws_its_own_and_its_childrens_colliders_once() {
        let mut world = World::new();
        let spawn = |world: &mut World, at: Vec3| {
            let entity = world.spawn();
            world.insert(entity, SceneId::new());
            world.insert(entity, Transform3D::from_translation(at));
            world.insert(entity, Collider3D::cuboid(Vec3::splat(0.5)));
            entity
        };
        let body = spawn(&mut world, Vec3::ZERO);
        let part = spawn(&mut world, Vec3::X);
        world.insert(part, Sensor);
        hierarchy::set_parent(&mut world, part, body).expect("a part under its body");
        let mut wires = ColliderWires::default();

        // The body and its part, the part also selected: twelve edges each.
        let segments = wires.segments(&world, [body, part], None);

        assert_eq!(segments.len(), 24);
        assert_eq!(segments.iter().filter(|s| s.2 == SENSOR).count(), 12);
        assert!(wires.segments(&world, [], None).is_empty());
    }
}
