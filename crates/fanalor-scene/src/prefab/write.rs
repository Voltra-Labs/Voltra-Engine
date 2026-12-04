//! Writing an entity and its descendants to disk as a prefab.

use std::fmt;

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};

use super::cycle::{nested_in, reaches};
use super::{fragment, Prefabs};
use crate::format::{ComponentRegistry, SceneError};

/// Why a prefab was not written.
#[derive(Debug)]
pub enum WriteError {
    /// Reading the entities or writing the file failed.
    Scene(SceneError),
    /// The selection holds an instance of `through`, which is `target` or
    /// holds one — writing it would make `target` contain itself.
    Cycle {
        /// The prefab being written.
        target: AssetPath,
        /// The prefab the selection holds an instance of, which leads back to `target`.
        through: AssetPath,
    },
    /// The target is a model (`.gltf`, `.glb`): its prefab is made from
    /// the file, which only an exporter writes. An instance of it is
    /// changed through its import settings, or by its overrides.
    Model(AssetPath),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scene(e) => e.fmt(f),
            Self::Cycle { target, through } if target == through => {
                write!(f, "{} would contain an instance of itself", target.as_str())
            }
            Self::Cycle { target, through } => write!(
                f,
                "{} would contain itself through {}",
                target.as_str(),
                through.as_str()
            ),
            Self::Model(path) => write!(
                f,
                "{} is a model: its exporter writes it; change its import settings instead",
                path.as_str()
            ),
        }
    }
}

impl std::error::Error for WriteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Scene(e) => Some(e),
            Self::Cycle { .. } | Self::Model(_) => None,
        }
    }
}

impl From<SceneError> for WriteError {
    fn from(e: SceneError) -> Self {
        Self::Scene(e)
    }
}

/// Writes `root` and its descendants to `target` under `prefabs`' root, and
/// refreshes the cached copy.
///
/// See [`fragment`] for what the file holds. Refused with nothing written
/// when it would nest `target` inside itself, directly or through another
/// prefab; see [`reaches`], or when `target` is a model
/// ([`WriteError::Model`]). The write is atomic, like a scene save.
///
/// Refreshed here rather than left to the file watcher: whoever writes a
/// prefab is about to spawn it, and the watcher's event arrives frames later.
/// A path nothing has loaded is left unloaded. Answers what that refresh
/// read again — the file and every loaded prefab that follows it, what
/// [`Prefabs::reload`] answers — for the caller to bring their instances in
/// step ([`super::sync_sources`]); a reload of its own after this one finds
/// nothing changed.
pub fn write(
    world: &World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    root: Entity,
    target: &AssetPath,
) -> Result<Vec<AssetPath>, WriteError> {
    if crate::model::is_model(target) {
        return Err(WriteError::Model(target.clone()));
    }
    let file = fragment(world, registry, root)?;

    if let Some(through) = reaches(prefabs, nested_in(&file), target) {
        return Err(WriteError::Cycle {
            target: target.clone(),
            through,
        });
    }

    let path = prefabs.root().join(target.as_str());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(SceneError::Io)?;
    }
    crate::format::write(&file, &path)?;
    Ok(prefabs.reload(target))
}
