//! The editor's end of the bridge: requests from `fanalor-mcp`, applied in
//! the frame.
//!
//! Off unless the editor was started with `--bridge`. Each frame, after the
//! history has watched and before any panel draws, every request that
//! arrived is applied and answered: an edit only while editing, as one undo
//! entry under an "AI: …" label, so a person's Ctrl+Z takes it back like
//! their own; play, step and stop through the toolbar's own paths; a
//! screenshot from the viewport as this frame drew it; the 3D view's camera
//! placed as a person would fly it.

mod atlas;
mod comforts;
mod drag3d;
mod edits;
mod prefab_mode;
mod read;
mod search;
mod tiles;
mod unsaved;
mod view3d;

use base64::Engine;
use fanalor_bridge::{Command, Pending};
use fanalor_core::UiFrame;
use serde_json::{json, Value};

use crate::editor::Editor;
use crate::play::PlayState;
use crate::scene_file;
use crate::selection::Selection;
use unsaved::{keep_unsaved, not_in_prefab_mode};

/// Applies and answers whatever arrived since last frame.
pub(crate) fn serve(editor: &mut Editor, frame: &mut UiFrame<'_>) {
    let Some(server) = editor.bridge.as_ref() else {
        return;
    };
    let pending: Vec<Pending> = server.poll();
    for request in pending {
        let result = apply(editor, frame, &request.command);
        request.answer(result);
    }
}

