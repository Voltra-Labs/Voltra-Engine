//! What one 3D frame draws: a view, the instances, and the draws over them.

use std::ops::Range;

use super::exposure::Exposure3D;
use super::grid::Grid3D;
use super::instance::Instance3D;
use super::lighting::Lighting3D;
use super::mesh::Mesh3D;
use super::shadow::ShadowCasters3D;
use super::sky_light::EnvironmentMap3D;
use super::surface::SurfaceMaterial3D;
use super::tonemap::Tonemap;
use super::view::View3D;
use super::winding::Winding;
use crate::post::PostSettings;

/// One instanced draw: `mesh` through `material`, once per instance in
/// `instances` — a range of [`Scene3D::instances`], all of one
/// [`Winding`].
#[derive(Debug, Clone)]
pub struct MeshDraw3D<'a> {
    /// The mesh drawn.
    pub mesh: &'a Mesh3D,
    /// What its surface is: the pipeline variant, with `winding`, and
    /// group 1.
    pub material: &'a SurfaceMaterial3D,
    /// Which of the frame's instances draw it.
    pub instances: Range<u32>,
    /// Which way those instances' fronts wind ([`Winding::of`]): the
    /// pipeline variant they are drawn with.
    pub winding: Winding,
}

/// A 3D frame's whole input: what the scene side's draw list resolves to.
#[derive(Debug, Clone)]
pub struct Scene3D<'a> {
    /// The camera's view.
    pub view: View3D,
    /// Every instance drawn this frame, in draw order.
    pub instances: &'a [Instance3D],
    /// The draws, in order; each names a range of `instances`.
    pub draws: &'a [MeshDraw3D<'a>],
    /// What the colour target is cleared to first, linear.
    pub clear: wgpu::Color,
    /// What lights the surfaces — the shadowed light's cascades among it.
    pub lighting: Lighting3D,
    /// What casts into those cascades: [`ShadowCasters3D::NONE`] with no
    /// shadow, or none in reach.
    pub casters: ShadowCasters3D<'a>,
    /// The sky's environment map: the panorama a
    /// [`Sky3D::Panorama`](super::Sky3D::Panorama) draws, and the cube a
    /// [`SkyLight3D`](super::SkyLight3D) lights the specular with. `None`
    /// for neither.
    pub environment: Option<&'a EnvironmentMap3D>,
    /// Seconds since the game started, what a surface's `in.time` reads:
    /// wrapped at an hour ([`FrameUniform3D::TIME_WRAP`](super::FrameUniform3D::TIME_WRAP)),
    /// so an `f32` keeps a quarter of a millisecond.
    pub time: f32,
    /// What an editor draws into the frame besides the world:
    /// [`Overlay3D::NONE`] in a game.
    pub overlay: Overlay3D,
}

/// What the editor's 3D view draws into a frame besides the world — none
/// of it saved, none of it in a game.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Overlay3D {
    /// The ground grid, drawn after the opaque and the sky and before the
    /// blended.
    pub grid: Option<Grid3D>,
    /// Tints every lit surface by the shadow cascade it reads — red,
    /// green, blue, yellow, nearest first — to see where each ends.
    pub cascade_tint: bool,
}

impl Overlay3D {
    /// Nothing: what a game draws with.
    pub const NONE: Self = Self {
        grid: None,
        cascade_tint: false,
    };
}

/// How a 3D shot's light becomes its picture: the grade, bloom and
/// exposure included, then the curve. [`Look3D::NEUTRAL`] changes nothing
/// — a flat colour reads back as given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look3D {
    /// The tone curve, after exposure and before the grade.
    pub tonemap: Tonemap,
    /// Exposure, bloom and the grade, as a 2D camera's.
    pub post: PostSettings,
    /// The exposure the light is scaled by before the curve: EV100 15
    /// (the light as stored) unless the project's light units are
    /// physical.
    pub exposure: Exposure3D,
    /// Which eye an automatic exposure adapts: a camera's entity bits.
    /// Each eye keeps its own adaptation; one that did not draw the frame
    /// before starts over — a cut. [`NEUTRAL`](Self::NEUTRAL)'s is 0, one
    /// eye shared by every shot that leaves it: two cameras drawn with it
    /// in a frame are exposed alike, by the first. The engine gives each
    /// camera its own. Adapting needs
    /// [`Renderer::begin_frame`](crate::Renderer::begin_frame) each frame:
    /// without it every shot starts over at what it meters.
    pub eye: u64,
}

impl Look3D {
    /// No curve and a neutral grade.
    pub const NEUTRAL: Self = Self {
        tonemap: Tonemap::None,
        post: PostSettings::NEUTRAL,
        exposure: Exposure3D::SIMPLE,
        eye: 0,
    };
}

impl Default for Look3D {
    /// The default curve, [`Tonemap::AgX`], and a neutral grade.
    fn default() -> Self {
        Self {
            tonemap: Tonemap::default(),
            post: PostSettings::NEUTRAL,
            exposure: Exposure3D::SIMPLE,
            eye: 0,
        }
    }
}
