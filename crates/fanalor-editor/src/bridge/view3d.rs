//! The 3D view through the bridge: `view_camera_3d` shows it and places
//! its camera, as a person would by flying there.

use fanalor_core::UiFrame;
use fanalor_render::glam::Vec3;
use serde_json::{json, Value};

use crate::editor::Editor;
use crate::view3d::camera::ViewportCamera3D;
use crate::view3d::dimension::Dimension;

/// Shows the 3D view, its eye at `position` looking at `target` and
/// projecting as `projection`, each kept when `None`, and answers the
/// camera. Refuses, changing nothing, a projection it does not know or a
/// position that is not a number.
pub(super) fn camera(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    position: Option<[f32; 3]>,
    target: Option<[f32; 3]>,
    projection: Option<&str>,
) -> Result<Value, String> {
    let orthographic = match projection {
        None => None,
        Some("perspective") => Some(false),
        Some("orthographic") => Some(true),
        Some(other) => {
            return Err(format!(
                "{other:?} is no projection: perspective or orthographic"
            ))
        }
    };
    let mut camera = editor.view3d.camera;
    let eye = position.map_or(camera.eye(), Vec3::from);
    let looked_at = target.map_or(camera.pivot(), Vec3::from);
    if (position.is_some() || target.is_some()) && !camera.look_at(eye, looked_at) {
        return Err("the position and the target must be numbers".into());
    }
    if let Some(orthographic) = orthographic {
        camera.orthographic = orthographic;
    }
    editor.view3d.camera = camera;
    let assets = frame.textures.root().to_path_buf();
    editor
        .views
        .set(Dimension::D3, editor.document.path(), &assets);
    Ok(answer(&camera))
}

/// The camera as the bridge answers it.
pub(super) fn answer(camera: &ViewportCamera3D) -> Value {
    json!({
        "view": "3D",
        "position": camera.eye().to_array(),
        "target": camera.pivot().to_array(),
        "distance": camera.distance(),
        "fly_speed": camera.fly_speed(),
        "projection": if camera.orthographic { "orthographic" } else { "perspective" },
    })
}
