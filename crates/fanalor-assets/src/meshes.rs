//! 3D meshes under handles: the built-in primitives, the primitives of
//! the models [`Models`](crate::Models) loaded, and a magenta cube for a
//! mesh that will not load.
//!
//! Kept on the CPU and uploaded to the GPU by [`Meshes::upload`], so a 2D
//! game that never draws 3D uploads nothing, and culling reads a mesh's
//! bounds without a device. A model's primitive is a [`MeshPath::File`]
//! naming its sub-asset (`models/crate.glb#Mesh0/Primitive0`); one no
//! loaded model provides draws the magenta cube and is warned about once.

pub mod builtin;
pub mod mesh_path;

use std::collections::{HashMap, HashSet};

use fanalor_render::render3d::{Aabb3, Mesh3D, MeshData3D, MeshDataError};
use fanalor_render::wgpu;

pub use builtin::BuiltinMesh;
pub use mesh_path::{MeshPath, MeshPathError, BUILTIN_PREFIX};

use crate::handle::Handle;
use crate::path::AssetPath;
use crate::store::Assets;

/// The tint a mesh that will not load is drawn in, linear: the asset rule
/// "a bad name draws magenta", as a texture's does.
pub const MISSING_TINT: [f32; 4] = [1.0, 0.0, 1.0, 1.0];

/// What [`Meshes::resolve`] answers: the mesh to draw, and whether it is
/// the stand-in for one that will not load (draw it [`MISSING_TINT`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedMesh {
    /// The mesh to draw.
    pub handle: Handle<Mesh3D>,
    /// Whether it stands in for a mesh that will not load.
    pub missing: bool,
}

/// One stored mesh: its triangles, its bounds, and its GPU buffers once
/// uploaded.
#[derive(Debug)]
struct Entry {
    data: MeshData3D,
    bounds: Aabb3,
    gpu: Option<Mesh3D>,
    label: String,
    /// Which triangles these are: see [`Meshes::revision_of`].
    revision: u64,
}

/// Meshes by handle: every [`BuiltinMesh`], made once.
#[derive(Debug)]
pub struct Meshes {
    store: Assets<Entry>,
    /// Each built-in mesh's handle, in [`BuiltinMesh::ALL`]'s order.
    builtins: [Handle<Entry>; BuiltinMesh::ALL.len()],
    /// The primitives models provided, by their sub-asset path.
    files: HashMap<AssetPath, Handle<Entry>>,
    /// Paths already warned about, so a missing mesh is said once.
    warned: HashSet<AssetPath>,
    /// The revision the next stored triangles get.
    next_revision: u64,
}

impl Default for Meshes {
    fn default() -> Self {
        Self::new()
    }
}

impl Meshes {
    /// A store holding every built-in mesh, on the CPU.
    pub fn new() -> Self {
        let mut store = Assets::new();
        let builtins = BuiltinMesh::ALL.map(|mesh| {
            let data = mesh.generate();
            let bounds = data.bounds().expect("a built-in mesh has vertices");
            let label = format!("{BUILTIN_PREFIX}{}", mesh.name());
            let entry = Entry {
                data,
                bounds,
                gpu: None,
                label,
                revision: 0,
            };
            store.insert(entry)
        });
        Self {
            store,
            builtins,
            files: HashMap::new(),
            warned: HashSet::new(),
            next_revision: 1,
        }
    }

    /// Stores `data` as the mesh `path` names — a model's primitive, by
    /// its sub-asset path — and returns its handle. A path already stored
    /// keeps its handle and takes the new triangles (hot reload: every
    /// instance drawing it draws the new ones, re-uploaded next frame).
    /// Triangles that cannot be drawn are refused and nothing changes.
    pub fn insert_file(
        &mut self,
        path: &AssetPath,
        data: MeshData3D,
    ) -> Result<Handle<Mesh3D>, MeshDataError> {
        data.check()?;
        let bounds = data.bounds().ok_or(MeshDataError::Empty)?;
        let revision = self.next_revision;
        self.next_revision += 1;
        if let Some(&handle) = self.files.get(path) {
            if let Some(entry) = self.store.get_mut(handle) {
                entry.data = data;
                entry.bounds = bounds;
                entry.gpu = None;
                entry.revision = revision;
                return Ok(typed(handle));
            }
        }
        let handle = self.store.insert(Entry {
            data,
            bounds,
            gpu: None,
            label: path.as_str().to_owned(),
            revision,
        });
        self.files.insert(path.clone(), handle);
        Ok(typed(handle))
    }

    /// Forgets the mesh `path` names — a primitive its model no longer
    /// has: an instance naming it draws the magenta cube from then on.
    /// Whether there was one.
    pub fn remove_file(&mut self, path: &AssetPath) -> bool {
        let Some(handle) = self.files.remove(path) else {
            return false;
        };
        self.store.remove(handle);
        self.warned.remove(path);
        true
    }

