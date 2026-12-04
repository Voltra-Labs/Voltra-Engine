//! Which view — 2D or 3D — the viewport shows a scene in, and how a
//! scene opening picks one.
//!
//! A scene opens in the view it was last shown in (per-user editor state,
//! not committed), else in 3D when it holds a `Transform3D`, else in the
//! project's `default_view` (`editor.ron` beside `build.ron`; 2D when there
//! is none). Godot switches its main screen by the scene's root the same
//! way, and keeps the last one per scene in `.godot/editor/`; Unity keeps
//! per-user editor state in `UserSettings/` beside the project. Ours is
//! `.fanalor/editor-state.ron` beside `build.ron`, ignored by git.
//!
//! The project's file is read once, the first time a scene opens; the
//! user's is read then and written on every change. A file that will not
//! read is said once and treated as empty — the views are a convenience,
//! never a reason to refuse to open a scene.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fanalor_assets::AssetPath;
use fanalor_ecs::World;
use serde::{Deserialize, Serialize};

/// The project's editor settings, beside `build.ron`.
pub const EDITOR_SETTINGS: &str = "editor.ron";

/// The per-user editor state, beside `build.ron`.
pub const USER_STATE: &str = ".fanalor/editor-state.ron";

/// A view of the scene: its 2D world, or its 3D one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Dimension {
    /// The 2D view: the editor's 2D camera, the 2D world.
    #[default]
    D2,
    /// The 3D view: the editor's 3D camera, the 3D world.
    D3,
}

impl Dimension {
    /// Both, in the order the toolbar shows them.
    pub const ALL: [Self; 2] = [Self::D2, Self::D3];

    /// The toolbar's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::D2 => "2D",
            Self::D3 => "3D",
        }
    }

    /// The toolbar's tooltip.
    pub fn hint(self) -> &'static str {
        match self {
            Self::D2 => "2D view — the 2D world, through the editor's 2D camera",
            Self::D3 => {
                "3D view — the 3D world, through the editor's 3D camera. Right mouse + WASD \
                 flies, middle mouse orbits, Shift + middle pans, the wheel dollies, F frames \
                 the selection, 1/3/7 look along an axis (Ctrl the other way), 5 toggles \
                 orthographic"
            }
        }
    }
}

/// The view a scene opens in: the one it was `remembered` in, else 3D
/// when it `has_3d`, else the project's `default`.
pub fn choose(remembered: Option<Dimension>, has_3d: bool, default: Dimension) -> Dimension {
    remembered.unwrap_or(if has_3d { Dimension::D3 } else { default })
}

/// Whether `world` holds any `Transform3D`.
pub fn holds_3d(world: &World) -> bool {
    world
        .components::<fanalor_scene::Transform3D>()
        .is_some_and(|all| !all.is_empty())
}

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

/// The view on screen, and what picks the next one.
#[derive(Debug, Default)]
pub struct ViewMemory {
    current: Dimension,
    /// The project folder the two files were read from, once read.
    project: Option<PathBuf>,
    settings: EditorSettings,
    user: UserState,
}

impl ViewMemory {
    /// The view on screen.
    pub fn dimension(&self) -> Dimension {
        self.current
    }

    /// Shows `dimension`, remembering it for `scene` (if it has a file)
    /// in the project whose asset root is `assets`.
    pub fn set(&mut self, dimension: Dimension, scene: Option<&AssetPath>, assets: &Path) {
        self.current = dimension;
        if let Some(scene) = scene {
            self.remember(scene, assets);
        }
    }

    /// Picks the view for the scene just opened (or made, `None`) into
    /// `world`, under `assets`.
    pub fn opened(&mut self, scene: Option<&AssetPath>, world: &World, assets: &Path) {
        self.load(assets);
        let remembered = scene.and_then(|s| self.user.views.get(s.as_str()).copied());
        self.current = choose(remembered, holds_3d(world), self.settings.default_view);
    }

