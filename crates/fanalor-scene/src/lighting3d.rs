//! What lights a 3D camera's view: the world's directional, point and spot
//! lights and the environment, gathered for the render side — and, per
//! instance, which of them matter most to it ([`pick`]).
//!
//! **Forward with a light list per object** (docs/decisions/3d-overview.md,
//! "Lights, shadows and the environment"): the view's lights are gathered once — the
//! directional ones (up to four), the point and spot lights whose reach
//! the view's frustum touches (up to 128) — and each drawn instance is
//! given the eight point and spot lights estimated to light it most.
//! Over a cap, the least important are dropped and the frame says so once
//! with the count: never silently.

mod lights;
mod pick;
mod preview;
#[cfg(test)]
mod tests;

pub use pick::{pick, LightReach3D, Picked3D};
pub use preview::{Preview3D, PREVIEW_AMBIENT, PREVIEW_SUN_DIRECTION, PREVIEW_SUN_ENERGY};

use fanalor_ecs::{Entity, World};
use fanalor_render::render3d::{Lighting3D, ShadowCascades3D, ShadowSettings3D, View3D};

use crate::environment3d::{Background3D, Environment3D};
use crate::Camera3D;

/// A camera's light, what was left out of it, and what choosing each
/// instance's lights reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Gathered3D {
    /// What the view is lit by: the directional lights, the point and spot
    /// lights (indexed by each instance's list), the ambient, the sky and
    /// the fog.
    pub lighting: Lighting3D,
    /// The entity of each of `lighting.directional`, in order.
    pub directional: Vec<Entity>,
    /// The layers of each of `lighting.directional`, in order.
    pub directional_layers: Vec<u32>,
    /// What [`pick`] weighs each of `lighting.punctual` by, in order.
    pub punctual: Vec<LightReach3D>,
    /// Directional lights left out past [`MAX_DIRECTIONAL`](fanalor_render::render3d::MAX_DIRECTIONAL),
    /// the dimmest.
    pub dropped_directional: usize,
    /// Point and spot lights in view left out past
    /// [`MAX_PUNCTUAL`](fanalor_render::render3d::MAX_PUNCTUAL), the least
    /// important to the view.
    pub dropped_punctual: usize,
    /// Lights with a number they cannot light by, and why: each warned
    /// about once.
    pub broken: Vec<(Entity, &'static str)>,
    /// The environment used, if any: the camera's own, else the world's.
    pub environment: Option<Entity>,
    /// World environments beyond the one used.
    pub unused_environments: usize,
    /// The environment's background: what the frame clears to or draws
    /// behind — a panorama's path the frame loads.
    pub background: Background3D,
    /// What the sky's light is multiplied by when the environment's
    /// ambient is `FromSky` and its background — a gradient, a panorama or
    /// the camera's clear — lights where only the frame can say how;
    /// `None` when `lighting.ambient` is the whole of it.
    pub sky_ambient: Option<f32>,
    /// The directional light casting the view's shadow — its index in
    /// `lighting.directional` — and its shadow, before it is fitted to the
    /// view ([`fit_shadow`](Self::fit_shadow)).
    pub shadow: Option<(usize, ShadowSettings3D)>,
    /// Directional lights whose `shadows` is set beyond the one casting:
    /// drawn unshadowed, each warned about once.
    pub unshadowed: Vec<Entity>,
    /// Lights whose shadow has a number it cannot be drawn with, and why:
    /// each warned about once.
    pub shadow_problems: Vec<(Entity, &'static str)>,
}

impl Gathered3D {
    /// Fits the shadowing light's cascades to `view` in a map of
    /// `resolution`² texels a layer, into `lighting.shadow`: what the draw
    /// list culls casters against and the renderer draws. `None` there
    /// when no light casts, or nothing can be fitted.
    pub fn fit_shadow(&mut self, view: &View3D, resolution: u32) {
        self.lighting.shadow = self.shadow.and_then(|(light, settings)| {
            let direction = self.lighting.directional.get(light)?.direction;
            ShadowCascades3D::fit(view, light, direction, &settings, resolution)
        });
    }
}

/// The light `camera` sees `world` by through `view`: every directional
/// light shining down its entity's −Z (up to four: past that the
/// brightest, in entity order); every point and spot light whose reach the
/// view touches, at its entity's position, a spot shining down its −Z
/// (up to 128: past that the most important to the eye, in entity order);
/// and the camera's own [`Environment3D`] — else the world's, an
/// `Environment3D` on an entity with no camera, the lowest index — else
/// the default's: its ambient times its energy — or, taken from its sky,
/// the energy in `sky_ambient` — its background, its fog.
///
/// A light whose numbers cannot be drawn, or whose entity's transform has
/// no direction, is left out (and listed in `broken`); one that gives no
/// light — energy 0, range 0, black — quietly. Of the directional lights
/// kept, the first by entity whose `shadows` can be drawn casts the view's
/// shadow (`shadow`, fitted by [`Gathered3D::fit_shadow`]); the others are
/// listed in `unshadowed`.
pub fn gather(world: &World, camera: Entity, view: &View3D) -> Gathered3D {
    gather_for(world, Some(camera), view)
}

/// [`gather`] for a view that may be no camera's — the editor's 3D view,
/// `None` — which has no environment of its own and sees the world's.
pub fn gather_for(world: &World, camera: Option<Entity>, view: &View3D) -> Gathered3D {
    let lights = lights::gather(world, view);
    let own = camera.and_then(|camera| world.get::<Environment3D>(camera).map(|env| (camera, env)));
    let mut shared: Vec<(Entity, &Environment3D)> = world
        .query::<Environment3D>()
        .filter(|(e, _)| world.get::<Camera3D>(*e).is_none())
        .collect();
    shared.sort_by_key(|(e, _)| e.index());
    let environment = own.or_else(|| shared.first().copied());
    let env = environment.map_or_else(Environment3D::default, |(_, e)| e.clone());
    Gathered3D {
        lighting: Lighting3D {
            directional: lights.directional,
            punctual: lights.punctual,
            ambient: env.ambient_light().unwrap_or([0.0; 3]),
            sky_light: None,
            sky: env.background.sky().map(Into::into),
            fog: env.fog.map(|fog| fog.fog()),
            shadow: None,
        },
        directional: lights.directional_entities,
        directional_layers: lights.directional_layers,
        punctual: lights.reach,
        dropped_directional: lights.dropped_directional,
        dropped_punctual: lights.dropped_punctual,
        broken: lights.broken,
        environment: environment.map(|(e, _)| e),
        unused_environments: if own.is_some() {
            0
        } else {
            shared.len().saturating_sub(1)
        },
        sky_ambient: env.sky_ambient(),
        background: env.background,
        shadow: lights.shadow,
        unshadowed: lights.unshadowed,
        shadow_problems: lights.shadow_problems,
    }
}
