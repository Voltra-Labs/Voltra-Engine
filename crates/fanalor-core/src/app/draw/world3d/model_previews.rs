//! glTF models drawn offscreen, framed whole, for the asset browser's
//! thumbnails — as `previews.rs` draws a material on a sphere.
//!
//! A panel asks during the layout ([`UiFrame::model_preview`]); after it,
//! models asked for are loaded (their parts into the stores, as an
//! instance's would be) and drawn into a target egui samples — at most
//! [`DRAWS_PER_FRAME`] a frame, so opening a folder of models spreads its
//! parsing over frames instead of stalling one. The first frame a preview
//! is asked for it has no id yet; until drawn it shows its badge.
//!
//! **A thumbnail is drawn again when one of its files changes**
//! ([`ModelPreviews::file_changed`]): the model or a buffer it read, each
//! preview knowing its own — one model's re-export does not redraw every
//! other's.
//!
//! **A model loaded only for its thumbnail is let go once drawn**: its
//! triangles leave the meshes, as a scene change lets go of a model no
//! instance names. One a scene also names stays, the scene's.
//!
//! [`UiFrame::model_preview`]: crate::UiFrame::model_preview

use std::collections::HashMap;

use fanalor_assets::{AssetPath, Material, Materials, Meshes, ModelSinks, Models, Textures};
use fanalor_render::glam::{Affine3A, Quat, Vec3};
use fanalor_render::render3d::{
    Aabb3, Instance3D, Look3D, MeshDraw3D, Scene3D, ShadowCasters3D, StandardSurface,
    SurfaceMaterial3D, SurfaceTextures, Winding,
};
use fanalor_render::{wgpu, Filter, Layer, RenderTarget, Renderer};

use super::previews::{preview_lighting, KEEP_DRAWS, MAX_PREVIEW};
use super::surfaces::{gpu_material, images};
use crate::ui::TextureId;
use framing::framing;

/// The most thumbnails drawn in one frame: each may parse a model.
pub(in crate::app) const DRAWS_PER_FRAME: usize = 2;

/// A preview's target, its egui id, the files it was drawn from, and
/// whether it is current.
struct Shown {
    target: RenderTarget,
    id: TextureId,
    /// The model and every file beside it that it read, as last drawn.
    files: Vec<AssetPath>,
    drawn: bool,
    asked: u64,
}

/// The model previews asked for and those drawn.
#[derive(Default)]
pub(in crate::app) struct ModelPreviews {
    requests: Vec<(String, u32, AssetPath)>,
    shown: HashMap<(String, u32), Shown>,
    draws: u64,
}

impl std::fmt::Debug for ModelPreviews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelPreviews")
            .field("requests", &self.requests.len())
            .field("shown", &self.shown.len())
            .finish()
    }
}

/// What drawing a model's preview reads and fills: the models, and the
/// stores their parts go into.
pub(in crate::app) struct ModelStores<'a> {
    pub models: &'a mut Models,
    pub meshes: &'a mut Meshes,
    pub materials: &'a mut Materials,
    pub textures: &'a mut Textures,
}

impl ModelPreviews {
    /// Asks for `model` drawn under `key` at `size` pixels a side this
    /// frame; the id to show it by, from the second frame it is asked.
    pub fn ask(&mut self, key: &str, size: u32, model: &AssetPath) -> Option<TextureId> {
        let size = size.clamp(1, MAX_PREVIEW);
        let draws = self.draws;
        let id = self.shown.get_mut(&(key.to_owned(), size)).map(|s| {
            s.asked = draws;
            s.id
        });
        if !self.requests.iter().any(|r| r.0 == key && r.1 == size) {
            self.requests.push((key.to_owned(), size, model.clone()));
        }
        id
    }

    /// The file at `path` changed: every preview drawn from it — the model
    /// itself, or a buffer it read — is drawn again when next asked for.
    pub fn file_changed(&mut self, path: &AssetPath) {
        for shown in self.shown.values_mut() {
            if shown.files.contains(path) {
                shown.drawn = false;
            }
        }
    }

