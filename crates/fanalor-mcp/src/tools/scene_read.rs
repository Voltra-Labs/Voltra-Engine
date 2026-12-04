//! A scene file, as entities with their components in RON.

use fanalor_scene::{Name, Parent};
use serde_json::{json, Map, Value};

use super::{ToolError, ToolResult};
use crate::Project;

/// The scene at `path`: every entity's id, name, parent's id and
/// components, each component as the RON the file holds — what
/// `component_set` takes back — and the project's light units; under
/// physical ones, each light's stored energy in lux, lumens and candela,
/// or nits (`photometric`, by component).
pub fn scene_read(project: &Project, path: &str) -> ToolResult {
    let (asset, full) = project.resolve(path).map_err(ToolError::from_cause)?;
    let text = std::fs::read_to_string(&full)
        .map_err(|e| ToolError(format!("{}: {e}", asset.as_str())))?;
    // Through the engine's reader, so an older file answers with the names
    // a component tool takes now.
    let file = fanalor_scene::format::parse(&text)
        .map_err(|e| ToolError(format!("{}: {e}", asset.as_str())))?;
    let units = super::photometric::light_units(project.assets());
    let entities: Vec<Value> = file
        .entities
        .iter()
        .map(|record| {
            let name = record
                .components
                .get(Name::NAME)
                .and_then(|raw| raw.into_rust::<Name>().ok())
                .map(|name| name.as_str().to_owned());
            let parent = record
                .components
                .get(Parent::NAME)
                .and_then(|raw| raw.into_rust::<Parent>().ok())
                .map(|parent| parent.id.0.to_string());
            let components: Map<String, Value> = record
                .components
                .iter()
                .map(|(name, raw)| (name.clone(), Value::String(raw.get_ron().to_owned())))
                .collect();
            let mut entity = json!({
                "id": record.id.0.to_string(),
                "name": name,
                "parent": parent,
                "components": components,
            });
            let photometric: Map<String, Value> = if units == fanalor_scene::LightUnits::Physical {
                record
                    .components
                    .iter()
                    .filter_map(|(name, raw)| {
                        super::photometric::describe(name, raw)
                            .map(|text| (name.clone(), Value::String(text)))
                    })
                    .collect()
            } else {
                Map::new()
            };
            if !photometric.is_empty() {
                entity["photometric"] = Value::Object(photometric);
            }
            entity
        })
        .collect();
    Ok(json!({
        "path": asset.as_str(),
        "version": file.version,
        "light_units": format!("{units:?}"),
        "entities": entities,
    }))
}
