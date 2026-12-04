//! The 3D view's selection outline: what it edges and in which colours.

use fanalor_ecs::{Entity, World};
use fanalor_render::render3d::Outline3D;
use fanalor_scene::{hierarchy, Transform3D};

use crate::selection::Selection;

/// The 3D outline: the 2D view's selection colours
/// ([`view::selection`](crate::view::selection)), a little wider, since
/// it edges a silhouette rather than a box.
pub fn outline() -> Outline3D {
    Outline3D {
        primary: crate::view::selection::PRIMARY,
        other: crate::view::selection::OTHER,
        width: OUTLINE_WIDTH,
    }
}

/// The 3D outline's width, in pixels.
pub const OUTLINE_WIDTH: f32 = 2.0;

/// What the view outlines: the primary and its 3D descendants, then every
/// other selected entity and theirs.
pub(super) fn outlined(world: &World, selection: &Selection) -> (Vec<Entity>, Vec<Entity>) {
    let with_descendants = |entity: Entity| {
        let mut all = vec![entity];
        all.extend(hierarchy::descendants(world, entity));
        all.retain(|&e| world.is_alive(e) && world.get::<Transform3D>(e).is_some());
        all
    };
    let primary = selection.primary();
    let others = selection
        .iter()
        .filter(|&e| Some(e) != primary)
        .flat_map(with_descendants)
        .collect();
    (primary.map(with_descendants).unwrap_or_default(), others)
}

#[cfg(test)]
mod tests {
    use fanalor_scene::SceneId;

    use super::*;

    #[test]
    fn the_outline_holds_the_primary_and_the_rest_with_what_hangs_under_them() {
        let mut world = World::new();
        let spawn = |world: &mut World| {
            let e = world.spawn();
            world.insert(e, SceneId::new());
            world.insert(e, Transform3D::default());
            e
        };
        let (a, child, b) = (spawn(&mut world), spawn(&mut world), spawn(&mut world));
        hierarchy::set_parent(&mut world, child, a).expect("parents");
        let flat = world.spawn();
        world.insert(flat, SceneId::new());
        let mut selection = Selection::default();
        selection.add(b);
        selection.add(flat);
        selection.add(a);
        let (primary, others) = outlined(&world, &selection);
        assert_eq!(primary, vec![a, child]);
        assert_eq!(others, vec![b], "a 2D entity is not outlined in 3D");
        let none = outlined(&world, &Selection::default());
        assert!(none.0.is_empty() && none.1.is_empty());
    }
}