fn apply(editor: &mut Editor, frame: &mut UiFrame<'_>, command: &Command) -> Result<Value, String> {
    let editing = editor.play.state() == PlayState::Editing;
    match command {
        Command::Status => Ok(json!({
            "scene": editor.document.path().map(|path| path.as_str()),
            "unsaved_changes": editor.document.is_dirty(&editor.history),
            "play": format!("{:?}", editor.play.state()),
            "selection": editor.selection.ids(frame.world).iter().map(|id| id.0.to_string()).collect::<Vec<_>>(),
            "entities": frame.world.query::<fanalor_scene::SceneId>().count(),
            "undo": editor.history.undo_label(),
            "redo": editor.history.redo_label(),
            // The documents a prefab is open over, the scene first; empty
            // outside prefab mode.
            "prefab_trail": editor.prefab_mode.trail().collect::<Vec<_>>(),
            // Which view the viewport shows: "2D" or "3D".
            "view": editor.views.dimension().label(),
        })),
        Command::Read => read::entities(frame.world, &editor.registry),
        Command::Snap { .. } | Command::Console { .. } | Command::Settings { .. } => {
            comforts::apply(editor, frame, command)
        }
        Command::Spawn { .. }
        | Command::Drag { .. }
        | Command::Delete { .. }
        | Command::Reparent { .. }
        | Command::Rename { .. }
        | Command::ComponentSet { .. }
        | Command::ComponentRemove { .. } => {
            if !editing {
                return Err(
                    "the editor is playing: stop first, edits land in the authored scene".into(),
                );
            }
            let answer = edits::apply(editor, frame.world, frame.prefabs, command)?;
            // What the edit wrote names its texture, atlas, font or clip by
            // path; the handles that draw them are this session's, so they
            // are looked up now — or a textured sprite spawned here draws
            // the placeholder and a text nothing, with no word why.
            frame.resolve_scene_assets();
            Ok(answer)
        }
        Command::Select { entities } => {
            let mut ids = Vec::new();
            for reference in entities {
                let entity =
                    fanalor_scene::edit::find(frame.world, reference).map_err(|e| e.to_string())?;
                if let Some(&id) = frame.world.get::<fanalor_scene::SceneId>(entity) {
                    ids.push(id);
                }
            }
            editor.selection = Selection::from_ids(frame.world, &ids);
            Ok(json!({ "selected": ids.len() }))
        }
        Command::Undo => {
            let label = editor.history.undo_label();
            if label.is_none() {
                return Err("nothing to undo".into());
            }
            editor.undo(frame);
            Ok(json!({ "undone": label }))
        }
        Command::Redo => {
            let label = editor.history.redo_label();
            if label.is_none() {
                return Err("nothing to redo".into());
            }
            editor.redo(frame);
            Ok(json!({ "redone": label }))
        }
        Command::Save { path } => {
            if !editing {
                return Err(
                    "the editor is playing: stop first, so the authored scene is saved".into(),
                );
            }
            let path = match path {
                Some(text) => {
                    let path = scene_file::scene_path(text)?;
                    scene_file::save_as(editor, frame, path.clone())?;
                    path
                }
                None => scene_file::save(editor, frame)
                    .map_err(|e| format!("{e} (pass a path to save it as)"))?,
            };
            Ok(json!({ "saved": path.as_str() }))
        }
        Command::Open {
            path,
            discard_changes,
        } => {
            let path = scene_file::scene_path(path)?;
            not_in_prefab_mode(editor)?;
            keep_unsaved(editor, *discard_changes)?;
            scene_file::open(editor, frame, &path)?;
            Ok(json!({
                "opened": path.as_str(),
                "entities": frame.world.query::<fanalor_scene::SceneId>().count(),
            }))
        }
        Command::New { discard_changes } => {
            not_in_prefab_mode(editor)?;
            keep_unsaved(editor, *discard_changes)?;
            scene_file::new_scene(editor, frame);
            Ok(json!({ "new": true }))
        }
        Command::Play => {
            editor.start_play(frame);
            Ok(json!({ "play": format!("{:?}", editor.play.state()) }))
        }
        Command::Pause => {
            if editing {
                return Err("the editor is not playing".into());
            }
            editor.pause_play(frame);
            Ok(json!({ "play": format!("{:?}", editor.play.state()) }))
        }
        Command::Step { frames } => {
            if editing {
                return Err("play first: a step runs the paused game".into());
            }
            if editor.play.state() == PlayState::Playing {
                editor.pause_play(frame);
            }
            for _ in 0..(*frames).clamp(1, 600) {
                editor.step_play(frame);
            }
            Ok(json!({ "stepped": (*frames).clamp(1, 600) }))
        }
        Command::Stop => {
            let stopped = editor.stop_play(frame);
            Ok(json!({ "stopped": stopped }))
        }
        Command::Input { action, frames } => {
            if editing {
                return Err("input reaches a running game: play first".into());
            }
            if !frame.hold_action(action, (*frames).clamp(1, 6000)) {
                return Err(format!("the input map has no binding for {action:?}"));
            }
            Ok(json!({ "holding": action, "frames": frames }))
        }
        Command::AtlasOpen { .. }
        | Command::AtlasRead
        | Command::AtlasSlice { .. }
        | Command::AtlasRegion { .. }
        | Command::AtlasUndo
        | Command::AtlasRedo
        | Command::AtlasSave { .. } => atlas::apply(editor, frame, command),
        Command::TilePick { .. }
        | Command::TileStamp { .. }
        | Command::TilePaint { .. }
        | Command::TileRead { .. } => tiles::apply(editor, frame, command),
        Command::PackAtlas { folder, trim } => {
            let folder = fanalor_assets::AssetPath::new(folder).map_err(|e| e.to_string())?;
            let (atlas, report) = crate::pack_atlas::pack(frame, &folder, *trim)?;
            editor.assets.refresh();
            Ok(json!({
                "atlas": atlas.as_str(),
                "sheet": report.texture.as_ref().map(|path| path.as_str()),
                "regions": report.regions,
                "size": [report.size.x, report.size.y],
                "gone": report.gone,
            }))
        }
        Command::PrefabOpen { .. }
        | Command::PrefabClose { .. }
        | Command::PrefabVariant { .. } => prefab_mode::apply(editor, frame, command),
        Command::HierarchySearch { .. } | Command::AssetSearch { .. } => {
            search::apply(editor, frame, command)
        }
        Command::Profile { frames, record } => {
            if let Some(record) = record {
                fanalor_profile::set_enabled(*record);
            }
            let mut answer = fanalor_bridge::profile::to_json(&fanalor_profile::summary(
                (*frames).clamp(1, fanalor_profile::HISTORY as u32) as usize,
            ));
            answer["recording"] = json!(fanalor_profile::is_enabled());
            answer["frames_recorded"] = json!(fanalor_profile::frames_recorded());
            Ok(answer)
        }
        Command::NetPlay {
            clients,
            latency_ms,
            jitter_ms,
            loss,
            bandwidth,
        } => {
            let settings = crate::netplay::Settings {
                clients: *clients,
                latency_ms: *latency_ms,
                jitter_ms: *jitter_ms,
                loss: *loss,
                bandwidth: *bandwidth,
            };
            crate::netplay::configure(editor, settings)?;
            Ok(crate::netplay::status(editor, frame))
        }
        Command::ViewCamera3D {
            position,
            target,
            projection,
        } => view3d::camera(editor, frame, *position, *target, projection.as_deref()),
        Command::Screenshot => picture(&frame.capture_viewport()),
        Command::CameraInset => {
            let shot = frame.capture_view_3d_inset().ok_or_else(|| {
                "no camera inset: select a Camera3D in the 3D view, and let a frame draw it"
                    .to_owned()
            })?;
            picture(&shot)
        }
    }
}

/// `shot` as the bridge answers a picture: its size and its PNG in base64.
fn picture(shot: &fanalor_core::Screenshot) -> Result<Value, String> {
    let png = shot.png_bytes().map_err(|e| e.to_string())?;
    Ok(json!({
        "width": shot.width,
        "height": shot.height,
        "png_base64": base64::engine::general_purpose::STANDARD.encode(png),
    }))
}
