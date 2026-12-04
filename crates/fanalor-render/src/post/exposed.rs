//! How a 3D picture is exposed before its tone curve.

/// The exposure a 3D picture's post pass multiplies its light by:
/// `2^(15 − EV100)`, the EV100 either fixed or read from an eye's adapted
/// exposure on the GPU. A 2D picture is never exposed by it.
#[derive(Debug, Clone, Copy)]
pub struct Exposed<'a> {
    /// The fixed EV100, when `adapted` is `None`.
    pub ev100: f32,
    /// An automatic exposure's latest 1 × 1 target
    /// ([`AdaptedExposure3D::latest`](crate::render3d::AdaptedExposure3D::latest)),
    /// read in place of `ev100`.
    pub adapted: Option<&'a wgpu::TextureView>,
}

impl Exposed<'static> {
    /// Simple units' exposure, EV100 15: the light as stored.
    pub const SIMPLE: Self = Self {
        ev100: crate::render3d::Exposure3D::SIMPLE_EV100,
        adapted: None,
    };
}
