//! The surface material a mesh draws through, its file edited in place —
//! the standard block, and a custom surface's shader, uniforms and
//! textures — with a live preview on a lit sphere.
//!
//! The file is shared by every mesh naming it, so its edits are not the
//! scene's: see [`SurfaceDoc`] for when they are written.

use fanalor_assets::{AssetPath, MaterialDomain};
use fanalor_core::egui::{self, RichText, Ui};
use fanalor_core::UiFrame;

use crate::surface_doc::SurfaceDoc;

mod custom;
mod fields;

/// Points a side the preview is drawn at.
const PREVIEW: f32 = 128.0;

/// The file at `path` — opened into `slot` when it is not the one open —
/// as fields per block, the preview beside them. Edits go to the file when
/// they settle; nothing here is an edit of the scene.
pub(super) fn show(
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    slot: &mut Option<SurfaceDoc>,
    path: &AssetPath,
    units: fanalor_scene::LightUnits,
) {
    let root = frame.textures.root().to_path_buf();
    let revision = revision(frame, path);
    // Another file: the open one's draft is written first, then this one
    // read. This one changed on disk (a text editor, a hot reload) with
    // nothing unsaved here: read again rather than write a stale draft
    // over it.
    let opened =
        SurfaceDoc::switch_to(slot, &root, path, frame.materials.as_deref_mut()).and_then(|()| {
            match slot.as_mut() {
                Some(doc) if doc.seen.is_none() => {
                    doc.seen = revision;
                    Ok(())
                }
                Some(doc) if !doc.is_unsaved() && doc.seen != revision => {
                    doc.reread(&root)?;
                    doc.seen = revision;
                    Ok(())
                }
                _ => Ok(()),
            }
        });
    if let Err(error) = opened {
        *slot = None;
        ui.label(
            RichText::new(format!("cannot open it: {error}"))
                .color(ui.visuals().error_fg_color)
                .small(),
        );
        return;
    }
    let Some(doc) = slot.as_mut() else {
        return;
    };
    if doc.domain() != MaterialDomain::Surface {
        ui.label(
            RichText::new("a sprite material: the mesh draws the default white standard")
                .color(ui.visuals().warn_fg_color)
                .small(),
        );
        return;
    }
    // What the draft draws, its own shader composed and checked when it
    // changes. Why it cannot be drawn as written — a shader that will not
    // compile (drawn as its standard block), a texture path that is no
    // asset path — said as the draw list says it: the draft's own reason,
    // or the store's for the file as saved.
    let drawn = doc.drawn(&root, revision);
    let error = drawn.error.clone().or_else(|| {
        frame
            .materials
            .as_deref()
            .and_then(|m| m.by_path_handle(path).and_then(|h| m.get(h)))
            .and_then(|m| m.error.clone())
            .filter(|_| !doc.is_unsaved())
    });
    if let Some(error) = error {
        ui.label(
            RichText::new(error)
                .color(ui.visuals().error_fg_color)
                .small()
                .monospace(),
        );
    }
    ui.label(
        RichText::new("edits the file: every mesh naming it changes")
            .weak()
            .small(),
    );
    match drawn.source {
        Ok(source) => {
            let pixels = (PREVIEW * ui.ctx().pixels_per_point()).round() as u32;
            let key = format!("inspector/{}", path.as_str());
            match frame.surface_preview(&key, pixels, &source) {
                Some(id) => {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                        id,
                        egui::vec2(PREVIEW, PREVIEW),
                    )));
                }
                None => {
                    ui.allocate_space(egui::vec2(PREVIEW, PREVIEW));
                }
            }
        }
        Err(error) => {
            ui.label(
                RichText::new(error)
                    .color(ui.visuals().error_fg_color)
                    .small(),
            );
        }
    }
    fields::show(ui, doc.standard_mut(), units);
    custom::show(ui, doc);
    // Written once the pointer is let go, no popup is open and nothing is
    // being typed: one write per gesture, not one a frame of a drag.
    let ctx = ui.ctx().clone();
    let busy = ctx.dragged_id().is_some()
        || egui::Popup::is_any_open(&ctx)
        || ctx.egui_wants_keyboard_input();
    if doc.settle(&root, frame.materials.as_deref_mut(), busy) {
        log::info!("saved {}", path.as_str());
        doc.seen = self::revision(frame, path);
    }
    if let Some(error) = doc.error() {
        ui.label(
            RichText::new(format!("not saved: {error}"))
                .color(ui.visuals().error_fg_color)
                .small(),
        );
    } else if doc.is_unsaved() {
        ui.label(RichText::new("unsaved…").weak().small());
    }
}

/// The store's revision of the material at `path`, once loaded.
fn revision(frame: &UiFrame<'_>, path: &AssetPath) -> Option<u64> {
    let materials = frame.materials.as_deref()?;
    let handle = materials.by_path_handle(path)?;
    materials.get(handle).map(|m| m.revision)
}
