//! The project's light units as the inspector shows them: read from
//! `default.render.ron` when first asked, and again after Project Settings
//! saves it.

use std::path::Path;

use fanalor_scene::LightUnits;

use crate::project_settings::{self, SettingsFile};

mod rewrite;

pub(crate) use rewrite::with_light_units;

/// The light units the inspector labels and converts by.
#[derive(Debug, Default)]
pub(crate) struct ProjectLightUnits {
    known: Option<LightUnits>,
}

impl ProjectLightUnits {
    /// The units under `assets`: read once, the default when the file is
    /// missing or does not read (the engine logs why when it reads it).
    pub(crate) fn get(&mut self, assets: &Path) -> LightUnits {
        *self.known.get_or_insert_with(|| read(assets))
    }

    /// Takes `units` as known: what the switch just saved.
    pub(crate) fn set(&mut self, units: LightUnits) {
        self.known = Some(units);
    }

    /// Reads the file again the next time it is asked: it was saved.
    pub(crate) fn forget(&mut self) {
        self.known = None;
    }
}

fn read(assets: &Path) -> LightUnits {
    fanalor_core::read_render_settings(assets).light_units
}

/// Switches the project under `assets` to `units`: `text` — the render
/// settings as Project Settings holds them — gets its `light_units`
/// rewritten and is saved, the only file written, and `known` takes the
/// new units. No scene, material or light is touched: light is stored
/// one way and only shown in units. The status line, or why it did not
/// save (then nothing changes).
pub(crate) fn switch(
    text: &mut String,
    units: LightUnits,
    known: &mut ProjectLightUnits,
    assets: &Path,
) -> Result<String, String> {
    let switched = with_light_units(text, units);
    project_settings::write(SettingsFile::Render, assets, &switched).map(|path| {
        *text = switched;
        known.set(units);
        format!("light units {units:?}: saved {}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every file under `dir` and its bytes.
    fn tree(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(at) = stack.pop() {
            for entry in std::fs::read_dir(&at).expect("a folder") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let bytes = std::fs::read(&path).expect("reads");
                    found.push((path, bytes));
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn switching_units_writes_the_render_settings_alone() {
        let dir = fanalor_testkit::Scratch::new("fanalor-light-units");
        let assets = dir.join("assets");
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenes");
        std::fs::create_dir_all(assets.join("scenes")).expect("folders");
        for scene in ["lights3d", "shadows3d", "sky3d", "materials3d"] {
            let name = format!("{scene}.ron");
            std::fs::copy(shipped.join(&name), assets.join("scenes").join(&name)).expect("copies");
        }
        let render = SettingsFile::Render.path(&assets);
        let original = "// mine
(version: 1, msaa: 1)
";
        std::fs::write(&render, original).expect("writes");
        let others = |tree: Vec<(std::path::PathBuf, Vec<u8>)>| {
            tree.into_iter()
                .filter(|(path, _)| *path != render)
                .collect::<Vec<_>>()
        };
        let before = others(tree(&dir));

        let mut known = ProjectLightUnits::default();
        assert_eq!(known.get(&assets), LightUnits::Simple);
        let mut text = original.to_owned();
        switch(&mut text, LightUnits::Physical, &mut known, &assets).expect("saves");
        assert_eq!(known.get(&assets), LightUnits::Physical);
        assert_eq!(
            read(&assets),
            LightUnits::Physical,
            "as the engine reads it"
        );
        assert_eq!(
            std::fs::read_to_string(&render).expect("reads"),
            "// mine
(version: 1, msaa: 1, light_units: Physical)
"
        );
        assert_eq!(others(tree(&dir)), before, "no other file written");

        switch(&mut text, LightUnits::Simple, &mut known, &assets).expect("saves");
        assert_eq!(read(&assets), LightUnits::Simple);
        assert_eq!(others(tree(&dir)), before);

        // A file the save's check refuses changes nothing at all.
        let mut broken = "(version: 1, msaa: 3)".to_owned();
        let saved = std::fs::read(&render).expect("reads");
        assert!(switch(&mut broken, LightUnits::Physical, &mut known, &assets).is_err());
        assert_eq!(broken, "(version: 1, msaa: 3)");
        assert_eq!(known.get(&assets), LightUnits::Simple);
        assert_eq!(std::fs::read(&render).expect("reads"), saved);
    }
}
