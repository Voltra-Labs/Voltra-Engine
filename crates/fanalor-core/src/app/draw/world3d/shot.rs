//! Drawing one 3D shot: a camera's view of the world — an entity's, or
//! the editor's — culled into the draw list, lit, shadowed, through its
//! curve into its target.

use fanalor_assets::Meshes;
use fanalor_ecs::Entity;
use fanalor_jobs::JobPool;
use fanalor_render::render3d::{Look3D, MeshDraw3D, Overlay3D, Scene3D, ShadowCasters3D, View3D};
use fanalor_render::{Layer, RenderTarget, Renderer};
use fanalor_scene::camera::Shot3D;
use fanalor_scene::camera3d;
use fanalor_scene::draw3d::PARALLEL_FROM;
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::{CameraClear, LightUnits, MeshInstance3D};

use super::clear::clear;
use super::{eye_of, from_sky, shadows, EditorView3D, Picture3D, Sources3D, World3D};

/// The eye the editor's 3D view adapts its automatic exposure as: none a
/// camera entity's [`eye_of`] answers, so the view and the game's camera
/// adapt apart.
const EDITOR_EYE: u64 = u64::MAX;

/// What a shot is drawn through: a camera entity's view, or the editor's.
struct Eye3D<'a> {
    /// The camera entity, `None` for the editor's view.
    camera: Option<Entity>,
    /// The editor's view, whose pick and outline follow its picture.
    editor: Option<&'a EditorView3D>,
    view: View3D,
    clear: CameraClear,
    look: Look3D,
    preview: Preview3D,
    overlay: Overlay3D,
}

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
        let units = self.settings.unwrap_or_default().light_units;
        let mut look = shot.camera.look(units);
        look.eye = eye_of(camera);
        if units == LightUnits::Physical {
            if let Some(problem) = shot.camera.exposure.problem() {
                if self.exposure_warned.insert((camera, problem)) {
                    log::warn!("the Camera3D on {camera:?}: {problem}");
                }
            }
        }
        if picture != Picture3D::Texture {
            self.last_exposed = Some((camera, look.exposure));
        }
        let eye = Eye3D {
            camera: Some(camera),
            editor: None,
            view,
            clear: shot.camera.clear,
            look,
            preview: Preview3D::OFF,
            overlay: Overlay3D::NONE,
        };
        self.draw_eye(renderer, sources, &eye, output, picture, ui);
    }

    /// Draws the editor's 3D view of `sources.world` into `output`, opaque
    /// and with nothing over it: through `asked`'s camera at the target's
    /// aspect, lit by its preview where it has one, with its overlay, the
    /// world's background behind, through the scene's active 3D camera's
    /// curve and grade (the default's with none), so the view looks as the
    /// game will. The selection's outline over it, and the pick it asks
    /// for drawn after it from the same draw list.
    pub fn draw_view(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        asked: &EditorView3D,
        output: &RenderTarget,
    ) {
        let aspect = output.width().max(1) as f32 / output.height().max(1) as f32;
        let world = sources.world;
        let units = self.settings.unwrap_or_default().light_units;
        let mut look = camera3d::active(world)
            .and_then(|e| world.get::<fanalor_scene::Camera3D>(e))
            .map_or_else(Look3D::default, |camera| camera.look(units));
        look.eye = EDITOR_EYE;
        let eye = Eye3D {
            camera: None,
            editor: Some(asked),
            view: asked.projection.view(asked.placement, aspect),
            clear: CameraClear::Background,
            look,
            preview: asked.preview,
            overlay: asked.overlay,
        };
        self.draw_eye(
            renderer,
            sources,
            &eye,
            Some(output),
            Picture3D::Opaque,
            Layer::EMPTY,
        );
    }

    /// Draws `sources.world` through `eye` into `output`, as
    /// [`draw`](Self::draw) says.
    fn draw_eye(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        eye: &Eye3D<'_>,
        output: Option<&RenderTarget>,
        picture: Picture3D,
        ui: Layer<'_>,
    ) {
        let world = sources.world;
        let view = eye.view;
        let mut gathered = self
            .lighting(world, eye.camera, &view)
            .with_preview(eye.preview);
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
        let shows = matches!(eye.clear, CameraClear::Background) && picture != Picture3D::Overlay;
        let resolved = self.skies.resolve(
            renderer,
            &gathered.background,
            (gathered.sky_ambient.is_some(), shows),
            self.settings.unwrap_or_default().radiance_size,
        );
        let environment = resolved.key.as_ref().and_then(|key| self.skies.map(key));
        let (clear, sky) = clear(
            eye.clear,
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
                eye.clear,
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
            overlay: eye.overlay,
        };
        let look = eye.look;
        match (output, picture) {
            (Some(target), Picture3D::Texture) => renderer.render_3d_texture(target, &scene, &look),
            (Some(target), _) => renderer.render_3d_into(target, &scene, &look, ui),
            (None, _) => renderer.render_3d(&scene, &look, ui),
        }
        if let (Some(asked), Some(target)) = (eye.editor, output) {
            self.picker.after_view(
                renderer,
                target,
                (&view, sources.time),
                (&self.list.instances, &self.list.entities),
                &draws,
                &asked.selection,
            );
        }
    }
}
