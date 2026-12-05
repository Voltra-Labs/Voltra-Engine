//! The editor's comforts through the bridge: the grid and snapping, the
//! Console's lines, and the project settings files.

use fanalor_bridge::Command;
use fanalor_core::UiFrame;
use serde_json::{json, Value};

use crate::editor::Editor;

pub(super) fn apply(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    command: &Command,
) -> Result<Value, String> {
    match command {
        Command::Snap {
            enabled,
            step,
            angle,
            scale,
        } => {
            let snap = &mut editor.snap;
            if let Some(v) = enabled {
                snap.enabled = *v;
            }
            for (field, value) in [
                (&mut snap.step, step),
                (&mut snap.angle, angle),
                (&mut snap.scale, scale),
            ] {
                if let Some(v) = value.filter(|v| v.is_finite() && *v > 0.0) {
                    *field = v;
                }
            }
            Ok(json!({
                "enabled": snap.enabled,
                "step": snap.step,
                "angle": snap.angle,
                "scale": snap.scale,
            }))
        }
        Command::Console {
            level,
            filter,
            last,
        } => {
            editor.console.read();
            let level = match level.as_deref() {
                Some(name) => crate::console::level_named(name)
                    .ok_or_else(|| format!("{name:?} is no log level"))?,
                None => log::Level::Info,
            };
            let lines: Vec<Value> = editor
                .console
                .shown(level, filter.as_deref().unwrap_or(""))
                .map(|line| {
                    json!({
                        "level": line.level.to_string(),
                        "target": line.target,
                        "message": line.message,
                    })
                })
                .collect();
            let skip = lines.len().saturating_sub(last.unwrap_or(usize::MAX));
            Ok(json!({ "lines": lines[skip..] }))
        }
        Command::Settings { file, text } => {
            let which = crate::project_settings::SettingsFile::named(file)
                .ok_or_else(|| format!("{file:?} is not input, layers, buses or build"))?;
            let assets = frame.textures.root().to_path_buf();
            match text {
                Some(text) => {
                    let path = crate::project_settings::write(which, &assets, text)?;
                    Ok(json!({ "saved": path.display().to_string() }))
                }
                None => {
                    let text = crate::project_settings::read(which, &assets)?;
                    Ok(json!({ "path": which.path(&assets).display().to_string(), "text": text }))
                }
            }
        }
        _ => Err("not a comfort command (a bridge bug)".into()),
    }
}
