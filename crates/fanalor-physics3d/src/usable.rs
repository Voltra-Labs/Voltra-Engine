//! Whether an entity's transform can be simulated, and saying once when it
//! cannot.
//!
//! The body pass reads a body's `Transform3D` as its world pose — a body
//! is a root — and the collider pass composes a collider's from the
//! hierarchy (a collider may hang under its body, or under a level's
//! root). Both refuse the same numbers: no transform, a parented body, a
//! number that is not finite, a rotation of zero length. A refused entity
//! is left out of the step and its transform is never written: a NaN read
//! is a NaN written back otherwise, and from then on every body it
//! touches.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Quat;
use fanalor_scene::{hierarchy, Parent, Transform3D};

/// Shortest rotation quaternion still turned into a unit one; below it the
/// direction is noise.
const MIN_ROTATION_LENGTH: f32 = 1e-6;

/// Why an entity is left out of the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unusable {
    /// It has no `Transform3D`.
    NoTransform,
    /// A body with a `Parent`: its transform is not its world pose.
    Parented,
    /// Its translation or scale is not finite.
    NotFinite,
    /// Its rotation is not finite or has no length.
    NoRotation,
    /// Its velocity or spin is not finite; the body is simulated from rest.
    Velocity,
}

impl std::fmt::Display for Unusable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoTransform => "it has no Transform3D",
            Self::Parented => "it is a body with a parent, and a body is a root of the hierarchy",
            Self::NotFinite => "its translation or scale is not a finite number",
            Self::NoRotation => "its rotation is not a finite, non-zero quaternion",
            Self::Velocity => "its velocity or spin is not a finite number; it starts from rest",
        })
    }
}

/// A body's transform as a world pose, its rotation made unit length.
pub fn world_pose(world: &World, entity: Entity) -> Result<Transform3D, Unusable> {
    let transform = world
        .get::<Transform3D>(entity)
        .ok_or(Unusable::NoTransform)?;
    if world.get::<Parent>(entity).is_some() {
        return Err(Unusable::Parented);
    }
    checked(transform)
}

/// A collider's world pose, its rotation made unit length: its transform
/// when it is a root, else composed from the hierarchy — its body's
/// compound, or a level's root — as the 3D view draws it (a shear a chain
/// can express is lost, as [`Transform3D::from_matrix`] says).
pub fn composed_pose(world: &World, entity: Entity) -> Result<Transform3D, Unusable> {
    let transform = world
        .get::<Transform3D>(entity)
        .ok_or(Unusable::NoTransform)?;
    if world.get::<Parent>(entity).is_none() {
        return checked(transform);
    }
    checked(&Transform3D::from_matrix(hierarchy::world_matrix_3d(
        world, entity,
    )))
}

/// `transform` if every number in it can be simulated, its rotation made
/// unit length.
fn checked(transform: &Transform3D) -> Result<Transform3D, Unusable> {
    if !(transform.translation.is_finite() && transform.scale.is_finite()) {
        return Err(Unusable::NotFinite);
    }
    let length = transform.rotation.length();
    if !(length.is_finite() && length > MIN_ROTATION_LENGTH) {
        return Err(Unusable::NoRotation);
    }
    Ok(Transform3D {
        rotation: Quat::from_vec4(transform.rotation.into()) / length,
        ..*transform
    })
}

/// What has been said about which entity, so each problem is said once —
/// and again only if it changes, or goes away and comes back.
#[derive(Debug, Default)]
pub struct Warnings {
    said: FastMap<Entity, Unusable>,
}

impl Warnings {
    /// Says `why` about `entity`'s `what` (a component name), unless that
    /// was the last thing said about it.
    pub fn say(&mut self, entity: Entity, what: &str, why: Unusable) {
        if self.said.insert(entity, why) != Some(why) {
            log::warn!("{entity:?}'s {what} is not simulated as it is: {why}");
        }
    }

    /// `entity` had nothing wrong this step: a later problem is news.
    pub fn clear(&mut self, entity: Entity) {
        self.said.remove(&entity);
    }

    /// Forgets everything.
    pub fn reset(&mut self) {
        self.said.clear();
    }

    /// Forgets the entities `keep` says are gone.
    pub fn retain(&mut self, mut keep: impl FnMut(Entity) -> bool) {
        self.said.retain(|entity, _| keep(*entity));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::{Vec3, Vec4};

    #[test]
    fn a_rotation_that_is_not_unit_is_made_unit_and_a_zero_one_refused() {
        let mut world = World::new();
        let long = world.spawn();
        world.insert(
            long,
            Transform3D {
                rotation: Quat::from_vec4(Vec4::new(0.0, 0.0, 0.0, 3.0)),
                ..Default::default()
            },
        );
        let zero = world.spawn();
        world.insert(
            zero,
            Transform3D {
                rotation: Quat::from_vec4(Vec4::ZERO),
                ..Default::default()
            },
        );
        let bare = world.spawn();
        let lost = world.spawn();
        world.insert(lost, Transform3D::from_translation(Vec3::NAN));

        assert_eq!(
            world_pose(&world, long).map(|t| t.rotation),
            Ok(Quat::IDENTITY)
        );
        assert_eq!(world_pose(&world, zero), Err(Unusable::NoRotation));
        assert_eq!(world_pose(&world, lost), Err(Unusable::NotFinite));
        assert_eq!(world_pose(&world, bare), Err(Unusable::NoTransform));
    }
}
