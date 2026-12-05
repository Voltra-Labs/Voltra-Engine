//! What picks a surface pipeline: the shader, the vertex layout, the
//! alpha class, the sides, the winding and the pass.

use super::standard::AlphaMode;
use crate::render3d::winding::Winding;

/// What a surface's alpha does to its pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum AlphaClass {
    /// Written, depth-tested and written.
    #[default]
    Opaque,
    /// Cut out: discarded under the cutoff, or alpha to coverage under
    /// MSAA.
    Mask,
    /// Blended premultiplied, depth-tested, not written.
    Blend,
}

impl AlphaClass {
    /// The class of `mode`.
    pub fn of(mode: AlphaMode) -> Self {
        match mode {
            AlphaMode::Opaque => Self::Opaque,
            AlphaMode::Mask(_) => Self::Mask,
            AlphaMode::Blend => Self::Blend,
        }
    }
}

/// Which pass a surface pipeline draws for: the main colour pass, the
/// shadow map's, and the editor's ID pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SurfacePass {
    /// The camera's colour and depth.
    #[default]
    Main,
    /// A shadow cascade's depth, from the light: no colour, casters in
    /// front of the cascade flattened onto it (`vs_shadow`), an opaque
    /// surface with no fragment stage, a masked one cut out (`fs_cutout`).
    Shadow,
    /// The editor's ID pass (stage 146): each fragment's instance id and
    /// depth into the bank's target — the pick's
    /// [`PICK_FORMAT`](crate::render3d::PICK_FORMAT), or the outline's
    /// [`MASK_FORMAT`](crate::render3d::MASK_FORMAT), the id alone — depth
    /// tested and written whatever the alpha class — an opaque surface
    /// whole (`fs_id`), a masked or blended one where it shows
    /// (`fs_id_cutout`) — so a click picks what is seen.
    Id,
}

/// What a surface pipeline's vertex stage reads. A mesh's own vertices
/// and the instance's placement now; skinned meshes (155) are its later
/// variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SurfaceVertex {
    /// [`Vertex3D`] and [`Instance3D`].
    #[default]
    Plain,
}

/// What picks a surface pipeline, within a bank made for one target
/// format and sample count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceKey {
    /// The shader's revision ([`SurfaceShader::revision`]): the standard
    /// one, or a custom material's.
    pub shader: u64,
    /// What the vertex stage reads.
    pub vertex: SurfaceVertex,
    /// Opaque, masked or blended.
    pub alpha: AlphaClass,
    /// Both faces drawn.
    pub double_sided: bool,
    /// Which way the instances' fronts wind ([`Winding::of`]).
    pub winding: Winding,
    /// The pass drawn for.
    pub pass: SurfacePass,
}
