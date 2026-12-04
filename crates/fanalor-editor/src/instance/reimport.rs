//! A model's instances brought in step with its import settings, just
//! saved.
//!
//! **Not an undo entry** — Unity's Apply of import settings is not one
//! either. The settings are a file beside the model, not the scene: an
//! Undo that put the instances back while the file stays written would
//! leave them out of step with it until its next change. The frame that
//! saves records nothing ([`History::skip_frame`]), so the sync is not
//! taken for an edit of the selected instance either; entries recorded
//! before it stay, and undo what they did.

use fanalor_assets::AssetPath;
use fanalor_core::UiFrame;
use fanalor_ecs::World;
use fanalor_scene::prefab::{self, Prefabs, SyncReport};
use fanalor_scene::ComponentRegistry;

use crate::editor::Editor;
use crate::undo::History;

/// Reads the model at `model` again and brings every instance of it in
/// step, keeping what each overrides; answers what the sync did — what it
/// despawned an override with included ([`SyncReport::lost`]).
pub(crate) fn reimport(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    model: &AssetPath,
) -> SyncReport {
    let report = reimport_in(
        frame.world,
        &editor.registry,
        frame.prefabs,
        &mut editor.history,
        model,
    );
    frame.resolve_assets_of(&report.touched);
    editor.selection.retain_alive(frame.world);
    report
}

/// [`reimport`] on a world and its store, telling `history` to record
/// nothing of this frame.
fn reimport_in(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    history: &mut History,
    model: &AssetPath,
) -> SyncReport {
    let changed = prefabs.reload(model);
    let report = prefab::sync_sources(world, registry, prefabs, &changed);
    history.skip_frame();
    report
}

#[cfg(test)]
mod tests;
