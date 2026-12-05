//! `migrate --check`'s second question: does a file hold a component name an
//! earlier version spelled, though it says it is a later one?
//!
//! A file of an older version is renamed on load, and a current file is not,
//! so a hand-edit or a merge that brings an old name into a current file
//! reads with "unknown component; keeping it unread" and the entity quietly
//! loses it. The round trip `--check` compares cannot see that — an unknown
//! component is written back as it was. A game's own components are unknown
//! to this task too, so "unknown" alone is no error: only a name in
//! [`RENAMES`] that the engine's registry no longer has.

use std::path::Path;

use fanalor_scene::format::migrate::RENAMES;
use fanalor_scene::format::SceneFile;
use fanalor_scene::ComponentRegistry;

/// A problem line, `path: entity ID holds NAME (renamed to NEW in version N)`,
/// for every old name a scene file of a later version holds.
pub fn stale_names(path: &Path, text: &str, registry: &ComponentRegistry) -> Vec<String> {
    let Ok(file) = ron::from_str::<SceneFile>(text) else {
        return Vec::new(); // Not a scene, or one `survey` reports itself.
    };
    let mut found = Vec::new();
    for record in &file.entities {
        for name in record.components.keys() {
            let renamed = RENAMES
                .iter()
                .filter(|(from, _)| file.version > *from)
                .flat_map(|(from, renames)| renames.iter().map(move |pair| (*from, pair)))
                .find(|(_, (old, _))| old == name);
            if let Some((from, (_, new))) = renamed {
                if !registry.names().any(|known| known == name) {
                    found.push(format!(
                        "{}: entity {} holds `{name}`, renamed `{new}` in version {}; \
                         the file says version {}",
                        path.display(),
                        record.id.0,
                        from + 1,
                        file.version
                    ));
                }
            }
        }
    }
    found
}

/// [`stale_names`] over every scene and prefab file under `folder`, in path
/// order.
pub fn stale_in(folder: &Path, registry: &ComponentRegistry) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    super::ron_files(folder, &mut files);
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !fanalor_assets::watch::is_scene(&name) {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        found.extend(stale_names(&path, &text, registry));
    }
    Ok(found)
}
