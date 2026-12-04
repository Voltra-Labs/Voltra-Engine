//! The two files the 3D view's memory lives in: the project's
//! `editor.ron` and the user's `.fanalor/editor-state.ron`, both beside
//! `build.ron`, read and written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::dimension::Dimension;

/// The project's editor settings, beside `build.ron`.
pub const EDITOR_SETTINGS: &str = "editor.ron";

/// The per-user editor state, beside `build.ron`.
pub const USER_STATE: &str = ".fanalor/editor-state.ron";

/// `editor.ron`: the editor's project-level defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EditorSettings {
    /// The format's version: 1.
    #[serde(default = "one")]
    pub version: u32,
    /// The view a new scene, or one with nothing to say, opens in.
    #[serde(default)]
    pub default_view: Dimension,
}

/// `.fanalor/editor-state.ron`: what this user last did in this project.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UserState {
    /// The format's version: 1.
    #[serde(default = "one")]
    pub version: u32,
    /// The view each scene was last shown in, by asset path.
    #[serde(default)]
    pub views: BTreeMap<String, Dimension>,
}

fn one() -> u32 {
    1
}

/// The project folder: the asset root's parent, where `build.ron` is.
pub fn project_of(assets: &Path) -> PathBuf {
    assets
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// `path` read as a `T`, or `T`'s default — said, when the file is there
/// and will not read.
pub(super) fn read_or_default<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> T {
    match std::fs::read_to_string(path) {
        Ok(text) => ron::from_str(&text).unwrap_or_else(|e| {
            log::warn!(
                "{} does not read ({e}); its defaults are used",
                path.display()
            );
            T::default()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => T::default(),
        Err(e) => {
            log::warn!(
                "cannot read {} ({e}); its defaults are used",
                path.display()
            );
            T::default()
        }
    }
}

/// Writes `state` to the user state file under `project`.
pub(super) fn write_user_state(project: &Path, state: &UserState) -> Result<(), String> {
    let path = project.join(USER_STATE);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = ron::ser::to_string_pretty(state, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}
