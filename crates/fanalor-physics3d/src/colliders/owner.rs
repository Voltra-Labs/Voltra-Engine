//! Which body a collider moves with: the one on its entity, else the
//! nearest one above it in the hierarchy.
//!
//! "With no other body between" (docs/decisions/3d-overview.md, "Bodies,
//! children and compounds") holds by construction: a body is a root, so
//! the first body met walking up is the only one there is. A file that
//! parents a body anyway still gets an answer — the nearest — and that
//! body is refused by the step with the reason, so its colliders are too.

use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{self, MAX_DEPTH};
use fanalor_scene::RigidBody3D;

/// The body `entity`'s collider joins: `entity` itself when it has a
/// `RigidBody3D`, else its nearest ancestor that has one; `None` for a
/// static collider. Walks at most [`MAX_DEPTH`] links, so a cycle in a
/// broken file ends.
pub fn of(world: &World, entity: Entity) -> Option<Entity> {
    let mut cursor = entity;
    for _ in 0..=MAX_DEPTH {
        if world.get::<RigidBody3D>(cursor).is_some() {
            return Some(cursor);
        }
        cursor = hierarchy::parent_of(world, cursor)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_scene::{SceneId, Transform3D};

    fn spawn(world: &mut World) -> Entity {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Transform3D::default());
        entity
    }

    #[test]
    fn a_collider_joins_its_own_body_else_the_nearest_above_else_none() {
        let mut world = World::new();
        let body = spawn(&mut world);
        world.insert(body, RigidBody3D::new_dynamic(1.0));
        let arm = spawn(&mut world);
        let hand = spawn(&mut world);
        hierarchy::set_parent(&mut world, arm, body).expect("a node under its body");
        hierarchy::set_parent(&mut world, hand, arm).expect("and one under that");
        let level = spawn(&mut world);
        let wall = spawn(&mut world);
        hierarchy::set_parent(&mut world, wall, level).expect("a wall under the level");

        assert_eq!(of(&world, body), Some(body));
        assert_eq!(of(&world, hand), Some(body), "two links up");
        assert_eq!(of(&world, wall), None, "static");
        assert_eq!(of(&world, level), None);
    }
}
