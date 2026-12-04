//! One 3D camera's shot: the draw list rebuilt and lit, the sky resolved,
//! and the scene handed to the renderer through the camera's look.

use fanalor_jobs::JobPool;
use fanalor_render::render3d::{MeshDraw3D, Scene3D, ShadowCasters3D};
use fanalor_render::{Layer, RenderTarget, Renderer};
use fanalor_scene::camera::Shot3D;
use fanalor_scene::camera3d;
use fanalor_scene::draw3d::PARALLEL_FROM;
use fanalor_scene::MeshInstance3D;

use super::clear::{clear, Picture3D};
use super::{eye_of, from_sky, shadows, Sources3D, World3D};
use fanalor_assets::Meshes;

impl World3D {
    /// Draws `world` through `shot` into `output` — the window for `None`
    /// — and `ui` over it, as `picture` says: an overlay starts transparent
    /// where the camera's clear would have filled it, a render texture is
    /// written in straight alpha. `sources` are the world and the stores
    /// its surfaces draw from, resolved before the frame.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        shot: &Shot3D,
        output: Option<&RenderTarget>,
        picture: Picture3D,
        ui: Layer<'_>,
    ) {
        let world = sources.world;
        let (width, height) = match output {
            Some(target) => (target.width(), target.height()),
            None => {
                let config = renderer.context().config();
                (config.width, config.height)
            }
        };
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let camera = shot.entity;
        let Some(view) = camera3d::view(world, camera, aspect) else {
            return;
        };
        if let Some(problem) = shot.camera.projection.problem() {
            if self.projection_warned.insert((camera, problem)) {
                log::warn!(
                    "the Camera3D on {camera:?} cannot draw as set: {problem}; drawn corrected"
                );
            }
        }
        let mut gathered = self.lighting(world, camera, &view);
        // Asked of the device only when a sun casts, so a project's size
        // past the device's limit is said where a shadow would show it.
        if gathered.shadow.is_some() {
            let asked = self.settings.unwrap_or_default().shadow_resolution;
            gathered.fit_shadow(&view, renderer.shadow_resolution(asked));
        }
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        meshes.upload(renderer.context().device());
        let count = world
            .components::<MeshInstance3D>()
            .map_or(0, |all| all.len());
        let long = count >= PARALLEL_FROM
            || count * gathered.punctual.len() >= fanalor_scene::draw3d::LIGHT_PARALLEL_FROM;
        let jobs = if long {
            Some(
                &*self
                    .jobs
                    .get_or_insert_with(JobPool::with_available_parallelism),
            )
        } else {
            None
        };
        self.list
            .rebuild(world, &view, meshes, sources.materials, jobs);
        let crowded = self.list.light(&gathered, jobs);
        self.warn_crowded(crowded);
        self.list.cast_shadows(gathered.lighting.shadow.as_ref());
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        for draws in [&self.list.draws, &self.list.caster_draws] {
            self.surfaces
                .prepare(renderer, sources.materials, sources.textures, draws);
        }
        // One per mesh, material and winding, not per instance: made each
        // shot, as it borrows this frame's meshes and materials.
        let draws: Vec<MeshDraw3D<'_>> = self
            .list
            .draws
            .iter()
            .filter_map(|draw| {
                Some(MeshDraw3D {
                    mesh: meshes.gpu(draw.mesh)?,
                    material: self.surfaces.get(draw.material)?,
                    instances: draw.instances.clone(),
                    winding: draw.winding,
                })
            })
            .collect();
        let (caster_draws, cascades) = shadows::caster_draws(&self.list, meshes, &self.surfaces);
        // Drawn only by a shot clearing to it (`clear`'s rule).
        let shows = matches!(shot.camera.clear, fanalor_scene::CameraClear::Background)
            && picture != Picture3D::Overlay;
        let resolved = self.skies.resolve(
            renderer,
            &gathered.background,
            (gathered.sky_ambient.is_some(), shows),
            self.settings.unwrap_or_default().radiance_size,
        );
        let environment = resolved.key.as_ref().and_then(|key| self.skies.map(key));
        let (clear, sky) = clear(
            shot.camera.clear,
            picture == Picture3D::Overlay,
            &resolved.background,
            renderer.clear_color,
        );
        let mut lighting = gathered.lighting;
        lighting.sky = sky;
        if let Some(energy) = gathered.sky_ambient {
            from_sky::light_from_sky(
                &mut lighting,
                (&resolved.background, environment),
                energy,
                shot.camera.clear,
                renderer.clear_color,
            );
        }
        let scene = Scene3D {
            lighting,
            view,
            instances: &self.list.instances,
            draws: &draws,
            clear,
            time: sources.time,
            casters: ShadowCasters3D {
                instances: &self.list.casters,
                draws: &caster_draws,
                cascades,
            },
            environment,
        };
        let units = self.settings.unwrap_or_default().light_units;
        let mut look = shot.camera.look(units);
        look.eye = eye_of(camera);
        if units == fanalor_scene::LightUnits::Physical {
            if let Some(problem) = shot.camera.exposure.problem() {
                if self.exposure_warned.insert((camera, problem)) {
                    log::warn!("the Camera3D on {camera:?}: {problem}");
                }
            }
        }
        if picture != Picture3D::Texture {
            self.last_exposed = Some((camera, look.exposure));
        }
        match (output, picture) {
            (Some(target), Picture3D::Texture) => renderer.render_3d_texture(target, &scene, &look),
            (Some(target), _) => renderer.render_3d_into(target, &scene, &look, ui),
            (None, _) => renderer.render_3d(&scene, &look, ui),
        }
    }
}
