//! The one place the store touches the disk.

use fanalor_assets::{AssetPath, ModelImport};

use super::super::Prefab;
use super::Prefabs;
use crate::format::{SceneError, SceneFile};

impl Prefabs {
    /// Reads and parses one file, refusing one past `limit` bytes (a
    /// prefab's [`MAX_PREFAB_BYTES`]; none for a scene's) or of another
    /// version. The only place this type touches the disk.
    pub(super) fn read(
        &self,
        path: &AssetPath,
        limit: Option<u64>,
    ) -> Result<SceneFile, SceneError> {
        if crate::model::is_model(path) {
            return self.read_model(path);
        }
        let full = self.root.join(path.as_str());
        let too_large = |limit: u64| {
            SceneError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("larger than {limit} bytes, the most a prefab may be"),
            ))
        };
        if let Some(limit) = limit {
            if !fanalor_assets::fs::is_packed(&full) {
                if let Ok(meta) = std::fs::metadata(&full) {
                    if meta.len() > limit {
                        return Err(too_large(limit));
                    }
                }
            }
        }
        let text = fanalor_assets::fs::read_to_string(&full)?;
        if let Some(limit) = limit.filter(|&limit| text.len() as u64 > limit) {
            return Err(too_large(limit));
        }
        let file = crate::format::parse(&text)?;
        Ok(Prefab::new(file)?
            .file
            .expect("Prefab::new keeps the file it checked"))
    }

    /// A model's prefab file, generated from its outline and import
    /// settings ([`crate::model::scene_file`]). Settings that will not
    /// read are said and the defaults used: a typo in them must not take
    /// every instance of the model out of the scene.
    fn read_model(&self, path: &AssetPath) -> Result<SceneFile, SceneError> {
        let invalid = |reason: String| {
            SceneError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, reason))
        };
        let outline =
            fanalor_assets::read_outline(&self.root, path, &self.model_limits).map_err(invalid)?;
        let import = ModelImport::read(&self.root, path).unwrap_or_else(|e| {
            log::warn!(
                "{}: {e}; the model is imported with the default settings",
                ModelImport::path_for(path).as_str()
            );
            ModelImport::default()
        });
        crate::model::scene_file(path, &outline, &import, &self.registry)
    }
}
