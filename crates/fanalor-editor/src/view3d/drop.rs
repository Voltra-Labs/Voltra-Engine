//! Dropping an asset from the browser into the 3D view: a prefab or a
//! mesh file lands on the surface under the pointer — the point the ID
//! pass's depth says is there — or, over empty space, where the pointer's
//! ray meets the ground plane (Unity's and Godot's drop onto the scene's
//! colliders, then the ground). The 2D view's "the drop is the placement",
//! in 3D. What it places is decided by the asset's kind ([`Dropped3D`]);
//! a glTF model (144) is the kind to come.

use fanalor_assets::{AssetPath, MeshPath};
use fanalor_core::egui::{Response, Ui};
use fanalor_core::{Picked3D, UiFrame};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{MeshInstance3D, Name, SceneId, Transform3D};

use crate::editor::Editor;
use crate::play::PlayState;

/// How far a drop over empty space may land along a ray that meets the
/// ground: past it — a ray grazing the horizon — it lands at the
/// fallback distance instead, not kilometres away.
pub const MAX_GROUND_DISTANCE: f32 = 1000.0;

/// The extensions of a mesh file a [`MeshInstance3D`] may name. Drawn as
/// the magenta stand-in until glTF is read (143); a whole glTF becomes a
/// model, dropped as one, with 144.
pub const MESH_FILE_EXTENSIONS: [&str; 2] = ["glb", "gltf"];

/// What a drop into the 3D view places, by the asset's kind.
#[derive(Debug, Clone, PartialEq)]
pub enum Dropped3D {
    /// A prefab (a scene file): a copy of it, its root at the landing.
    Prefab(AssetPath),
    /// A mesh file: one entity drawing it, at the landing.
    Mesh(AssetPath),
}

impl Dropped3D {
    /// What dropping `path` places; `None` for an asset the 3D view does
    /// not place.
    pub fn of(path: &AssetPath) -> Option<Self> {
        let name = path.as_str();
        if fanalor_assets::watch::is_scene(name) {
            return Some(Self::Prefab(path.clone()));
        }
        let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        if extension.is_some_and(|e| MESH_FILE_EXTENSIONS.contains(&e.as_str())) {
            return Some(Self::Mesh(path.clone()));
        }
        None
    }

    /// The asset dropped.
    pub fn path(&self) -> &AssetPath {
        match self {
            Self::Prefab(path) | Self::Mesh(path) => path,
        }
    }
}

/// What a release over `scene` carries, when it may be dropped in 3D: a
/// prefab or a mesh file, while editing. The outline says a drop would
/// land; what cannot be dropped in 3D is said and refused.
pub fn released(editor: &Editor, ui: &Ui, scene: &Response) -> Option<Dropped3D> {
    if editor.play.state() != PlayState::Editing {
        return None;
    }
    if scene.dnd_hover_payload::<AssetPath>().is_some() {
        crate::drag::outline(ui, scene.rect, ui.visuals().selection.bg_fill);
    }
    let path = scene.dnd_release_payload::<AssetPath>()?;
    let dropped = Dropped3D::of(&path);
    if dropped.is_none() {
        log::info!(
            "{} cannot be dropped into the 3D view: a prefab (a scene file) or a mesh file \
             ({}) can; images, sounds and fonts place in the 2D view",
            path.as_str(),
            MESH_FILE_EXTENSIONS.join(", ")
        );
    }
    dropped
}

/// Where a drop answered by `picked` lands: on the surface picked, else
/// where the ray meets the ground plane (y = 0) within
/// [`MAX_GROUND_DISTANCE`], else `fallback` metres along the ray — the
/// view's pivot distance, so it lands where the view is looking.
pub fn landing(picked: &Picked3D, fallback: f32) -> Vec3 {
    if let (Some(_), Some(point)) = (picked.entity, picked.point) {
        if point.is_finite() {
            return point;
        }
    }
    let (origin, direction) = (picked.ray_origin, picked.ray_direction);
    if direction.y.abs() > 1.0e-6 {
        let t = -origin.y / direction.y;
        if t > 0.0 && t <= MAX_GROUND_DISTANCE {
            let ground = origin + direction * t;
            if ground.is_finite() {
                return Vec3::new(ground.x, 0.0, ground.z);
            }
        }
    }
    let along = origin + direction * fallback.max(0.0);
    if along.is_finite() {
        along
    } else {
        Vec3::ZERO
    }
}

/// Places `dropped` at `at`, as one undo entry selecting it. Refused
/// outside editing, as every edit is: the answer may come a frame after
/// Play was pressed.
pub fn land(editor: &mut Editor, frame: &mut UiFrame<'_>, dropped: &Dropped3D, at: Vec3) {
    if editor.play.state() != PlayState::Editing {
        return;
    }
    match dropped {
        Dropped3D::Prefab(path) => {
            crate::spawn::record_all(editor, frame, "Add prefab", |frame, registry| {
                crate::spawn::prefab(frame, registry, Transform3D::from_translation(at), path)
            });
        }
        Dropped3D::Mesh(path) => {
            crate::spawn::record(editor, frame, "Add mesh", |frame| {
                let entity = mesh(frame.world, path, at);
                frame.resolve_assets_of(&[entity]);
                entity
            });
        }
    }
}

