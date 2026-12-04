//! Putting a new entity into the scene, as one undo entry.
//!
//! Here rather than in the panel that first needed it: the menu bar spawns from
//! a click on a button, the asset browser spawns from a texture or a prefab
//! dropped on the viewport, and all of them have to produce the same entities
//! and the same single history entry. A second copy of "spawn, select, commit"
//! would drift.

mod hud;
mod hud_controls;
mod hud_menus;
mod light;
mod shapes;
mod skeleton;
mod text;

pub(crate) use hud::{hud_button, hud_column, hud_panel, hud_text, particles};
pub(crate) use hud_controls::{hud_scroll_list, hud_slider, hud_text_field, hud_toggle};
pub(crate) use hud_menus::{hud_dropdown, hud_tabs};
pub(crate) use light::{global_light, light};
pub(crate) use shapes::{line, polygon, trail};
pub(crate) use skeleton::{child_bone, skeleton, skinned_sprite};
pub(crate) use text::text;

use fanalor_assets::AssetPath;
use fanalor_core::UiFrame;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{
    prefab, AudioSource, Camera2D, Collider2D, ComponentRegistry, Name, Placement, RigidBody2D,
    SceneId, Sprite2D, Tilemap, Transform2D,
};

use crate::editor::Editor;
use crate::undo::SceneView;

/// How big a freshly spawned sprite is, in world units.
///
/// Small enough that a few fit on screen at the default zoom, and not so small
/// that the gizmo's handles cover it.
pub(crate) const DEFAULT_SCALE: f32 = 0.4;

