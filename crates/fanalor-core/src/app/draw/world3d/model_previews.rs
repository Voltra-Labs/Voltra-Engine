//! glTF models drawn offscreen, framed whole, for the asset browser's
//! thumbnails — as `previews.rs` draws a material on a sphere.
//!
//! A panel asks during the layout ([`UiFrame::model_preview`]); after it,
//! each model asked for is loaded (its parts into the stores, as an
//! instance's would be) and drawn — again only when a model was reloaded
//! since — into a target egui samples. The first frame a preview is asked
//! for it has no id yet.
//!
//! [`UiFrame::model_preview`]: crate::UiFrame::model_preview

use std::collections::HashMap;

use fanalor_assets::{AssetPath, Material, Materials, Meshes, ModelSinks, Models, Textures};
use fanalor_render::glam::{Affine3A, Mat3, Quat, Vec3};
use fanalor_render::render3d::{
    Aabb3, Instance3D, Look3D, MeshDraw3D, Scene3D, ShadowCasters3D, StandardSurface,
    SurfaceMaterial3D, SurfaceTextures, View3D, Winding,
};
use fanalor_render::{wgpu, Filter, Layer, RenderTarget, Renderer};

use super::previews::{preview_lighting, KEEP_DRAWS, MAX_PREVIEW};
use super::surfaces::{gpu_material, images};
use crate::ui::TextureId;

/// The vertical field of view a model is framed with.
const FOV_Y_DEGREES: f32 = 30.0;

/// A preview's target, its egui id and the reload count it last drew at.
struct Shown {
    target: RenderTarget,
    id: TextureId,
    drawn: Option<u64>,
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
    /// How many times a model has been reloaded: a preview drawn at an
    /// older count is drawn again.
    pub generation: u64,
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

    /// Draws every preview asked for since the last call that is new or
    /// older than the last reload, giving each new one the id `register`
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
            generation,
        } = stores;
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        let format = renderer.context().format();
        let mut drawn = 0;
        for (key, size, path) in std::mem::take(&mut self.requests) {
            let shown = self.shown.entry((key, size)).or_insert_with(|| {
                let target =
                    RenderTarget::new(&device, "model-preview", format, size, size, Filter::Linear);
                let id = register(&target);
                Shown {
                    target,
                    id,
                    drawn: None,
                    asked: now,
                }
            });
            if shown.drawn == Some(generation) {
                continue;
            }
            let mut sinks = ModelSinks {
                meshes: &mut *meshes,
                materials: &mut *materials,
                textures: &mut *textures,
                device: &device,
                queue: &queue,
            };
            let handle = models.load(&path, &mut sinks);
            meshes.upload(&device);
            let Some(model) = models.get(handle) else {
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
            };
            renderer.render_3d_into(&shown.target, &scene, &Look3D::default(), Layer::EMPTY);
            shown.drawn = Some(generation);
            drawn += 1;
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

/// A view seeing all of `bounds` from the front, above and to the right;
/// a unit box at the origin when there is nothing to frame.
fn framing(bounds: Option<Aabb3>) -> View3D {
    let bounds = bounds
        .filter(Aabb3::is_finite)
        .unwrap_or_else(|| Aabb3::new(Vec3::splat(-0.5), Vec3::splat(0.5)));
    let centre = bounds.center();
    let radius = bounds.half_extents().length().max(1e-3);
    let fov = FOV_Y_DEGREES.to_radians();
    let distance = radius / (fov * 0.5).sin() * 1.05;
    let eye = centre + Vec3::new(1.0, 0.8, 1.6).normalize() * distance;
    // Looking down its −Z at the centre, +Y up: never along Y, as the
    // direction above is fixed off it.
    let forward = (centre - eye).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let placement = Affine3A::from_mat3_translation(Mat3::from_cols(right, up, -forward), eye);
    View3D::perspective(
        placement,
        fov,
        1.0,
        (distance - radius * 1.5).max(distance * 0.01),
        Some(distance + radius * 1.5),
    )
}

#[cfg(test)]
mod tests;
