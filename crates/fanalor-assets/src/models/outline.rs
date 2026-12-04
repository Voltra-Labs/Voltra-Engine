//! A model's outline read through the asset funnel: what a scene spawns
//! an instance of the model from, without its buffers.

use std::path::Path;

use fanalor_gltf::{Limits, Outline};

use crate::path::AssetPath;

/// Reads the model at `path` under `root` — the disk, or the web build's
/// pack — and outlines it ([`fanalor_gltf::outline`]): its node tree, its
/// primitives and their materials, its cameras and lights. The reason it
/// will not read, or is refused, otherwise.
///
/// Only JSON is read, at most [`Limits::json_bytes`] of it: a `.glb`'s
/// header and then its JSON chunk ([`fanalor_gltf::glb_json_range`]),
/// never its binary chunk; a `.gltf` whole, refused unread when larger.
/// No buffer beside it is read.
pub fn read_outline(root: &Path, path: &AssetPath, limits: &Limits) -> Result<Outline, String> {
    let file = root.join(path.as_str());
    let cannot = |e: std::io::Error| format!("cannot be read: {e}");
    let head = crate::fs::read_range(&file, 0, fanalor_gltf::GLB_HEAD_BYTES).map_err(cannot)?;
    let json = match fanalor_gltf::glb_json_range(&head, limits).map_err(|e| e.to_string())? {
        Some(range) => {
            let json =
                crate::fs::read_range(&file, range.start as u64, range.len()).map_err(cannot)?;
            if json.len() < range.len() {
                return Err(format!(
                    "is cut short: its JSON chunk declares {} bytes, {} are there",
                    range.len(),
                    json.len()
                ));
            }
            json
        }
        None => crate::fs::read_at_most(&file, limits.file_bytes.min(limits.json_bytes))
            .map_err(cannot)?,
    };
    fanalor_gltf::outline(&json, limits).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::gltf::GltfBuilder;

    use super::*;

    #[test]
    fn a_glb_is_outlined_from_its_json_chunk_alone() {
        let root = fanalor_testkit::scratch_root();
        let mut builder = GltfBuilder::new();
        let quad = builder.add_quad(None);
        builder.add_node_json(format!(r#"{{"name":"Quad","mesh":{quad}}}"#));
        let glb = builder.to_glb();
        let json = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        std::fs::create_dir_all(root.join("models")).expect("folder");
        // Its binary chunk cut off: nothing past the JSON is read.
        std::fs::write(root.join("models/quad.glb"), &glb[..20 + json]).expect("written");
        let path = AssetPath::new("models/quad.glb").expect("valid");

        let outline = read_outline(root.path(), &path, &Limits::DEFAULT).expect("outlined");
        assert_eq!(outline.nodes[0].name.as_deref(), Some("Quad"));

        let tight = Limits {
            json_bytes: json - 1,
            ..Limits::DEFAULT
        };
        let refused = read_outline(root.path(), &path, &tight).expect_err("over the cap");
        assert!(refused.contains("JSON"), "{refused}");

        std::fs::write(root.join("models/quad.glb"), &glb[..20 + json / 2]).expect("written");
        let cut = read_outline(root.path(), &path, &Limits::DEFAULT).expect_err("cut short");
        assert!(cut.contains("cut short"), "{cut}");
    }
}
