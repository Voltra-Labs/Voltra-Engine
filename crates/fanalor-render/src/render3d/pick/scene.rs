//! What an ID pass draws: the main pass's meshes, materials and instances,
//! and an id for each instance.

use crate::render3d::{Instance3D, MeshDraw3D, View3D};

/// The input of an ID pass ([`PickPass3D`](super::PickPass3D),
/// [`OutlinePass3D`](super::OutlinePass3D)): `draws` over `instances`, as
/// a [`Scene3D`](crate::render3d::Scene3D)'s, each instance named by the
/// id beside it in `ids` — [`PICK_NONE`](super::PICK_NONE) draws it as
/// nothing, still hiding what is behind.
#[derive(Debug, Clone, Copy)]
pub struct IdScene3D<'a> {
    /// Where it is seen from: the shot's view.
    pub view: View3D,
    /// The instances, as the main pass's.
    pub instances: &'a [Instance3D],
    /// One id an instance, in the same order.
    pub ids: &'a [u32],
    /// The draws over them.
    pub draws: &'a [MeshDraw3D<'a>],
    /// What a cut-out's `surface()` reads as `in.time`.
    pub time: f32,
}

impl IdScene3D<'_> {
    /// Whether the ids are one an instance: the pass refuses a scene whose
    /// are not, said by its caller.
    pub fn is_consistent(&self) -> bool {
        self.ids.len() == self.instances.len()
    }
}
