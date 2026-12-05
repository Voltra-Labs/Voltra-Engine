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
pub use pick_pass::PickLost;
pub use pick_pass::PickPass3D;
pub use scene::IdScene3D;
pub use window::{unproject, PickPixels, PickTexel, PickWindow, PICK_RADIUS, PICK_SIDE};

/// What the pick draws into and reads back: an instance's id in red, the
/// fragment's depth's bits in green, blue and alpha unused. One target
/// for both because WebGL2 cannot copy a depth texture to a buffer, and a
/// float colour target needs an extension there. Four channels because
/// GLES 3.0 and WebGL2 guarantee `glReadPixels` of an unsigned integer
/// buffer only as `RGBA_INTEGER` / `UNSIGNED_INT`, and wgpu's GL backend
/// reads `Rgba32Uint` that way — `Rg32Uint` it reads as `RG_INTEGER`,
/// which a driver may refuse.
pub const PICK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Uint;

/// What the selection outline's mask is drawn into: only the id, which is
/// [`Outline3D::PRIMARY`] or [`Outline3D::OTHER`]; never read back, only
/// sampled by the edge pass, so one byte a pixel is enough.
pub const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Uint;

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
    fn the_pick_target_reads_back_as_gles_guarantees() {
        // GLES 3.0 §4.3.2 (and WebGL2, which follows it): an unsigned
        // integer colour buffer is read back for certain only as
        // `RGBA_INTEGER` / `UNSIGNED_INT`. wgpu's GL backend
        // (`wgpu-hal` gles/conv.rs) reads an unsigned integer format as
        // `RGBA_INTEGER` only when it has four channels, and as
        // `UNSIGNED_INT` only when they are 32 bits each: `Rgba32Uint`.
        assert_eq!(PICK_FORMAT.components(), 4, "RGBA_INTEGER, not RG_INTEGER");
        assert_eq!(
            PICK_FORMAT.sample_type(None, None),
            Some(wgpu::TextureSampleType::Uint),
            "an integer format"
        );
        assert_eq!(
            PICK_FORMAT.block_copy_size(None),
            Some(16),
            "UNSIGNED_INT: 32 bits a channel"
        );
        // And it renders and copies on WebGPU too.
        let features = PICK_FORMAT.guaranteed_format_features(wgpu::Features::empty());
        assert!(features
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC));
        // The mask is drawn and sampled, never read back.
        let mask = MASK_FORMAT.guaranteed_format_features(wgpu::Features::empty());
        assert!(mask.allowed_usages.contains(
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
        ));
        assert!(Outline3D::PRIMARY <= u32::from(u8::MAX), "ids fit the mask");
        // Inside WebGL2's sixteen attributes.
        let limits = wgpu::Limits::downlevel_webgl2_defaults();
        assert!(PICK_ID_LOCATION < limits.max_vertex_attributes);
    }
}
