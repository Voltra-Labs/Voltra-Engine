//! What the editor's 3D view asks a frame to draw: the world through a
//! camera that is no entity's, a pick under the pointer, the selection's
//! outline.

use fanalor_ecs::Entity;
use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_render::render3d::{Outline3D, Overlay3D};
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::Projection3D;

/// The editor's 3D view, asked for by
/// [`UiFrame::show_view_3d`](crate::UiFrame::show_view_3d): the next frame
/// draws the 3D world through this camera into the viewport, in place of
/// the 2D view. Nothing of it is in the world, so nothing of it is saved.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorView3D {
    /// Where the camera is and which way it looks, down its −Z.
    pub placement: Affine3A,
    /// How it projects; the aspect is the viewport's.
    pub projection: Projection3D,
    /// The preview sun and sky, each where the scene has none of its own.
    pub preview: Preview3D,
    /// The grid and the cascade debug view.
    pub overlay: Overlay3D,
    /// The picks to draw under the pointer this frame — a click and a
    /// drop may come together — each answered a frame or more later
    /// through [`UiFrame::take_picked_3d`](crate::UiFrame::take_picked_3d),
    /// in the order asked; none is dropped unanswered.
    pub picks: Vec<PickRequest3D>,
    /// What to outline, and how.
    pub selection: Selection3D,
    /// A camera whose picture to draw beside the view, for the editor to
    /// show in an inset ([`UiFrame::view_3d_inset`](crate::UiFrame::view_3d_inset));
    /// `None` draws none.
    pub inset: Option<CameraInset3D>,
}

/// A camera's picture the 3D view asks for beside its own: the selected
/// [`Camera3D`](fanalor_scene::Camera3D)'s, as the game would draw it
/// (Unity's camera preview).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraInset3D {
    /// The camera's entity. One with no `Camera3D` — despawned, or the
    /// component removed — draws nothing.
    pub camera: Entity,
    /// The picture's size, pixels: kept within 1 and
    /// [`MAX_INSET`](CameraInset3D::MAX_INSET) a side.
    pub size: (u32, u32),
}

impl CameraInset3D {
    /// The largest inset drawn, pixels a side.
    pub const MAX_INSET: u32 = 1024;
}

/// A pick the editor asks of its 3D view: the ID pass drawn round
/// `pointer`, read back without waiting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickRequest3D {
    /// Where the pointer is, as a share of the view from its top left (0
    /// to 1 across and down) — so a view resized before the pick is drawn
    /// still picks under the pointer.
    pub pointer: Vec2,
    /// What the editor will know the answer by.
    pub tag: u64,
}

/// What a pick found: the entity whose mesh is drawn nearest the pointer
/// (within [`PICK_RADIUS`](fanalor_render::render3d::pick::PICK_RADIUS)
/// pixels) and the world point under it, and the pointer's ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picked3D {
    /// The request's tag.
    pub tag: u64,
    /// The entity picked; `None` over empty space — and when the entity
    /// drawn there was despawned between the pass and the readback.
    pub entity: Option<Entity>,
    /// The point on its surface under the pointer, from the picked depth;
    /// `None` with no entity.
    pub point: Option<Vec3>,
    /// Where the pointer's ray starts: on the near plane, under it.
    pub ray_origin: Vec3,
    /// Which way the ray goes, unit length.
    pub ray_direction: Vec3,
}

/// The entities the 3D view outlines: the primary selection (and what
/// hangs under it) in [`Outline3D::primary`]'s colour, the rest of the
/// selection (and what hangs under it) in [`Outline3D::other`]'s. Empty,
/// nothing is outlined. The colours are the editor's: it hands them in
/// ([`empty`](Self::empty)), as it draws the 2D view's outlines in them.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection3D {
    /// Edged in the primary colour.
    pub primary: Vec<Entity>,
    /// Edged in the other colour.
    pub others: Vec<Entity>,
    /// The edge's colours and width.
    pub outline: Outline3D,
}

impl Selection3D {
    /// Nothing outlined yet, edged as `outline` says once something is.
    pub fn empty(outline: Outline3D) -> Self {
        Self {
            primary: Vec::new(),
            others: Vec::new(),
            outline,
        }
    }

    /// Whether nothing is outlined.
    pub fn is_empty(&self) -> bool {
        self.primary.is_empty() && self.others.is_empty()
    }
}
