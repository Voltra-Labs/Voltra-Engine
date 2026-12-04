//! The sprite's colour, draw order, texture and normal map.

mod atlas;

use fanalor_assets::{AssetPath, Textures};
use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_core::ui::TextureId;
use fanalor_render::wgpu;
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::Sprite2D;

use super::active;
use super::mixed::{self, Fields};
use super::particles::Stores;
use super::path_field::{self, PathEdit};

pub(super) fn show(
    ui: &mut Ui,
    sprite: &mut Sprite2D,
    mixed: Fields<'_>,
    stores: Stores<'_>,
    preview: Option<TextureId>,
) -> Option<&'static str> {
    let Stores {
        textures,
        atlases,
        device,
        queue,
    } = stores;
    ui.label(RichText::new(Sprite2D::NAME).strong());

    let mut claim = None;
    egui::Grid::new("sprite").num_columns(2).show(ui, |ui| {
        // A colour button has no mixed state: the label carries it, and a
        // dash across the swatch.
        mixed::label(ui, "colour", mixed.field("color"));
        // The colour is edited inside a popup, so the button itself is never
        // dragged or focused while the value moves and [`active`] would report
        // nothing — one entry per frame of the pick. The popup's id is
        // `ui.auto_id_with("popup")` taken before the button is allocated
        // (egui-0.35 `widgets/color_picker.rs:519`), and `auto_id_with` does
        // not advance the counter, so reading it here gives the same id the
        // widget will derive a line later.
        let popup = ui.auto_id_with("popup");
        let response = crate::panels::colour_edit::rgba(ui, &mut sprite.color);
        if mixed.field("color") {
            crate::panels::colour_edit::mark_mixed(ui, &response);
        }
        if egui::Popup::is_id_open(ui.ctx(), popup) || response.changed() {
            claim = claim.or(Some("Set colour"));
        }
        ui.end_row();

        ui.label("sort order");
        let order = DragValue::new(&mut sprite.sort_order);
        let path = vec![Step::Field("sort_order")];
        claim = claim.or(active(
            &mixed::drag(ui, order, mixed, path),
            "Set sort order",
        ));
        ui.end_row();
    });

    ui.separator();
    claim = claim.or(texture_ui(ui, sprite, textures, device, queue));
    claim = claim.or(normal_map_ui(ui, sprite, textures, device, queue));
    claim = claim.or(super::light_layers::show(
        ui,
        "sprite_light_layers",
        "light layers",
        "lit only by lights sharing one of these",
        &mut sprite.light_layers,
    ));
    ui.separator();
    claim.or(atlas::show(ui, sprite, atlases, preview, mixed))
}

/// The texture path editor.
fn texture_ui(
    ui: &mut Ui,
    sprite: &mut Sprite2D,
    textures: &mut Textures,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Option<&'static str> {
    ui.label(RichText::new("Texture").strong());

    let committed = committed_path(sprite);
    let path = match path_field::show(ui, "texture_path", "path/to/texture.png", &committed)? {
        PathEdit::Cleared => None,
        PathEdit::Set(path) => Some(path),
    };
    sprite.set_texture(path, textures, device, queue);
    Some("Set texture")
}

/// The normal map path editor: the same field as the texture's, read as
/// data by the lights with a height.
fn normal_map_ui(
    ui: &mut Ui,
    sprite: &mut Sprite2D,
    textures: &mut Textures,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Option<&'static str> {
    ui.label("normal map")
        .on_hover_text("shades the sprite by the angle of lights that have a height");
    let committed = sprite
        .normal_map
        .as_ref()
        .map(AssetPath::as_str)
        .unwrap_or("")
        .to_owned();
    let path = match path_field::show(ui, "normal_map_path", "path/to/normal.png", &committed)? {
        PathEdit::Cleared => None,
        PathEdit::Set(path) => Some(path),
    };
    sprite.set_normal_map(path, textures, device, queue);
    Some("Set normal map")
}

/// The path a sprite is actually showing, as the text box spells it.
fn committed_path(sprite: &Sprite2D) -> String {
    sprite
        .texture
        .as_ref()
        .map(AssetPath::as_str)
        .unwrap_or("")
        .to_owned()
}