/// Runs `spawn`, selects what it made, and records the whole thing as one entry.
///
/// A spawn has no id to name when the edit opens, so the id can only be handed
/// to the commit — which is what `commit_including` is for, and what makes the
/// undo of a spawn a despawn.
pub(crate) fn record(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    label: &'static str,
    spawn: impl FnOnce(&mut UiFrame<'_>) -> Entity,
) {
    record_all(editor, frame, label, |frame, _| {
        let entity = spawn(frame);
        (vec![entity], Some(entity))
    });
}

/// [`record`] for a spawn that makes several entities at once: every one of
/// them goes into the same entry, so one undo takes the whole lot back out.
///
/// `spawn` answers what it made and which of it to select, and is handed the
/// editor's registry for a spawn that reads components from a file.
pub(crate) fn record_all(
    editor: &mut Editor,
    frame: &mut UiFrame<'_>,
    label: &'static str,
    spawn: impl FnOnce(&mut UiFrame<'_>, &ComponentRegistry) -> (Vec<Entity>, Option<Entity>),
) {
    let view = SceneView {
        world: frame.world,
        registry: &editor.registry,
        selected: editor.selection.ids(frame.world),
    };
    editor.history.begin(label, view, []);

    let (entities, selected) = spawn(frame, &editor.registry);
    if selected.is_some() {
        editor.selection.set(selected);
    }

    let ids: Vec<SceneId> = entities
        .iter()
        .filter_map(|&entity| frame.world.get::<SceneId>(entity).copied())
        .collect();
    let view = SceneView {
        world: frame.world,
        registry: &editor.registry,
        selected: editor.selection.ids(frame.world),
    };
    editor.history.commit_including(view, ids);
}

/// Spawns a copy of the prefab at `path` with its roots around `at` — a
/// 2D or a 3D transform, from the 2D view's drop or the 3D view's — and
/// answers what it made and its first root to select.
///
/// Through the store the game's ticks spawn from, so a prefab edited on disk
/// drops as it now is. A file that will not read is logged and drops nothing:
/// the drop is a gesture, and an error dialogue for it would be the only one
/// in the editor. The spawned sprites and sources are resolved on the spot —
/// they are drawn this very frame.
pub(crate) fn prefab(
    frame: &mut UiFrame<'_>,
    registry: &ComponentRegistry,
    at: impl Into<Placement>,
    path: &AssetPath,
) -> (Vec<Entity>, Option<Entity>) {
    let handle = frame.prefabs.load(path);
    let spawned = prefab::spawn(frame.world, registry, frame.prefabs.get(handle), at);
    match spawned {
        Ok(instance) => {
            frame.resolve_assets_of(&instance.entities);
            let root = instance.root();
            (instance.entities, root)
        }
        Err(e) => {
            log::error!("could not drop {}: {e}", path.as_str());
            (Vec::new(), None)
        }
    }
}

/// Drops a white unit sprite at `at`, ready to be moved.
pub(crate) fn sprite(frame: &mut UiFrame<'_>, name: &str, at: Vec2) -> Entity {
    let entity = frame.world.spawn();
    frame.world.insert(entity, SceneId::new());
    // Named on spawn, the way Unity names a new object after what made it. The
    // hierarchy is unreadable when every row says `Entity 7`.
    frame.world.insert(entity, Name::new(name));
    frame.world.insert(
        entity,
        Transform2D::from_translation(at).with_scale(Vec2::splat(DEFAULT_SCALE)),
    );
    frame.world.insert(entity, Sprite2D::default());
    entity
}

/// Drops an empty tilemap layer at `at`, cells one unit across.
///
/// Empty rather than seeded with a tile: there is no tileset to take one from
/// until the inspector names it, and a placeholder checker in the scene would
/// be content nobody authored. Drawn behind sprites on 0, because a new layer
/// is ground far more often than it is foreground.
pub(crate) fn tilemap(frame: &mut UiFrame<'_>, name: &str, at: Vec2) -> Entity {
    let entity = frame.world.spawn();
    frame.world.insert(entity, SceneId::new());
    frame.world.insert(entity, Name::new(name));
    frame
        .world
        .insert(entity, Transform2D::from_translation(at));
    let mut map = Tilemap::default();
    map.sort_order = -1;
    frame.world.insert(entity, map);
    entity
}

/// Drops a camera at `at`, framing what the editor frames at its home zoom.
///
/// No sprite and no scale of its own: a camera is a framing, and the entity
/// carrying it is drawn by [`crate::view::overlay`] rather than by the sprite
/// batch. `Camera2D::default` is active, so the first one added to a scene is
/// immediately the one the game view shows — an added camera that changes
/// nothing until a checkbox is found is the worse default.
pub(crate) fn camera(frame: &mut UiFrame<'_>, name: &str, at: Vec2) -> Entity {
    let entity = frame.world.spawn();
    frame.world.insert(entity, SceneId::new());
    frame.world.insert(entity, Name::new(name));
    frame
        .world
        .insert(entity, Transform2D::from_translation(at));
    frame.world.insert(entity, Camera2D::default());
    entity
}

/// Drops a sprite at `at` already showing `path`, named after the file.
///
/// Named after the asset because that is what Unity, Unreal and Godot all do
/// when one is dragged into a scene: the object the user is thinking about is
/// "the checker", not "Sprite (4)".
///
/// Sized to the texture's aspect ratio, longest side [`DEFAULT_SCALE`]. The
/// quad is square, so a 16:9 texture dropped onto a square sprite arrives
/// stretched, and the first thing anyone would do is fix it by hand.
pub(crate) fn textured_sprite(frame: &mut UiFrame<'_>, at: Vec2, path: &AssetPath) -> Entity {
    let entity = sprite(frame, &name_of(path), at);

    let Some(component) = frame.world.get_mut::<Sprite2D>(entity) else {
        return entity;
    };
    component.set_texture(
        Some(path.clone()),
        frame.textures,
        frame.device,
        frame.queue,
    );
    let Some(handle) = component.texture_handle else {
        return entity;
    };

    let texture = frame.textures.get(handle);
    let (width, height) = (texture.width() as f32, texture.height() as f32);
    // A zero-sided texture cannot happen through `Texture::from_rgba8`, but a
    // division that produces `inf` would put the sprite's scale beyond repair,
    // and the guard costs one comparison at spawn.
    let longest = width.max(height);
    if longest <= 0.0 {
        return entity;
    }
    if let Some(transform) = frame.world.get_mut::<Transform2D>(entity) {
        transform.scale = Vec2::new(width / longest, height / longest) * DEFAULT_SCALE;
    }
    entity
}

/// Drops an entity at `at` that plays `path`: Unity's answer to a clip dragged
/// into a scene, a new object carrying an `AudioSource`.
///
/// No sprite. A sound has nothing to draw, and a white square standing in for
/// it would be picked, moved and saved as if it were content. It is selected
/// on arrival, which is how it is found again — and the hierarchy row it gets
/// is named after the file.
pub(crate) fn audio_source(frame: &mut UiFrame<'_>, at: Vec2, path: &AssetPath) -> Entity {
    let entity = frame.world.spawn();
    frame.world.insert(entity, SceneId::new());
    frame.world.insert(entity, Name::new(name_of(path)));
    frame
        .world
        .insert(entity, Transform2D::from_translation(at));

    let mut source = AudioSource::default();
    source.set_clip(Some(path.clone()), frame.clips);
    frame.world.insert(entity, source);
    entity
}

/// What to call an entity showing `path`: the file name without its extension.
fn name_of(path: &AssetPath) -> String {
    let file = path.as_str().rsplit('/').next().unwrap_or(path.as_str());
    match file.rsplit_once('.') {
        // `rsplit_once` on a dotfile would leave an empty stem, but a dotfile
        // is never listed as an asset, so the only way here is a real name.
        Some((stem, _)) if !stem.is_empty() => stem.to_owned(),
        _ => file.to_owned(),
    }
}

/// Drops a sprite with a body and a collider that match its outline.
///
/// The collider is [`Sprite2D::HALF_EXTENT`] rather than a literal, so the green
/// outline lands exactly on the sprite's edge. A collider that disagrees with
/// the picture by a hair is a bug that reads as a physics bug.
pub(crate) fn body(
    frame: &mut UiFrame<'_>,
    name: &str,
    at: Vec2,
    scale: Vec2,
    rotation: f32,
    body: RigidBody2D,
    color: [f32; 4],
) -> Entity {
    let entity = frame.world.spawn();
    frame.world.insert(entity, SceneId::new());
    frame.world.insert(entity, Name::new(name));
    frame.world.insert(
        entity,
        Transform2D::from_translation(at)
            .with_scale(scale)
            .with_rotation(rotation),
    );
    frame.world.insert(entity, Sprite2D::new(color));
    frame.world.insert(entity, body);
    frame.world.insert(
        entity,
        Collider2D::Box {
            half_extents: Vec2::splat(Sprite2D::HALF_EXTENT),
        },
    );
    entity
}

/// Drops a sprite at `at` showing the first frame of the slicing `path` names.
///
/// Assigns the sheet the atlas file points at as well, which is what that hint
/// exists for: an author dragging a slicing in means "this picture, cut this
/// way", and making them find the PNG afterwards is a second step for one
/// intent.
///
/// Sized to the *frame's* aspect ratio rather than the whole sheet's — a
/// four-cell strip dropped in at 4:1 would be the sheet, not the sprite.
pub(crate) fn atlas_sprite(frame: &mut UiFrame<'_>, at: Vec2, path: &AssetPath) -> Entity {
    let name = name_of(path);
    let entity = sprite(frame, name.trim_end_matches(".atlas"), at);

    // Read out before the world is touched: the slicing is borrowed from
    // `frame.atlases`, and the component below is borrowed from `frame.world`.
    let handle = frame.atlases.load(path);
    let atlas = frame.atlases.get(handle);
    let texture = atlas.texture().cloned();
    let first = atlas.frame(0);

    let Some(component) = frame.world.get_mut::<Sprite2D>(entity) else {
        return entity;
    };
    component.set_atlas(Some(path.clone()), frame.atlases);
    component.frame = 0;
    if texture.is_some() {
        component.set_texture(texture, frame.textures, frame.device, frame.queue);
    }

    let Some(size) = first.map(|frame| (frame.width as f32, frame.height as f32)) else {
        return entity;
    };
    // A zero-sided frame cannot come out of a grid, but a division that
    // produced `inf` would put the sprite's scale beyond repair.
    let longest = size.0.max(size.1);
    if longest <= 0.0 {
        return entity;
    }
    if let Some(transform) = frame.world.get_mut::<Transform2D>(entity) {
        transform.scale = Vec2::new(size.0 / longest, size.1 / longest) * DEFAULT_SCALE;
    }
    entity
}
