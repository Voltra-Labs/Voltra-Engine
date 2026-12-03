//! What the editor's 3D view asks a frame to draw: the world through a
//! camera that is no entity's.

use fanalor_render::glam::Affine3A;
use fanalor_render::render3d::Overlay3D;
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::Projection3D;

/// The editor's 3D view, asked for by
/// [`UiFrame::show_view_3d`](crate::UiFrame::show_view_3d): the next frame
/// draws the 3D world through this camera into the viewport, in place of
/// the 2D view. Nothing of it is in the world, so nothing of it is saved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorView3D {
    /// Where the camera is and which way it looks, down its −Z.
    pub placement: Affine3A,
    /// How it projects; the aspect is the viewport's.
    pub projection: Projection3D,
    /// The preview sun and sky, each where the scene has none of its own.
    pub preview: Preview3D,
    /// The grid and the cascade debug view.
    pub overlay: Overlay3D,
}
