//! The View menu: which view the viewport shows, and the 3D view's
//! toggles — the preview light, the cascade debug view, the projection,
//! the axis views and framing — each also on a key or the toolbar.

use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::view3d::camera::AxisView;
use crate::view3d::dimension::Dimension;

pub(super) fn show(editor: &mut Editor, ui: &mut Ui, frame: &UiFrame<'_>) {
    for dimension in Dimension::ALL {
        let on = editor.views.dimension() == dimension;
        if ui
            .radio(on, format!("{} view", dimension.label()))
            .on_hover_text(dimension.hint())
            .clicked()
        {
            let assets = frame.textures.root().to_path_buf();
            editor.views.set(dimension, editor.document.path(), &assets);
            ui.close();
        }
    }
    ui.separator();
    let three = editor.views.dimension() == Dimension::D3;
    ui.add_enabled_ui(three, |ui| {
        let view = &mut editor.view3d;
        ui.checkbox(&mut view.preview, "Preview sun and sky")
            .on_hover_text(
                "a sun and a sky for a scene with no light or environment of its own, in the \
                 editor only, never saved",
            );
        ui.checkbox(&mut view.cascade_tint, "Cascade debug view")
            .on_hover_text(
                "tint lit surfaces by the shadow cascade they read: red, green, blue, yellow, \
                 nearest first",
            );
        ui.checkbox(&mut view.camera.orthographic, "Orthographic (5)");
        ui.menu_button("Look along", |ui| {
            for axis in AxisView::ALL {
                let keys = match axis {
                    AxisView::Front => "1",
                    AxisView::Back => "Ctrl+1",
                    AxisView::Right => "3",
                    AxisView::Left => "Ctrl+3",
                    AxisView::Top => "7",
                    AxisView::Bottom => "Ctrl+7",
                };
                if ui
                    .add(egui::Button::new(axis.label()).shortcut_text(keys))
                    .clicked()
                {
                    view.camera.set_axis_view(axis);
                    ui.close();
                }
            }
        });
        if ui
            .add(egui::Button::new("Frame selection").shortcut_text("F"))
            .clicked()
        {
            let (width, height) = frame.viewport_size();
            let aspect = width.max(1) as f32 / height.max(1) as f32;
            let (center, radius) =
                crate::view3d::bounds::framed(frame.world, editor.selection.iter(), &|path| {
                    frame.meshes().and_then(|meshes| meshes.bounds_of(path))
                })
                .unwrap_or(crate::view3d::bounds::NOTHING_TO_FRAME);
            editor.view3d.camera.frame(center, radius, aspect);
            ui.close();
        }
    })
    .response
    .on_disabled_hover_text("the 3D view's: switch to it first");
}
