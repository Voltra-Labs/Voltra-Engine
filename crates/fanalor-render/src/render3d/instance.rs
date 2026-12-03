//! One drawn copy of a mesh, as the GPU reads it: its placement, tint and
//! the lights that reach it.

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Mat3};

use super::lighting::LightList3D;
use super::winding::Winding;

/// Per-instance data of an instanced 3D draw: 124 bytes, eight attributes.
///
/// The model matrix as an affine `3×vec4` (rows: the 3×3 part and the
/// translation in `w`), its normal matrix — the cofactor matrix, which
/// keeps normals at right angles to a surface under non-uniform scale and
/// is defined for a flattened model too — as another `3×vec4`, a linear
/// RGBA tint, and its [`LightList3D`] as one `Uint32x3`: eight `u8`
/// point and spot light indices in two words, the directional lights'
/// bits in the third — and above them, [`RECEIVES_SHADOWS`](Self::RECEIVES_SHADOWS).
///
/// **The WebGL2 attribute budget** (16 attributes, a 255-byte stride per
/// buffer) is laid out for everything 0.5 adds: [`Vertex3D`]'s 4, these
/// 8 and skinning's two (155) — 14 of 16. Pinned by a test, so a field
/// added here that breaks the floor fails at once rather than on a
/// browser.
///
/// [`Vertex3D`]: super::Vertex3D
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Instance3D {
    /// The model matrix's rows: `x`, `y`, `z` and the translation in `w`.
    pub model: [[f32; 4]; 3],
    /// The normal matrix's rows. The first row's `w` is the sign the
    /// bitangent is turned by — −1 mirrored, 1 otherwise — the rest's
    /// unused.
    pub normal: [[f32; 4]; 3],
    /// Multiplies what is drawn; linear, alpha last.
    pub tint: [f32; 4],
    /// [`LightList3D::packed`]: which of the frame's lights reach it; the
    /// third word's [`RECEIVES_SHADOWS`](Self::RECEIVES_SHADOWS) bit says
    /// whether shadows fall on it.
    pub lights: [u32; 3],
}

impl Instance3D {
    /// The bit of the light attribute's third word, above the directional
    /// lights' bits, saying shadows fall on the instance: set unless
    /// [`set_receives_shadows`](Self::set_receives_shadows) clears it.
    pub const RECEIVES_SHADOWS: u32 = 1 << 8;

    /// The shader locations, 4 to 11: after [`Vertex3D`](super::Vertex3D)'s.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
        4 => Float32x4,
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
        9 => Float32x4,
        10 => Float32x4,
        11 => Uint32x3,
    ];

    /// The instance buffer's layout: buffer slot 1, stepped per instance.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }

    /// The instance of a mesh placed by `model` and tinted `tint`, lit by
    /// every directional light and no point or spot light
    /// ([`LightList3D::default`]) until [`set_lights`](Self::set_lights).
    ///
    /// Refused only when nothing can be drawn from it: a model that is not
    /// finite, or whose normal matrix overflows ([`InstanceRefused::NotFinite`]),
    /// or one that collapses space to a line or a point
    /// ([`InstanceRefused::Degenerate`], rank below 2) — it covers no pixel.
    /// A model flattened to a plane (`builtin:plane` at scale `(10, 0, 10)`,
    /// a cube with no height) still covers pixels and is drawn, as is a
    /// tiny one.
    ///
    /// The normal matrix is the cofactor matrix — the inverse transpose
    /// times the determinant, defined for a singular model too — signed so
    /// that a mirrored model's normals still point out. It is not unit
    /// length: the surface shader normalises after multiplying.
    pub fn new(model: Affine3A, tint: [f32; 4]) -> Result<Self, InstanceRefused> {
        if !model.is_finite() {
            return Err(InstanceRefused::NotFinite);
        }
        let linear = Mat3::from(model.matrix3);
        let (a, b, c) = (linear.x_axis, linear.y_axis, linear.z_axis);
        let cofactor = Mat3::from_cols(b.cross(c), c.cross(a), a.cross(b));
        if !cofactor.is_finite() {
            return Err(InstanceRefused::NotFinite);
        }
        if cofactor == Mat3::ZERO {
            return Err(InstanceRefused::Degenerate);
        }
        // Mirrored: the cofactor turned round so normals point out, and the
        // bitangent turned with it (Bevy's `sign_determinant_model_3x3m`).
        // A flat model's determinant is noise: both faces are drawn, and
        // the shader turns the normal to the side it is seen from.
        let (normal, sign) = if Self::winding(&model) == Winding::Clockwise {
            (-cofactor, -1.0)
        } else {
            (cofactor, 1.0)
        };
        let t = model.translation;
        let rows = |m: Mat3, w: [f32; 3]| {
            [0, 1, 2].map(|i| {
                let row = m.row(i);
                [row.x, row.y, row.z, w[i]]
            })
        };
        Ok(Self {
            model: rows(linear, [t.x, t.y, t.z]),
            normal: rows(normal, [sign, 0.0, 0.0]),
            tint,
            lights: with_shadows(LightList3D::default().packed(), true),
        })
    }

    /// Lights it by `lights`: which of the frame's lights reach it.
    /// Whether it receives shadows is kept.
    pub fn set_lights(&mut self, lights: &LightList3D) {
        self.lights = with_shadows(lights.packed(), self.receives_shadows());
    }

    /// Lets shadows fall on it, or not (`MeshInstance3D::receive_shadows`).
    pub fn set_receives_shadows(&mut self, receives: bool) {
        self.lights = with_shadows(self.lights, receives);
    }

    /// Whether shadows fall on it.
    pub fn receives_shadows(&self) -> bool {
        self.lights[2] & Self::RECEIVES_SHADOWS != 0
    }

    /// Which way `model` turns a mesh's triangles on screen, and so which
    /// pipeline variant draws it: see [`Winding::of`].
    pub fn winding(model: &Affine3A) -> Winding {
        Winding::of(model)
    }
}

/// `packed` with its receive bit set to `receives`.
fn with_shadows(mut packed: [u32; 3], receives: bool) -> [u32; 3] {
    if receives {
        packed[2] |= Instance3D::RECEIVES_SHADOWS;
    } else {
        packed[2] &= !Instance3D::RECEIVES_SHADOWS;
    }
    packed
}

/// Why [`Instance3D::new`] drew nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceRefused {
    /// The model, or its normal matrix, is not finite: a broken transform,
    /// worth saying so once.
    NotFinite,
    /// The model collapses space to a line or a point: it covers no pixel.
    Degenerate,
}

#[cfg(test)]
mod tests;
