//! A model's import settings: `crate.glb.import.ron` beside `crate.glb`,
//! Godot's `.import` file — how a scene's instances of the model are made.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::path::AssetPath;

/// The most bytes an import settings file may hold: it is a handful of
/// fields, and one past this is a mistake or an attack.
pub const MAX_IMPORT_BYTES: usize = 1024 * 1024;

/// How a model is brought into a scene. Missing means every default, and
/// a default is not written, so the file holds only what was changed.
///
/// Read by the prefab store each time it reads the model (so saving it
/// re-imports the model and re-syncs every instance) and shown by the
/// editor's inspector on an instance's root.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelImport {
    /// A uniform scale the model's top nodes are multiplied by: 0.01 for a
    /// file authored in centimetres. 1, the default, is not written.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f32,
    /// Surface materials used instead of the file's, by the file's
    /// material name: `{"Wood": "materials/oak.material.ron"}`. A name the
    /// file does not have is kept and does nothing. Empty, the default, is
    /// not written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, AssetPath>,
    /// The colliders to make for the model's meshes. Stored and shown
    /// now; made by the 3D physics (stage 149). `None`, the default, is
    /// not written.
    #[serde(default, skip_serializing_if = "ModelColliders::is_none")]
    pub colliders: ModelColliders,
}

/// What colliders a model's meshes get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ModelColliders {
    /// None.
    #[default]
    None,
    /// A convex hull per mesh: cheap, and able to move.
    Convex,
    /// The triangles themselves, for static level geometry.
    Mesh,
}

impl ModelColliders {
    /// Every choice, in the order a menu lists them.
    pub const ALL: [Self; 3] = [Self::None, Self::Convex, Self::Mesh];

    /// Whether this is [`None`](Self::None).
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    /// The word a menu shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Convex => "Convex hulls",
            Self::Mesh => "Triangle mesh",
        }
    }
}

fn one() -> f32 {
    1.0
}

fn is_one(value: &f32) -> bool {
    *value == 1.0
}

impl Default for ModelImport {
    fn default() -> Self {
        Self {
            scale: 1.0,
            materials: BTreeMap::new(),
            colliders: ModelColliders::None,
        }
    }
}

impl ModelImport {
    /// Where `model`'s import settings live: `crate.glb.import.ron`.
    pub fn path_for(model: &AssetPath) -> AssetPath {
        AssetPath::new(&format!("{}.import.ron", model.as_str()))
            .expect("a valid path with a plain suffix appended is valid")
    }

    /// The model whose import settings `path` is, if it is one.
    pub fn model_of(path: &AssetPath) -> Option<AssetPath> {
        if !crate::watch::is_model_import(path.as_str()) {
            return None;
        }
        let text = path.as_str();
        AssetPath::new(&text[..text.len() - ".import.ron".len()]).ok()
    }

    /// Reads `model`'s settings under `root` through the asset funnel.
    /// No file is every default; a file that will not read is an error
    /// naming why, for the caller to say (and fall back on the defaults:
    /// a broken settings file must not take the model out of the scene).
    pub fn read(root: &Path, model: &AssetPath) -> Result<Self, String> {
        let full = root.join(Self::path_for(model).as_str());
        if !crate::fs::is_packed(&full) && !full.exists() {
            return Ok(Self::default());
        }
        let bytes = crate::fs::read_at_most(&full, MAX_IMPORT_BYTES).map_err(|e| e.to_string())?;
        let text = String::from_utf8(bytes).map_err(|_| "is not UTF-8".to_owned())?;
        Self::parse(&text)
    }

    /// Parses settings from RON text, checking the scale.
    pub fn parse(text: &str) -> Result<Self, String> {
        let settings: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        settings.check()?;
        Ok(settings)
    }

    /// Why these settings cannot be used, if they cannot: a scale that is
    /// not a positive finite number would collapse or flip every instance.
    pub fn check(&self) -> Result<(), String> {
        if !self.scale.is_finite() || self.scale <= 0.0 {
            return Err(format!(
                "scale {} is not a positive finite number",
                self.scale
            ));
        }
        Ok(())
    }

    /// The settings as the file holds them.
    pub fn to_ron(&self) -> Result<String, String> {
        ron::ser::to_string_pretty(self, crate::pretty_ron()).map_err(|e| e.to_string())
    }

    /// Writes `model`'s settings under `root`, after checking them: what
    /// the editor's Save does. A file holding only defaults is still
    /// written, so the save is visible beside the model.
    pub fn write(&self, root: &Path, model: &AssetPath) -> Result<(), String> {
        self.check()?;
        let text = self.to_ron()?;
        let full = root.join(Self::path_for(model).as_str());
        std::fs::write(&full, text + "\n").map_err(|e| format!("{}: {e}", full.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> AssetPath {
        AssetPath::new(text).expect("a valid path")
    }

    #[test]
    fn the_settings_live_beside_the_model() {
        let model = path("models/crate.glb");
        let settings = ModelImport::path_for(&model);
        assert_eq!(settings.as_str(), "models/crate.glb.import.ron");
        assert_eq!(ModelImport::model_of(&settings), Some(model));
        assert_eq!(ModelImport::model_of(&path("models/a.ron")), None);
        assert_eq!(ModelImport::model_of(&path("a.png.import.ron")), None);
    }

    #[test]
    fn defaults_are_not_written_and_a_file_round_trips() {
        assert_eq!(ModelImport::default().to_ron().expect("writes"), "()");
        let mut settings = ModelImport {
            scale: 0.01,
            colliders: ModelColliders::Convex,
            ..ModelImport::default()
        };
        settings
            .materials
            .insert("Wood".to_owned(), path("materials/oak.material.ron"));
        let text = settings.to_ron().expect("writes");
        assert_eq!(ModelImport::parse(&text), Ok(settings));
    }

    #[test]
    fn a_scale_that_would_collapse_an_instance_is_refused() {
        for bad in [
            "(scale: 0.0)",
            "(scale: -2.0)",
            "(scale: inf)",
            "(scale: NaN)",
        ] {
            assert!(ModelImport::parse(bad).is_err(), "{bad}");
        }
        assert!(ModelImport::parse("(scale: 2.5)").is_ok());
        assert!(
            ModelImport::parse("(scael: 2.5)").is_err(),
            "a typo is said"
        );
    }

    #[test]
    fn a_missing_file_is_every_default() {
        let root = std::env::temp_dir().join("fanalor-import-missing");
        assert_eq!(
            ModelImport::read(&root, &path("nowhere.glb")),
            Ok(ModelImport::default())
        );
    }
}
