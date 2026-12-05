//! What lights a 3D shot, gathered from the world, and what is said once
//! about what is left out of it.

use fanalor_ecs::{Entity, World};
use fanalor_render::render3d::{View3D, LIGHTS_PER_INSTANCE, MAX_DIRECTIONAL, MAX_PUNCTUAL};
use fanalor_scene::draw3d::Crowded3D;
use fanalor_scene::lighting3d::{self, Gathered3D};

use super::World3D;

impl World3D {
    /// What lights `camera`'s view of `world` through `view` — `None` for
    /// the editor's view — saying once what is left out: a light or an
    /// environment that cannot draw, a shadow that cannot or a second sun
    /// that would cast one, lights past the caps, environments past the
    /// one used.
    pub(super) fn lighting(
        &mut self,
        world: &World,
        camera: Option<Entity>,
        view: &View3D,
    ) -> Gathered3D {
        let gathered = lighting3d::gather_for(world, camera, view);
        let seen_by = camera.map_or_else(
            || "the editor's 3D view".to_owned(),
            |c| format!("the camera on {c:?}"),
        );
        for &(entity, problem) in &gathered.broken {
            if self.light_warned.insert((Some(entity), problem)) {
                log::warn!("the 3D light on {entity:?}: {problem}");
            }
        }
        for &(entity, problem) in &gathered.shadow_problems {
            if self.light_warned.insert((Some(entity), problem)) {
                log::warn!("the DirectionalLight3D on {entity:?}: {problem}");
            }
        }
        let caster = gathered
            .shadow
            .and_then(|(light, _)| gathered.directional.get(light).copied());
        for &entity in &gathered.unshadowed {
            if self.light_warned.insert((Some(entity), "unshadowed")) {
                log::warn!(
                    "the DirectionalLight3D on {entity:?} has shadows, but one sun a view casts \
                     them — the one on {caster:?}, the lowest entity index: it is drawn \
                     unshadowed"
                );
            }
        }
        if gathered.dropped_directional > 0 && self.light_warned.insert((camera, "directional")) {
            log::warn!(
                "{} DirectionalLight3D more than the {MAX_DIRECTIONAL} a view is lit by: the \
                 dimmest are left out of the view of {seen_by}",
                gathered.dropped_directional
            );
        }
        if gathered.dropped_punctual > 0 && self.light_warned.insert((camera, "punctual")) {
            log::warn!(
                "{} point and spot lights in view more than the {MAX_PUNCTUAL} a view holds: \
                 those mattering least to {seen_by} are left out",
                gathered.dropped_punctual
            );
        }
        if let Some(used) = gathered.environment {
            if gathered.unused_environments > 0
                && self.light_warned.insert((Some(used), "environments"))
            {
                log::warn!(
                    "{} more world Environment3D: the one on {used:?} is used, the lowest entity \
                     index",
                    gathered.unused_environments
                );
            }
            let problem = world
                .get::<fanalor_scene::Environment3D>(used)
                .and_then(|env| env.problem());
            if let Some(problem) = problem {
                if self.light_warned.insert((Some(used), problem)) {
                    log::warn!("the Environment3D on {used:?}: {problem}");
                }
            }
        }
        gathered
    }

    /// Says once a session, with the count, that some meshes are reached
    /// by more point and spot lights than one is lit by.
    pub(super) fn warn_crowded(&mut self, crowded: Crowded3D) {
        if crowded.instances > 0 && !self.crowded_warned {
            self.crowded_warned = true;
            log::warn!(
                "{} meshes are reached by more than {LIGHTS_PER_INSTANCE} point and spot lights \
                 (up to {}): each is lit by the {LIGHTS_PER_INSTANCE} that matter most to it, the \
                 rest dropped",
                crowded.instances,
                crowded.most
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::{Affine3A, Vec3};
    use fanalor_scene::{DirectionalLight3D, PointLight3D, SceneId, Shadows3D, Transform3D};

    use super::*;

    #[test]
    fn what_is_dropped_over_a_cap_is_said_once_with_its_count() {
        let mut world = World::new();
        let camera = world.spawn();
        world.insert(camera, SceneId::new());
        for _ in 0..6 {
            let sun = world.spawn();
            world.insert(sun, SceneId::new());
            world.insert(sun, DirectionalLight3D::default());
        }
        let view = View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, None);
        let mut frame = World3D::default();
        let first = frame.lighting(&world, Some(camera), &view);
        assert_eq!(first.dropped_directional, 2);
        assert!(frame.light_warned.contains(&(Some(camera), "directional")));
        let said = frame.light_warned.len();
        frame.lighting(&world, Some(camera), &view);
        assert_eq!(frame.light_warned.len(), said, "said once");
        for _ in 0..MAX_PUNCTUAL + 3 {
            let lamp = world.spawn();
            world.insert(lamp, SceneId::new());
            world.insert(
                lamp,
                Transform3D::from_translation(Vec3::new(0.0, 0.0, -5.0)),
            );
            world.insert(lamp, PointLight3D::default());
        }
        let crowded_view = frame.lighting(&world, Some(camera), &view);
        assert_eq!(crowded_view.dropped_punctual, 3);
        assert!(frame.light_warned.contains(&(Some(camera), "punctual")));
        let said = frame.light_warned.len();
        frame.lighting(&world, Some(camera), &view);
        assert_eq!(frame.light_warned.len(), said, "said once");
        let crowded = Crowded3D {
            instances: 3,
            most: 11,
        };
        frame.warn_crowded(crowded);
        assert!(frame.crowded_warned);
        frame.warn_crowded(crowded);
        frame.warn_crowded(Crowded3D::default());
        assert!(frame.crowded_warned);
    }

    #[test]
    fn a_second_shadowed_sun_and_a_broken_shadow_are_said_once() {
        let mut world = World::new();
        let camera = world.spawn();
        world.insert(camera, SceneId::new());
        let mut suns = Vec::new();
        for shadows in [
            Shadows3D::default(),
            Shadows3D::default(),
            Shadows3D {
                bias: -1.0,
                ..Shadows3D::default()
            },
        ] {
            let sun = world.spawn();
            world.insert(sun, SceneId::new());
            world.insert(
                sun,
                DirectionalLight3D {
                    shadows: Some(shadows),
                    ..DirectionalLight3D::default()
                },
            );
            suns.push(sun);
        }
        let view = View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, None);
        let mut frame = World3D::default();
        let gathered = frame.lighting(&world, Some(camera), &view);
        assert_eq!(gathered.shadow.map(|(light, _)| light), Some(0));
        assert!(frame.light_warned.contains(&(Some(suns[1]), "unshadowed")));
        assert!(frame.light_warned.contains(&(Some(suns[2]), "unshadowed")));
        assert!(frame
            .light_warned
            .iter()
            .any(|(e, why)| *e == Some(suns[2]) && why.contains("bias")));
        assert!(!frame.light_warned.iter().any(|(e, _)| *e == Some(suns[0])));
        let said = frame.light_warned.len();
        frame.lighting(&world, Some(camera), &view);
        assert_eq!(frame.light_warned.len(), said, "said once");
    }
}