    /// Remembers the view on screen for `scene`, saved or saved as.
    pub fn remember(&mut self, scene: &AssetPath, assets: &Path) {
        self.load(assets);
        if self.user.views.get(scene.as_str()) == Some(&self.current) {
            return;
        }
        self.user
            .views
            .insert(scene.as_str().to_owned(), self.current);
        if let Some(project) = &self.project {
            if let Err(e) = write_user_state(project, &self.user) {
                log::warn!("could not remember the scene's view: {e}");
            }
        }
    }

    /// Reads both files the first time, for the project of `assets`.
    fn load(&mut self, assets: &Path) {
        let project = project_of(assets);
        if self.project.as_ref() == Some(&project) {
            return;
        }
        self.settings = read_or_default(&project.join(EDITOR_SETTINGS));
        self.user = read_or_default(&project.join(USER_STATE));
        self.project = Some(project);
    }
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
fn read_or_default<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> T {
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
fn write_user_state(project: &Path, state: &UserState) -> Result<(), String> {
    let path = project.join(USER_STATE);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = ron::ser::to_string_pretty(state, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;
    use fanalor_scene::Transform3D;

    use super::*;

    #[test]
    fn a_scene_opens_remembered_then_by_its_content_then_by_the_project() {
        use Dimension::{D2, D3};
        assert_eq!(choose(Some(D2), true, D3), D2, "remembered wins");
        assert_eq!(choose(None, true, D2), D3, "a 3D scene opens in 3D");
        assert_eq!(choose(None, false, D3), D3, "else the project's default");
        assert_eq!(choose(None, false, D2), D2);
    }

    #[test]
    fn the_view_is_remembered_per_scene_in_the_user_s_file_and_the_project_sets_the_default() {
        let dir = fanalor_testkit::Scratch::new("fanalor-view-memory");
        let assets = dir.join("assets");
        std::fs::create_dir_all(&assets).expect("assets");
        std::fs::write(dir.join(EDITOR_SETTINGS), "(version: 1, default_view: D3)")
            .expect("editor.ron");
        let scene = AssetPath::new("scenes/a.ron").expect("a path");
        let empty = World::new();

        let mut memory = ViewMemory::default();
        memory.opened(Some(&scene), &empty, &assets);
        assert_eq!(memory.dimension(), Dimension::D3, "editor.ron's default");
        memory.set(Dimension::D2, Some(&scene), &assets);
        let text = std::fs::read_to_string(dir.join(USER_STATE)).expect("written");
        assert!(text.contains("scenes/a.ron"), "{text}");

        // Another session: the scene opens as it was left, a new one by
        // the project's default, a 3D one in 3D.
        let mut next = ViewMemory::default();
        next.opened(Some(&scene), &empty, &assets);
        assert_eq!(next.dimension(), Dimension::D2);
        next.opened(None, &empty, &assets);
        assert_eq!(next.dimension(), Dimension::D3);
        std::fs::write(dir.join(EDITOR_SETTINGS), "(version: 1)").expect("editor.ron");
        let mut fresh = ViewMemory::default();
        let mut world = World::new();
        fresh.opened(None, &world, &assets);
        assert_eq!(fresh.dimension(), Dimension::D2, "2D with no default_view");
        let e = world.spawn();
        world.insert(e, Transform3D::from_translation(Vec3::ONE));
        fresh.opened(None, &world, &assets);
        assert_eq!(fresh.dimension(), Dimension::D3);
    }

    #[test]
    fn a_file_that_will_not_read_is_treated_as_empty() {
        let dir = fanalor_testkit::Scratch::new("fanalor-view-memory-bad");
        let assets = dir.join("assets");
        std::fs::create_dir_all(dir.join(".fanalor")).expect("dir");
        std::fs::write(dir.join(EDITOR_SETTINGS), "(default_view: Sideways)").expect("bad");
        std::fs::write(dir.join(USER_STATE), "not ron at all").expect("bad");
        let mut memory = ViewMemory::default();
        memory.opened(
            Some(&AssetPath::new("scenes/a.ron").expect("a path")),
            &World::new(),
            &assets,
        );
        assert_eq!(memory.dimension(), Dimension::D2);
    }
}
