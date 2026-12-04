//! A 3D camera's shot: the world's meshes culled and grouped into the
//! depth pass, each through its surface material and lit by the world's
//! lights that matter most to it — one sun's shadow cast by what reaches
//! its cascades — the sky behind, the fog between, through
//! the camera's curve and grade, into the window or a picture — the HUD
//! over it when it is the frame's only screen shot.

use std::collections::HashSet;
use std::path::Path;

use fanalor_assets::{Materials, Meshes, Textures};
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::{wgpu, RenderTarget, Renderer};
use fanalor_scene::camera::FrameShots;
use fanalor_scene::{DrawList3D, MeshInstance3D};

use super::render_settings::{self, RenderSettings, DEFAULT_RENDER_SETTINGS};

mod clear;
mod from_sky;
mod lights;
mod previews;
mod readout;
mod shadows;
mod shot;
mod skies;
mod sky_key;
mod sources;
mod surfaces;

pub(in crate::app) use clear::Picture3D;
pub(in crate::app) use previews::SurfacePreviews;
pub use readout::ExposureReadout;
use skies::Skies;
pub(in crate::app) use sources::{shader_seconds, Sources3D};
use surfaces::Surfaces;

/// What drawing the 3D world keeps from frame to frame.
#[derive(Debug, Default)]
pub(in crate::app) struct World3D {
    /// Every mesh by handle; made with the first 3D frame.
    meshes: Option<Meshes>,
    /// Last shot's draw list, rebuilt in place for each.
    list: DrawList3D,
    /// Threads to cull a long list across; made with the first long one.
    jobs: Option<JobPool>,
    /// `default.render.ron`, read with the first 3D frame.
    settings: Option<RenderSettings>,
    /// The cameras whose projection problem was said, and which: once per
    /// camera and problem this session.
    projection_warned: HashSet<(Entity, &'static str)>,
    /// The texture cameras said to draw with a texture's last frame.
    cycle_warned: HashSet<Entity>,
    /// The frame's surface materials on the GPU.
    surfaces: Surfaces,
    /// The panoramas environments name and the maps lit by.
    skies: Skies,
    /// What has been said about the lights, once each: a light that cannot
    /// light, lights past the caps, environments past the one used.
    light_warned: HashSet<(Entity, &'static str)>,
    /// Whether meshes reached by more lights than one is lit by were said.
    crowded_warned: bool,
    /// Materials drawn on spheres for the editor.
    pub previews: SurfacePreviews,
    /// Render textures named as a surface's image, said once each.
    image_warned: HashSet<fanalor_assets::AssetPath>,
    /// Whether the editor's game view asked, during the last layout, to
    /// show the game's whole frame.
    pub game_view: bool,
    /// How long the last frame advanced, in seconds: how far an automatic
    /// exposure adapts when it is drawn.
    pub frame_seconds: f32,
    /// The cameras whose exposure problem was said, and which.
    exposure_warned: HashSet<(Entity, &'static str)>,
    /// The screen camera last drawn: its entity and its exposure, for a
    /// readout.
    pub last_exposed: Option<(Entity, fanalor_render::render3d::Exposure3D)>,
}

impl World3D {
    /// What a 3D physics step reads from the frame's side: the meshes — a
    /// mesh collider's triangles come from the store the frame draws from,
    /// made now if nothing has asked yet, headless included — and, for a
    /// step `big` enough to spread, the same pool the draw list is
    /// culled across, made now if no frame has made it, so the engine keeps
    /// one set of threads for 3D rather than one per subsystem.
    pub fn physics_inputs(&mut self, big: bool) -> (&Meshes, Option<&JobPool>) {
        if big {
            self.jobs
                .get_or_insert_with(JobPool::with_available_parallelism);
        }
        (
            self.meshes.get_or_insert_with(Meshes::new),
            self.jobs.as_ref().filter(|_| big),
        )
    }

    /// Reads `default.render.ron` under `root` the first time a frame has a
    /// 3D camera, and hands the renderer its MSAA (the shadow resolution
    /// and the sky cube's size are read by each shot); starts the frame's
    /// skies, read from `root`.
    pub fn prepare(&mut self, renderer: &mut Renderer, root: &Path) {
        let settings = *self
            .settings
            .get_or_insert_with(|| render_settings::read_render_settings(root));
        renderer.set_msaa(settings.msaa);
        renderer.set_exposure_seconds(self.frame_seconds);
        self.skies.tick(root);
    }

    /// Reads `path` again if it is a panorama a sky was drawn from — the
    /// next frame makes its light again; whether it is a panorama file.
    pub fn reload_panorama(&mut self, path: &fanalor_assets::AssetPath) -> bool {
        self.skies.reload(path)
    }

    /// Draws the material previews the layout asked for: see
    /// [`SurfacePreviews::draw`].
    pub fn draw_previews(
        &mut self,
        renderer: &mut Renderer,
        egui: &mut crate::ui::EguiLayer,
        textures: &mut Textures,
    ) {
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        let device = renderer.context().device().clone();
        let mut freed = Vec::new();
        self.previews.draw(
            renderer,
            textures,
            meshes,
            &mut |target: &RenderTarget| {
                egui.register_view(&device, target.raw_view(), fanalor_render::Filter::Linear)
            },
            &mut |id| freed.push(id),
        );
        for id in freed {
            egui.free_view(id);
        }
    }

    /// Loads every mesh's surface material and the images it names: see
    /// [`fanalor_scene::mesh_instance3d::resolve_world`].
    pub fn resolve_surfaces(
        &mut self,
        world: &World,
        materials: &mut Materials,
        textures: &mut Textures,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        if world.components::<MeshInstance3D>().is_none() {
            return;
        }
        fanalor_scene::mesh_instance3d::resolve_world(
            world,
            materials,
            textures,
            device,
            queue,
            &mut self.image_warned,
        );
    }

    /// Reads the settings again if `path` is their file and they were read
    /// before; whether it was the file.
    pub fn reload_settings(&mut self, path: &fanalor_assets::AssetPath, root: &Path) -> bool {
        if path.as_str() != DEFAULT_RENDER_SETTINGS {
            return false;
        }
        if self.settings.is_some() {
            self.settings = Some(render_settings::read_render_settings(root));
            log::info!("reloaded {DEFAULT_RENDER_SETTINGS}");
        }
        true
    }

    /// Says, once per camera this session, which texture shots draw before
    /// a camera filling a texture their world may show: `frame`'s cycle.
    /// "May": the order is decided by what the world's sprites name, not by
    /// what each camera's view takes in.
    pub fn warn_cycles(&mut self, frame: &FrameShots) {
        for &camera in &frame.cycle {
            if self.cycle_warned.insert(camera) {
                log::warn!(
                    "the camera on {camera:?} draws into a render texture a sprite of its \
                     world may show, and so does another camera: it draws first, and if \
                     it sees that sprite, it sees the other texture's last frame"
                );
            }
        }
    }
}

/// The eye an automatic exposure adapts for `camera`: its index and
/// generation, so a respawned camera starts over.
pub(in crate::app) fn eye_of(camera: Entity) -> u64 {
    u64::from(camera.generation()) << 32 | u64::from(camera.index())
}