/// An entity drawing the mesh file `path` at `at`, named after the file.
pub fn mesh(world: &mut World, path: &AssetPath, at: Vec3) -> Entity {
    let name = path
        .as_str()
        .rsplit('/')
        .next()
        .and_then(|file| file.split('.').next())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("Mesh");
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, Transform3D::from_translation(at));
    world.insert(
        entity,
        MeshInstance3D {
            mesh: MeshPath::File(path.clone()),
            ..MeshInstance3D::default()
        },
    );
    entity
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::{Affine3A, Quat, Vec2};
    use fanalor_render::render3d::{unproject, View3D};

    use super::*;

    fn picked(entity: Option<Entity>, point: Option<Vec3>, origin: Vec3, dir: Vec3) -> Picked3D {
        Picked3D {
            tag: 1,
            entity,
            point,
            ray_origin: origin,
            ray_direction: dir.normalize(),
        }
    }

    fn path(text: &str) -> AssetPath {
        AssetPath::new(text).expect("a path")
    }

    #[test]
    fn a_drop_lands_within_a_centimetre_of_the_surface_point_from_its_depth() {
        let mut world = World::new();
        let cube = world.spawn();
        // An eye 30 m up and back, looking down at the scene, infinite
        // reversed Z — as the 3D view's camera draws.
        let eye = Affine3A::from_rotation_translation(
            Quat::from_rotation_x(-0.6),
            Vec3::new(0.0, 30.0, 40.0),
        );
        let view = View3D::perspective(eye, 1.0, 16.0 / 9.0, 0.1, None);
        let vp = view.view_projection();
        for surface in [
            Vec3::new(0.3, 1.0, 0.2),
            Vec3::new(-12.0, 0.5, -20.0),
            Vec3::new(25.0, 3.0, -60.0),
        ] {
            // What the ID pass writes for the pixel there: its NDC and its
            // depth as the f32 the target holds.
            let clip = vp * surface.extend(1.0);
            let ndc = Vec2::new(clip.x, clip.y) / clip.w;
            let depth = clip.z / clip.w;
            let point = unproject(vp, ndc, depth);
            let at = landing(&picked(Some(cube), point, view.eye, Vec3::NEG_Z), 10.0);
            assert!(
                (at - surface).length() < 0.01,
                "{surface} lands at {at}, {} m off",
                (at - surface).length()
            );
        }
    }

    #[test]
    fn over_nothing_a_drop_lands_on_the_ground_or_ahead() {
        let eye = Vec3::new(0.0, 5.0, 10.0);
        let down = Vec3::new(0.0, -1.0, -1.0);
        let ground = landing(&picked(None, None, eye, down), 10.0);
        assert!(
            (ground - Vec3::new(0.0, 0.0, 5.0)).length() < 1.0e-4,
            "{ground:?}"
        );
        // A point with no entity (despawned since) is not landed on.
        let stale = landing(&picked(None, Some(Vec3::ONE), eye, down), 10.0);
        assert!((stale - ground).length() < 1.0e-4);
        // Looking up, or grazing the horizon: the fallback distance ahead.
        let up = Vec3::new(0.0, 1.0, -1.0);
        let ahead = landing(&picked(None, None, eye, up), 10.0);
        assert!((ahead - (eye + up.normalize() * 10.0)).length() < 1.0e-4);
        let grazing = Vec3::new(0.0, -1.0e-4, -1.0);
        let near = landing(&picked(None, None, eye, grazing), 10.0);
        assert!((near - eye).length() < 10.01, "not 50 km out: {near:?}");
    }

    #[test]
    fn what_a_drop_places_is_decided_by_the_asset_s_kind() {
        assert_eq!(
            Dropped3D::of(&path("prefabs/crate.ron")),
            Some(Dropped3D::Prefab(path("prefabs/crate.ron")))
        );
        assert_eq!(
            Dropped3D::of(&path("models/Rock.GLB")),
            Some(Dropped3D::Mesh(path("models/Rock.GLB")))
        );
        for refused in [
            "art/hero.png",
            "sfx/jump.ogg",
            "anim/walk.anim.ron",
            "x.atlas.ron",
        ] {
            assert_eq!(Dropped3D::of(&path(refused)), None, "{refused}");
        }
    }

    #[test]
    fn a_mesh_file_lands_as_one_entity_drawing_it() {
        let mut world = World::new();
        let file = path("models/rock.glb");
        let at = Vec3::new(1.0, 2.0, 3.0);
        let entity = mesh(&mut world, &file, at);
        assert!(
            world.get::<SceneId>(entity).is_some(),
            "saved with the scene"
        );
        assert_eq!(world.get::<Name>(entity), Some(&Name::new("rock")));
        let placed = world.get::<Transform3D>(entity).expect("placed");
        assert_eq!(placed.translation, at);
        assert_eq!(
            world.get::<MeshInstance3D>(entity).map(|m| &m.mesh),
            Some(&MeshPath::File(file))
        );
    }
}
