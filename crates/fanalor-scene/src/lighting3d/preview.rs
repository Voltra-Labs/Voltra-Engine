//! The editor's preview sun and sky: what lights a scene that has no light
//! or environment of its own, in the editor's 3D view only.
//!
//! Godot 4's preview environment, and for its reason: a mesh dropped into
//! a new scene is otherwise drawn black on black (the default ambient is a
//! dim 0.1), and the first thing every author would do is add a light just
//! to see — then forget it is there. The preview is **never an entity**:
//! it is added to a view's gathered light after [`gather`](super::gather),
//! so no save, snapshot, undo entry or bridge read can ever see it.
//! Each half turns off by itself when the scene brings its own: the sun
//! when the world holds any 3D light, the sky when it holds an
//! [`Environment3D`] the view would draw.
//!
//! An environment on a `Camera3D` is that camera's, not the scene's: the
//! editor's view, through no camera, is not given it (`gather_for` with no
//! camera skips it), so it does not turn the preview sky off either —
//! Godot's editor viewport likewise keeps its preview environment beside a
//! camera's own environment and gives way only to a `WorldEnvironment`.

use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::{DirectionalLight, ShadowSettings3D};

use super::Gathered3D;
use crate::environment3d::{Background3D, Environment3D};
use crate::{Camera3D, DirectionalLight3D, PointLight3D, SpotLight3D};

/// The way the preview sun's light travels: down at some 55°, from behind
/// the right shoulder of a view from the front-right — Godot's preview
/// sun's angle, near enough.
pub const PREVIEW_SUN_DIRECTION: Vec3 = Vec3::new(-0.38, -0.82, -0.43);

/// The preview sun's energy, in the light units' stored value: a plain
/// daylight 1.
pub const PREVIEW_SUN_ENERGY: f32 = 1.0;

/// The preview sky's ambient light: the daylight gradient's mean, a third
/// of it, so the shaded side of a mesh reads without flattening it.
pub const PREVIEW_AMBIENT: [f32; 3] = [0.3, 0.32, 0.35];

/// Which halves of the preview light a view, after the scene's own say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Preview3D {
    /// The preview sun, casting the view's shadow.
    pub sun: bool,
    /// The preview sky: the daylight gradient behind, its ambient.
    pub sky: bool,
}

impl Preview3D {
    /// Neither half: a view of the scene as it is.
    pub const OFF: Self = Self {
        sun: false,
        sky: false,
    };

    /// What `world` gets when the author `wants` the preview: the sun
    /// unless the world holds any 3D light, the sky unless it holds an
    /// [`Environment3D`] on an entity that is not a camera — the rule
    /// [`gather_for`](super::gather_for) with no camera follows, so the
    /// view is never left with neither sky. Off when not wanted.
    pub fn for_world(world: &World, wants: bool) -> Self {
        let has = |any: Option<usize>| any.is_some_and(|n| n > 0);
        let lit = has(world.components::<DirectionalLight3D>().map(|c| c.len()))
            || has(world.components::<PointLight3D>().map(|c| c.len()))
            || has(world.components::<SpotLight3D>().map(|c| c.len()));
        let environment = world
            .query::<Environment3D>()
            .any(|(e, _)| world.get::<Camera3D>(e).is_none());
        Self {
            sun: wants && !lit,
            sky: wants && !environment,
        }
    }

    /// Whether either half is on.
    pub fn any(&self) -> bool {
        self.sun || self.sky
    }
}

impl Gathered3D {
    /// Adds `preview`'s halves to what a view was gathered with: the sun as
    /// one more directional light on every layer, casting the shadow when
    /// no light of the world does; the sky as the background, drawn, and
    /// its ambient. The sun has no entity, so `directional` — the world's
    /// lights — does not list it.
    pub fn with_preview(mut self, preview: Preview3D) -> Self {
        if preview.sun {
            let at = self.lighting.directional.len();
            self.lighting.directional.push(DirectionalLight {
                direction: PREVIEW_SUN_DIRECTION.normalize(),
                color: [1.0, 1.0, 1.0],
                energy: PREVIEW_SUN_ENERGY,
            });
            self.directional_layers.push(u32::MAX);
            if self.shadow.is_none() {
                self.shadow = ShadowSettings3D::default()
                    .sanitized()
                    .map(|settings| (at, settings));
            }
        }
        if preview.sky {
            self.background = Background3D::DAYLIGHT;
            self.lighting.sky = Background3D::DAYLIGHT.sky().map(Into::into);
            self.lighting.ambient = PREVIEW_AMBIENT;
            // A colour, not the sky's light: the preview is no `FromSky`.
            self.sky_ambient = None;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Affine3A;
    use fanalor_render::render3d::View3D;

    use super::*;
    use crate::SceneId;

    fn view() -> View3D {
        View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, None)
    }

    #[test]
    fn the_preview_turns_off_half_by_half_as_the_scene_brings_its_own() {
        let mut world = World::new();
        assert_eq!(Preview3D::for_world(&world, false), Preview3D::OFF);
        assert_eq!(
            Preview3D::for_world(&world, true),
            Preview3D {
                sun: true,
                sky: true
            }
        );
        let lamp = world.spawn();
        world.insert(lamp, SceneId::new());
        world.insert(lamp, PointLight3D::default());
        assert_eq!(
            Preview3D::for_world(&world, true),
            Preview3D {
                sun: false,
                sky: true
            },
            "any 3D light turns the sun off"
        );
        let env = world.spawn();
        world.insert(env, SceneId::new());
        world.insert(env, Camera3D::default());
        world.insert(env, Environment3D::default());
        assert!(
            Preview3D::for_world(&world, true).sky,
            "a camera's environment is not the editor view's"
        );
        world.remove::<Camera3D>(env);
        assert_eq!(Preview3D::for_world(&world, true), Preview3D::OFF);
        world.despawn(lamp);
        let sun = world.spawn();
        world.insert(sun, DirectionalLight3D::default());
        assert!(!Preview3D::for_world(&world, true).sun);
    }

    #[test]
    fn the_preview_adds_a_shadowed_sun_and_the_daylight_sky() {
        let world = World::new();
        let plain = super::super::gather_for(&world, None, &view());
        assert!(plain.lighting.directional.is_empty());
        let lit = plain.clone().with_preview(Preview3D {
            sun: true,
            sky: true,
        });
        assert_eq!(lit.lighting.directional.len(), 1);
        assert!((lit.lighting.directional[0].direction.length() - 1.0).abs() < 1.0e-6);
        assert!(lit.lighting.directional[0].direction.y < -0.5, "from above");
        assert_eq!(lit.directional_layers, vec![u32::MAX]);
        assert!(lit.directional.is_empty(), "no entity holds it");
        assert_eq!(lit.shadow.map(|(at, _)| at), Some(0));
        assert_eq!(lit.background, Background3D::DAYLIGHT);
        assert!(lit.lighting.sky.is_some());
        assert_eq!(lit.lighting.ambient, PREVIEW_AMBIENT);
        assert_eq!(plain.clone().with_preview(Preview3D::OFF), plain);
    }
}
