//! The camera picture the editor's 3D view shows beside itself: the
//! selected `Camera3D`'s shot, drawn as the game draws it into a target
//! egui samples (Unity's camera preview).
//!
//! Drawn after the view, on the frame the layout asked for it, into a
//! target kept while it is asked for and let go the first frame it is
//! not — as the view itself is drawn only while shown. The first frame it
//! is asked for it has no id yet; from the next, it shows what the last
//! frame drew, as the viewport does.

use fanalor_ecs::Entity;
use fanalor_render::{Filter, Layer, RenderTarget, Renderer};
use fanalor_scene::camera::Shot3D;
use fanalor_scene::Camera3D;

use super::{CameraInset3D, Picture3D, Sources3D, World3D};
use crate::ui::{EguiLayer, TextureId};

/// The inset's target, its egui id and the camera it last showed.
#[derive(Default)]
pub(in crate::app) struct Inset3D {
    shown: Option<Shown>,
}

struct Shown {
    target: RenderTarget,
    id: TextureId,
    camera: Option<Entity>,
}

impl std::fmt::Debug for Inset3D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inset3D")
            .field("camera", &self.shown.as_ref().and_then(|s| s.camera))
            .finish()
    }
}

impl Inset3D {
    /// The id, size and camera of the picture last drawn; `None` when it
    /// drew none.
    pub fn shown(&self) -> Option<(TextureId, (u32, u32), Entity)> {
        let shown = self.shown.as_ref()?;
        let camera = shown.camera?;
        Some((
            shown.id,
            (shown.target.width(), shown.target.height()),
            camera,
        ))
    }

    /// The target last drawn into, while it shows a camera.
    pub fn target(&self) -> Option<&RenderTarget> {
        self.shown
            .as_ref()
            .filter(|shown| shown.camera.is_some())
            .map(|shown| &shown.target)
    }

    /// Lets go of the target and its egui id: no inset is asked for.
    pub fn release(&mut self, egui: &mut EguiLayer) {
        if let Some(shown) = self.shown.take() {
            egui.free_view(shown.id);
        }
    }
}

/// `asked`'s size kept within 1 and [`CameraInset3D::MAX_INSET`].
pub(super) fn clamped(asked: &CameraInset3D) -> (u32, u32) {
    let side = |n: u32| n.clamp(1, CameraInset3D::MAX_INSET);
    (side(asked.size.0), side(asked.size.1))
}

impl World3D {
    /// Draws the camera picture `asked` names, if it names one, into the
    /// inset's target — made, or resized, here and handed to `egui` — or
    /// lets the target go when nothing is asked. A camera that has no
    /// `Camera3D` (despawned, the component removed) draws nothing and
    /// shows nothing.
    pub fn draw_inset(
        &mut self,
        renderer: &mut Renderer,
        egui: &mut EguiLayer,
        sources: Sources3D<'_>,
        asked: Option<&CameraInset3D>,
    ) {
        let Some(asked) = asked else {
            self.inset.release(egui);
            return;
        };
        let (width, height) = clamped(asked);
        let device = renderer.context().device().clone();
        let format = renderer.context().format();
        let mut shown = match self.inset.shown.take() {
            Some(mut shown) => {
                if shown.target.resize(&device, width, height) {
                    egui.update_view(&device, shown.id, shown.target.raw_view(), Filter::Linear);
                }
                shown
            }
            None => {
                let target = RenderTarget::new(
                    &device,
                    "camera-inset",
                    format,
                    width,
                    height,
                    Filter::Linear,
                );
                let id = egui.register_view(&device, target.raw_view(), Filter::Linear);
                Shown {
                    target,
                    id,
                    camera: None,
                }
            }
        };
        shown.camera = None;
        if let Some(camera) = sources.world.get::<Camera3D>(asked.camera).copied() {
            let shot = Shot3D {
                entity: asked.camera,
                camera,
                target: None,
            };
            self.draw(
                renderer,
                sources,
                &shot,
                Some(&shown.target),
                Picture3D::Opaque,
                Layer::EMPTY,
            );
            shown.camera = Some(asked.camera);
        }
        self.inset.shown = Some(shown);
    }
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;

    use super::*;

    #[test]
    fn the_size_asked_for_is_kept_within_bounds() {
        let camera = World::new().spawn();
        let asked = |size| CameraInset3D { camera, size };
        assert_eq!(clamped(&asked((320, 180))), (320, 180));
        assert_eq!(clamped(&asked((0, 99_999))), (1, CameraInset3D::MAX_INSET));
    }

    #[test]
    fn nothing_is_shown_before_anything_is_drawn() {
        let inset = Inset3D::default();
        assert!(inset.shown().is_none());
        assert!(inset.target().is_none());
    }
}
