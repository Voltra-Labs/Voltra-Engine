//! A model's import settings saved beside it.

use std::path::Path;

use fanalor_assets::{AssetPath, ModelImport};

use crate::format::atomic;

/// Writes `settings` as the import settings of `model` under `root`
/// (`crate.glb.import.ron`), after checking them — what the editor's Save
/// does. The file is replaced atomically, as a scene's or a prefab's save
/// is: a crash mid-write leaves the old settings, never half of the new.
pub fn write_import(root: &Path, model: &AssetPath, settings: &ModelImport) -> Result<(), String> {
    let text = settings.file_text()?;
    let full = root.join(ModelImport::path_for(model).as_str());
    atomic::replace(&full, text.as_bytes()).map_err(|e| format!("{}: {e}", full.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_checked_then_written_whole() {
        let root = fanalor_testkit::scratch_root();
        let model = AssetPath::new("crate.glb").expect("valid");
        let settings = ModelImport {
            scale: 0.01,
            ..ModelImport::default()
        };
        write_import(&root, &model, &settings).expect("written");
        assert_eq!(ModelImport::read(&root, &model), Ok(settings));

        let broken = ModelImport {
            scale: 0.0,
            ..ModelImport::default()
        };
        assert!(write_import(&root, &model, &broken).is_err());
        assert_eq!(
            ModelImport::read(&root, &model).map(|s| s.scale),
            Ok(0.01),
            "a refused save leaves the file as it was"
        );
        let leftovers = std::fs::read_dir(root.path())
            .expect("listed")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftovers, 0);
    }
}
