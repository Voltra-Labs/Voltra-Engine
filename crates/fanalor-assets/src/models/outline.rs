//! A model's outline read through the asset funnel: what a scene spawns
//! an instance of the model from, without its buffers.

use std::path::Path;

use fanalor_gltf::{Limits, Outline};

use crate::path::AssetPath;

/// Reads the model at `path` under `root` — the disk, or the web build's
/// pack — and outlines it ([`fanalor_gltf::outline`]): its node tree, its
/// primitives and their materials, its cameras and lights. The file is
/// read with its size checked first against [`Limits::file_bytes`]; no
/// buffer beside it is read. The reason it will not read, or is refused,
/// otherwise.
pub fn read_outline(root: &Path, path: &AssetPath, limits: &Limits) -> Result<Outline, String> {
    let bytes = crate::fs::read_at_most(&root.join(path.as_str()), limits.file_bytes)
        .map_err(|e| format!("cannot be read: {e}"))?;
    fanalor_gltf::outline(&bytes, limits).map_err(|e| e.to_string())
}
