//! What the editor tools take: each tool's arguments, as the MCP client
//! sends them.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorSpawnArgs {
    #[serde(default)]
    pub name: Option<String>,
    /// An id or a path of names.
    #[serde(default)]
    pub parent: Option<String>,
    /// Registered component name → RON.
    #[serde(default)]
    pub components: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorEntityArgs {
    /// An id, or a path of names from a root ("Player/Arm").
    pub entity: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorReparentArgs {
    pub entity: String,
    /// Absent makes it a root.
    #[serde(default)]
    pub parent: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorRenameArgs {
    pub entity: String,
    pub name: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorComponentSetArgs {
    pub entity: String,
    pub component: String,
    pub ron: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorComponentArgs {
    pub entity: String,
    pub component: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorSelectArgs {
    /// Ids or name paths, the last the primary; empty clears the selection.
    pub entities: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HistoryAction {
    Undo,
    Redo,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorHistoryArgs {
    pub action: HistoryAction,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlayAction {
    Play,
    Pause,
    Step,
    Stop,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorPlayArgs {
    pub action: PlayAction,
    /// For `step`: how many fixed steps; 1 by default.
    #[serde(default)]
    pub frames: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorSaveArgs {
    /// Where to save instead of the scene's own file; it becomes its file.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorOpenArgs {
    /// The scene's asset path ("scenes/level.ron").
    pub path: String,
    /// Throw away the open scene's unsaved changes.
    #[serde(default)]
    pub discard_changes: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorNewArgs {
    /// Throw away the open scene's unsaved changes.
    #[serde(default)]
    pub discard_changes: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorProfileArgs {
    /// How many recent frames to summarise; 120 (two seconds) by default,
    /// at most 600.
    #[serde(default = "two_seconds")]
    pub frames: u32,
}

fn two_seconds() -> u32 {
    120
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorInputArgs {
    /// The input map's action.
    pub action: String,
    /// How many frames to hold it.
    pub frames: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorViewCamera3DArgs {
    /// Where the eye goes, [x, y, z] metres; kept when absent.
    #[serde(default)]
    pub position: Option<[f32; 3]>,
    /// What it looks at and orbits, [x, y, z] metres; kept when absent.
    #[serde(default)]
    pub target: Option<[f32; 3]>,
    /// "perspective" or "orthographic"; kept when absent.
    #[serde(default)]
    pub projection: Option<String>,
}
