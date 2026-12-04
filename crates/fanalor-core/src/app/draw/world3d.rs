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
mod editor_view;
mod inset;
mod lights;
mod outline;
mod picking;
mod previews;
mod shadows;
mod shot;
mod surfaces;

use clear::clear;
pub(in crate::app) use clear::Picture3D;
pub use editor_view::{CameraInset3D, EditorView3D, PickRequest3D, Picked3D, Selection3D};
pub(in crate::app) use inset::Inset3D;
pub(in crate::app) use picking::Picker3D;
pub(in crate::app) use previews::SurfacePreviews;
pub(in crate::app) use shot::{shader_seconds, Sources3D};
use surfaces::Surfaces;

/// What drawing the 3D world keeps from frame to frame.
#[derive(Debug, Default)]
pub(in crate::app) struct World3D {
    /// Every mesh by handle; made with the first 3D frame.
    pub meshes: Option<Meshes>,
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
    /// What has been said about the lights, once each: a light that cannot
    /// light, lights past the caps, environments past the one used.
    light_warned: HashSet<(Option<Entity>, &'static str)>,
    /// Whether meshes reached by more lights than one is lit by were said.
    crowded_warned: bool,
    /// Materials drawn on spheres for the editor.
    pub previews: SurfacePreviews,
    /// Render textures named as a surface's image, said once each.
    image_warned: HashSet<fanalor_assets::AssetPath>,
    /// Whether the editor's game view asked, during the last layout, to
    /// show the game's whole frame.
    pub game_view: bool,
    /// The editor's 3D view, if the last layout asked for it.
    pub editor_view: Option<EditorView3D>,
    /// The editor view's picks and selection outline.
    pub picker: Picker3D,
    /// The camera picture the editor view asked for beside it.
    pub inset: Inset3D,
}

impl World3D {
    /// Reads `default.render.ron` under `root` the first time a frame has a
    /// 3D camera, and hands the renderer its MSAA (the shadow resolution is
    /// read by each shot).
    pub fn prepare(&mut self, renderer: &mut Renderer, root: &Path) {
        let settings = *self
            .settings
            .get_or_insert_with(|| render_settings::read(root));
        renderer.set_msaa(settings.msaa);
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
            self.settings = Some(render_settings::read(root));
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