    /// Draws previews asked for since the last call that are new or whose
    /// files changed — at most [`DRAWS_PER_FRAME`]; the rest wait for a
    /// later call, asked again — giving each new one the id `register`
    /// makes; one not asked for in [`KEEP_DRAWS`] calls is let go through
    /// `free`. Answers how many it drew.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        stores: ModelStores<'_>,
        register: &mut dyn FnMut(&RenderTarget) -> TextureId,
        free: &mut dyn FnMut(TextureId),
    ) -> usize {
        let now = self.draws;
        self.draws += 1;
        self.shown.retain(|_, shown| {
            let kept = shown.asked + KEEP_DRAWS >= now;
            if !kept {
                free(shown.id);
            }
            kept
        });
        if self.requests.is_empty() {
            return 0;
        }
        let ModelStores {
            models,
            meshes,
            materials,
            textures,
        } = stores;
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        let format = renderer.context().format();
        let mut drawn = 0;
        for (key, size, path) in std::mem::take(&mut self.requests) {
            if self
                .shown
                .get(&(key.clone(), size))
                .is_some_and(|shown| shown.drawn)
            {
                continue;
            }
            if drawn == DRAWS_PER_FRAME {
                // Asked again next frame by the panel showing it.
                continue;
            }
            let shown = self.shown.entry((key, size)).or_insert_with(|| {
                let target =
                    RenderTarget::new(&device, "model-preview", format, size, size, Filter::Linear);
                let id = register(&target);
                Shown {
                    target,
                    id,
                    files: Vec::new(),
                    drawn: false,
                    asked: now,
                }
            });
            // A model a scene holds stays; one loaded here goes once drawn.
            let borrowed = models.by_path_handle(&path).is_none();
            let mut sinks = ModelSinks {
                meshes: &mut *meshes,
                materials: &mut *materials,
                textures: &mut *textures,
                device: &device,
                queue: &queue,
            };
            let handle = models.load(&path, &mut sinks);
            meshes.upload(&device);
            shown.files = std::iter::once(path.clone())
                .chain(models.dependencies_of(&path).iter().cloned())
                .collect();
            shown.drawn = true;
            drawn += 1;
            let Some(model) = models.get(handle) else {
                if borrowed {
                    models.unload(&path, meshes);
                }
                continue;
            };
            let parts = placed_parts(model);
            let mut gpu_materials: Vec<SurfaceMaterial3D> = Vec::with_capacity(parts.len());
            let mut instances = Vec::with_capacity(parts.len());
            let mut bounds: Option<Aabb3> = None;
            for (world, mesh, material) in &parts {
                let (Some(box_), Ok(instance)) =
                    (meshes.bounds(*mesh), Instance3D::new(*world, [1.0; 4]))
                else {
                    continue;
                };
                let placed = box_.transformed(world);
                bounds = Some(match bounds {
                    Some(b) => Aabb3::new(b.min.min(placed.min), b.max.max(placed.max)),
                    None => placed,
                });
                let source = material
                    .as_ref()
                    .and_then(|p| materials.by_path_handle(p))
                    .and_then(|h| materials.get(h))
                    .and_then(Material::surface)
                    .cloned();
                let gpu = match source {
                    Some(source) => {
                        for image in source.textures.iter() {
                            textures.load(&device, &queue, image);
                        }
                        gpu_material(renderer, &source, &images(textures, &source.textures))
                    }
                    None => {
                        renderer.surface_material(&StandardSurface::DEFAULT, &SurfaceTextures::NONE)
                    }
                };
                gpu_materials.push(gpu);
                instances.push((instance, *mesh, Winding::of(world)));
            }
            let instance_data: Vec<Instance3D> = instances.iter().map(|i| i.0).collect();
            let draws: Vec<MeshDraw3D<'_>> = instances
                .iter()
                .zip(&gpu_materials)
                .enumerate()
                .filter_map(|(n, ((_, mesh, winding), material))| {
                    Some(MeshDraw3D {
                        mesh: meshes.gpu(*mesh)?,
                        material,
                        instances: n as u32..n as u32 + 1,
                        winding: *winding,
                    })
                })
                .collect();
            let scene = Scene3D {
                view: framing(bounds),
                instances: &instance_data,
                draws: &draws,
                clear: wgpu::Color::TRANSPARENT,
                lighting: preview_lighting(),
                time: 0.0,
                casters: ShadowCasters3D::NONE,
                environment: None,
                overlay: fanalor_render::render3d::Overlay3D::NONE,
            };
            renderer.render_3d_into(&shown.target, &scene, &Look3D::default(), Layer::EMPTY);
            if borrowed {
                models.unload(&path, meshes);
            }
        }
        drawn
    }
}

/// Every primitive of `model` with the world matrix its node composes to
/// from the model's roots, its mesh and its material's path. Each node
/// once, however a file lists it.
fn placed_parts(
    model: &fanalor_assets::ModelAsset,
) -> Vec<(
    Affine3A,
    fanalor_assets::Handle<fanalor_render::render3d::Mesh3D>,
    Option<AssetPath>,
)> {
    let mut parts = Vec::new();
    let mut seen = vec![false; model.nodes.len()];
    let mut stack: Vec<(usize, Affine3A)> = model
        .roots
        .iter()
        .map(|&root| (root, Affine3A::IDENTITY))
        .collect();
    while let Some((index, parent)) = stack.pop() {
        let Some(node) = model.nodes.get(index) else {
            continue;
        };
        if std::mem::replace(&mut seen[index], true) {
            continue;
        }
        let world = parent
            * Affine3A::from_scale_rotation_translation(
                Vec3::from_array(node.scale),
                Quat::from_array(node.rotation).normalize(),
                Vec3::from_array(node.translation),
            );
        if let Some(mesh) = node.mesh.and_then(|m| model.meshes.get(m)) {
            for primitive in &mesh.primitives {
                parts.push((world, primitive.mesh, primitive.material.clone()));
            }
        }
        stack.extend(node.children.iter().map(|&child| (child, world)));
    }
    parts
}

mod framing;

#[cfg(test)]
mod tests;