    /// The mesh `path` names, or the magenta stand-in — warned about the
    /// first time a path is asked for.
    pub fn resolve(&mut self, path: &MeshPath) -> ResolvedMesh {
        match path {
            MeshPath::Builtin(mesh) => ResolvedMesh {
                handle: self.builtin(*mesh),
                missing: false,
            },
            MeshPath::File(file) => {
                if let Some(&handle) = self.files.get(file) {
                    return ResolvedMesh {
                        handle: typed(handle),
                        missing: false,
                    };
                }
                // Looked up before inserting: asked every frame, a clone of
                // the path each time would be an allocation per instance.
                if !self.warned.contains(file) {
                    self.warned.insert(file.clone());
                    log::warn!(
                        "mesh {} is no loaded model's primitive (name one as \
                         `models/crate.glb#Mesh0/Primitive0`); drawing a magenta cube",
                        file.as_str()
                    );
                }
                ResolvedMesh {
                    handle: self.builtin(BuiltinMesh::Cube),
                    missing: true,
                }
            }
        }
    }

    /// The bounds of the mesh `path` names about its origin, when it is
    /// loaded: a built-in's own, a model's primitive's as it was stored
    /// ([`insert_file`](Self::insert_file)); `None` for a file not stored
    /// (yet, or at all), so a caller falls back to the box of the magenta
    /// cube it is drawn as. Reads only: nothing is loaded or warned about.
    pub fn bounds_of(&self, path: &MeshPath) -> Option<Aabb3> {
        match path {
            MeshPath::Builtin(mesh) => self.bounds(self.builtin(*mesh)),
            MeshPath::File(file) => self.bounds(typed(*self.files.get(file)?)),
        }
    }

    /// The triangles of the mesh `path` names, when they are stored: a
    /// built-in's, a loaded model's primitive's. Reads only.
    pub fn data_of(&self, path: &MeshPath) -> Option<&MeshData3D> {
        match path {
            MeshPath::Builtin(mesh) => self.data(self.builtin(*mesh)),
            MeshPath::File(file) => self.data(typed(*self.files.get(file)?)),
        }
    }

    /// Which triangles the mesh `path` names holds now, when stored: a
    /// number that changes whenever they are replaced (a model's
    /// re-import) or stored again after being let go, and never comes
    /// back. What a cache of something built from a mesh — a collider's
    /// geometry — is keyed by, so a hot reload rebuilds it.
    pub fn revision_of(&self, path: &MeshPath) -> Option<u64> {
        let handle = match path {
            MeshPath::Builtin(mesh) => self.builtin(*mesh),
            MeshPath::File(file) => typed(*self.files.get(file)?),
        };
        self.entry(handle).map(|entry| entry.revision)
    }

    /// The handle of a built-in mesh.
    pub fn builtin(&self, mesh: BuiltinMesh) -> Handle<Mesh3D> {
        typed(self.builtins[mesh as usize])
    }

    /// The box around `handle`'s mesh in its own space, if it is current.
    pub fn bounds(&self, handle: Handle<Mesh3D>) -> Option<Aabb3> {
        self.entry(handle).map(|entry| entry.bounds)
    }

    /// `handle`'s triangles, if it is current.
    pub fn data(&self, handle: Handle<Mesh3D>) -> Option<&MeshData3D> {
        self.entry(handle).map(|entry| &entry.data)
    }

    /// Uploads every mesh not on the GPU yet. Cheap when all are.
    pub fn upload(&mut self, device: &wgpu::Device) {
        for handle in self.builtins.iter().chain(self.files.values()) {
            let Some(entry) = self.store.get_mut(*handle) else {
                continue;
            };
            if entry.gpu.is_some() {
                continue;
            }
            match Mesh3D::new(device, &entry.label, &entry.data) {
                Ok(mesh) => entry.gpu = Some(mesh),
                Err(e) => log::error!("mesh {} cannot be drawn: {e}", entry.label),
            }
        }
    }

    /// `handle`'s GPU buffers, once [`upload`](Self::upload)ed.
    pub fn gpu(&self, handle: Handle<Mesh3D>) -> Option<&Mesh3D> {
        self.entry(handle).and_then(|entry| entry.gpu.as_ref())
    }

    fn entry(&self, handle: Handle<Mesh3D>) -> Option<&Entry> {
        self.store
            .get(Handle::new(handle.index(), handle.generation()))
    }
}

/// The public handle of a stored entry: the same slot, typed by what it
/// draws as.
fn typed(handle: Handle<Entry>) -> Handle<Mesh3D> {
    Handle::new(handle.index(), handle.generation())
}

#[cfg(test)]
mod tests;
