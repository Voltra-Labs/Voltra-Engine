//! The editor's ID pass (stage 146): the 3D view's draw list drawn once
//! more, each fragment writing its instance's id and its depth, so a
//! click names what it landed on and where — and the selection's
//! silhouettes, edged into an outline.
//!
//! Two uses of one pipeline family ([`SurfacePass::Id`](super::surface::SurfacePass::Id)):
//! [`PickPass3D`] draws a few pixels round the pointer through a
//! projection cropped to them and reads them back a frame later;
//! [`OutlinePass3D`] draws the selected instances into a mask the size of
//! the view and draws an edge where the mask ends. Both draw the same
//! [`IdScene3D`]: the same meshes, materials and instances as the main
//! pass, so a mesh picks by what it shows — a masked leaf only where it
//! is opaque.

mod ids;
mod outline;
mod pick_pass;
mod scene;
mod window;

pub use outline::{Outline3D, OutlinePass3D};
pub use pick_pass::PickPass3D;
pub use scene::IdScene3D;
pub use window::{unproject, PickPixels, PickTexel, PickWindow, PICK_RADIUS, PICK_SIDE};

/// What the ID pass draws into: an instance's id in red, the fragment's
/// depth's bits in green. One target for both because WebGL2 cannot copy
/// a depth texture to a buffer, and a float colour target needs an
/// extension there; `Rg32Uint` is colour-renderable and copyable on every
/// backend.
pub const PICK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Uint;

/// What an ID pass's pixel holds where nothing was drawn: no instance is
/// id 0.
pub const PICK_NONE: u32 = 0;

/// The shader location of an instance's id: the last of WebGL2's sixteen
/// vertex attributes, leaving 12–14 free after [`Vertex3D`](super::Vertex3D)'s
/// four and [`Instance3D`](super::Instance3D)'s eight for skinning (155).
pub const PICK_ID_LOCATION: u32 = 15;

/// The ID pass's third vertex buffer: one `u32` id an instance, stepped
/// per instance beside [`Instance3D`](super::Instance3D)'s buffer.
pub fn pick_id_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![
        PICK_ID_LOCATION => Uint32,
    ];
    wgpu::VertexBufferLayout {
        array_stride: size_of::<u32>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTRIBUTES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pick_target_renders_and_copies_on_webgl2() {
        // Within what every backend guarantees, WebGL2's GLES 3.0 included:
        // a colour attachment that copies to a buffer, one sample.
        let features = PICK_FORMAT.guaranteed_format_features(wgpu::Features::empty());
        assert!(features
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC));
        assert_eq!(PICK_FORMAT.block_copy_size(None), Some(8));
        // Inside WebGL2's sixteen attributes.
        let limits = wgpu::Limits::downlevel_webgl2_defaults();
        assert!(PICK_ID_LOCATION < limits.max_vertex_attributes);
    }
}
