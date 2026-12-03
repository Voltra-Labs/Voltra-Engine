//! Drawing one 3D shot: its camera's view of the world culled into the
//! draw list, lit, shadowed, through its curve into its target.

use fanalor_assets::{Materials, Meshes, Textures};
use fanalor_ecs::World;
use fanalor_jobs::JobPool;
use fanalor_render::render3d::{MeshDraw3D, Scene3D, ShadowCasters3D};
use fanalor_render::{Layer, RenderTarget, Renderer};
use fanalor_scene::camera::Shot3D;
use fanalor_scene::camera3d;
use fanalor_scene::draw3d::PARALLEL_FROM;
use fanalor_scene::MeshInstance3D;

use super::{clear, shadows, Picture3D, World3D};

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
        let (clear, sky) = clear(
            shot.camera.clear,
            picture == Picture3D::Overlay,
            &gathered.background,
            renderer.clear_color,
        );
        let mut lighting = gathered.lighting;
        lighting.sky = sky.map(Into::into);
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
            environment: None,
        };
        let look = shot.camera.look();
        match (output, picture) {
            (Some(target), Picture3D::Texture) => renderer.render_3d_texture(target, &scene, &look),
            (Some(target), _) => renderer.render_3d_into(target, &scene, &look, ui),
            (None, _) => renderer.render_3d(&scene, &look, ui),
        }
    }
}

/// What a 3D shot draws from: the world, and the asset stores its
/// surfaces read — both resolved before the frame.
#[derive(Clone, Copy)]
pub(in crate::app) struct Sources3D<'a> {
    /// The world drawn.
    pub world: &'a World,
    /// The images surfaces sample.
    pub textures: &'a Textures,
    /// The surface materials; `None` before the asset root is known.
    pub materials: Option<&'a Materials>,
    /// What a surface's `in.time` reads: [`shader_seconds`] of the loop's
    /// clock.
    pub time: f32,
}

/// The loop's clock as a surface shader reads it: wrapped at an hour
/// ([`FrameUniform3D::TIME_WRAP`](fanalor_render::render3d::FrameUniform3D::TIME_WRAP))
/// in `f64` first, so the `f32` keeps a quarter of a millisecond however
/// long the game has been open.
pub(in crate::app) fn shader_seconds(elapsed: f64) -> f32 {
    let wrap = f64::from(fanalor_render::render3d::FrameUniform3D::TIME_WRAP);
    elapsed.rem_euclid(wrap) as f32
}
