//! The 3D view's icons: a mark at each light, camera and sound source,
//! which have no mesh to click. Screen-space handles, as the gizmo's are —
//! projected, drawn with egui over the picture at a constant size, and
//! tested before the ID pass, so a light inside a wall is still clicked
//! (Unity's and Godot's gizmo icons).

use fanalor_core::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, Vec2, Vec3};
use fanalor_scene::{
    hierarchy, AudioSource, Camera3D, DirectionalLight3D, PointLight3D, SpotLight3D, Transform3D,
};

/// An icon's radius, points: what a click within lands on.
pub const RADIUS: f32 = 11.0;

/// What an icon marks: which glyph it is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    /// A [`DirectionalLight3D`].
    Sun,
    /// A [`PointLight3D`] or a [`SpotLight3D`].
    Lamp,
    /// A [`Camera3D`].
    Camera,
    /// An [`AudioSource`] on a 3D entity.
    Sound,
}

impl IconKind {
    fn glyph(self) -> &'static str {
        match self {
            Self::Sun => "☀",
            Self::Lamp => "💡",
            Self::Camera => "📷",
            Self::Sound => "🔊",
        }
    }
}

/// One icon on screen: its entity, where it is (points), how far in front
/// of the eye (larger is further) and what it marks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Icon {
    /// The entity it selects.
    pub entity: Entity,
    /// Its centre, points, in the egui frame of the view's rectangle.
    pub at: Pos2,
    /// Its depth in front of the eye: what is further is drawn first.
    pub depth: f32,
    /// What it marks.
    pub kind: IconKind,
}

/// Where `point` falls in `rect` through `view_projection`, and its depth
/// in front of the eye (clip `w`, or `z` distance for an orthographic
/// view); `None` behind the eye or not a number.
pub fn project(view_projection: Mat4, rect: Rect, point: Vec3) -> Option<(Pos2, f32)> {
    let clip = view_projection * point.extend(1.0);
    if !clip.is_finite() || clip.w <= 1.0e-6 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !(0.0..=1.0).contains(&ndc.z) {
        return None;
    }
    let x = rect.left() + (ndc.x + 1.0) * 0.5 * rect.width();
    let y = rect.top() + (1.0 - ndc.y) * 0.5 * rect.height();
    // Orthographic keeps w at 1: depth then is reversed Z's, nearer larger.
    let depth = if (clip.w - 1.0).abs() < 1.0e-6 {
        1.0 - ndc.z
    } else {
        clip.w
    };
    Some((Pos2::new(x, y), depth))
}

/// Every 3D light, camera and sound source of `world` in front of the eye,
/// placed in `rect` through `view_projection`, furthest first — the order
/// they are drawn in.
pub fn icons(world: &World, view_projection: Mat4, rect: Rect) -> Vec<Icon> {
    let mut out = Vec::new();
    for (entity, _) in world.query::<Transform3D>() {
        let kind = if world.get::<DirectionalLight3D>(entity).is_some() {
            IconKind::Sun
        } else if world.get::<PointLight3D>(entity).is_some()
            || world.get::<SpotLight3D>(entity).is_some()
        {
            IconKind::Lamp
        } else if world.get::<Camera3D>(entity).is_some() {
            IconKind::Camera
        } else if world.get::<AudioSource>(entity).is_some() {
            IconKind::Sound
        } else {
            continue;
        };
        let origin = hierarchy::world_matrix_3d(world, entity).translation;
        let Some((at, depth)) = project(view_projection, rect, Vec3::from(origin)) else {
            continue;
        };
        if rect.expand(RADIUS).contains(at) {
            out.push(Icon {
                entity,
                at,
                depth,
                kind,
            });
        }
    }
    out.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    out
}

/// The icon a click at `pointer` lands on: of those within [`RADIUS`], the
/// one drawn on top (the nearest the eye), the nearest the pointer among
/// equals.
pub fn icon_at(icons: &[Icon], pointer: Pos2) -> Option<Entity> {
    icons
        .iter()
        .filter(|icon| icon.at.distance(pointer) <= RADIUS)
        .min_by(|a, b| {
            a.depth
                .total_cmp(&b.depth)
                .then(a.at.distance(pointer).total_cmp(&b.at.distance(pointer)))
        })
        .map(|icon| icon.entity)
}

/// Draws `icons` over the view, `selected` ringed in the selection colour.
pub fn draw(ui: &Ui, rect: Rect, icons: &[Icon], selected: impl Fn(Entity) -> bool) {
    let painter = ui.painter_at(rect);
    for icon in icons {
        let ring = if selected(icon.entity) {
            Stroke::new(2.0, Color32::from_rgb(255, 153, 38))
        } else {
            Stroke::new(1.0, Color32::from_white_alpha(140))
        };
        painter.circle(icon.at, RADIUS, Color32::from_black_alpha(130), ring);
        painter.text(
            icon.at,
            Align2::CENTER_CENTER,
            icon.kind.glyph(),
            FontId::proportional(RADIUS * 1.2),
            Color32::WHITE,
        );
    }
}

/// `pointer` as a share of `rect`, from its top left.
pub fn share(rect: Rect, pointer: Pos2) -> Vec2 {
    let size = rect.size().max(egui::vec2(1.0, 1.0));
    Vec2::new(
        (pointer.x - rect.left()) / size.x,
        (pointer.y - rect.top()) / size.y,
    )
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Affine3A;
    use fanalor_render::render3d::View3D;
    use fanalor_scene::SceneId;

    use super::*;

    fn rect() -> Rect {
        Rect::from_min_size(Pos2::new(100.0, 50.0), egui::vec2(400.0, 400.0))
    }

    /// From 10 m back on +Z, looking at the origin, 90° high.
    fn view_projection() -> Mat4 {
        let eye = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
        View3D::perspective(eye, std::f32::consts::FRAC_PI_2, 1.0, 0.1, None).view_projection()
    }

    fn spawn(world: &mut World, at: Vec3) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Transform3D::from_translation(at));
        e
    }

    #[test]
    fn lights_cameras_and_sounds_get_icons_where_they_project() {
        let mut world = World::new();
        let sun = spawn(&mut world, Vec3::ZERO);
        world.insert(sun, DirectionalLight3D::default());
        let lamp = spawn(&mut world, Vec3::new(5.0, 0.0, 0.0));
        world.insert(lamp, PointLight3D::default());
        let camera = spawn(&mut world, Vec3::new(0.0, 0.0, -10.0));
        world.insert(camera, Camera3D::default());
        let behind = spawn(&mut world, Vec3::new(0.0, 0.0, 20.0));
        world.insert(behind, SpotLight3D::default());
        spawn(&mut world, Vec3::ONE); // an empty: no icon
        let icons = icons(&world, view_projection(), rect());
        assert_eq!(icons.len(), 3, "the light behind the eye is not drawn");
        // Furthest first: the camera 20 m out, then the two at 10 m.
        assert_eq!(icons[0].entity, camera);
        let at = |e| icons.iter().find(|i| i.entity == e).expect("an icon").at;
        // The origin at the centre; x = 5 m at 10 m, half of 90°: a quarter
        // of the width right.
        assert!((at(sun) - Pos2::new(300.0, 250.0)).length() < 1.0e-3);
        assert!((at(lamp) - Pos2::new(400.0, 250.0)).length() < 1.0e-3);
    }

    #[test]
    fn a_click_lands_on_the_nearest_icon_within_its_radius() {
        let mut world = World::new();
        let near = world.spawn();
        let far = world.spawn();
        let icon = |entity, x: f32, depth| Icon {
            entity,
            at: Pos2::new(x, 100.0),
            depth,
            kind: IconKind::Lamp,
        };
        let icons = [icon(far, 100.0, 20.0), icon(near, 104.0, 5.0)];
        assert_eq!(
            icon_at(&icons, Pos2::new(101.0, 100.0)),
            Some(near),
            "on top"
        );
        assert_eq!(
            icon_at(&icons, Pos2::new(100.0 - RADIUS + 0.5, 100.0)),
            Some(far)
        );
        assert_eq!(icon_at(&icons, Pos2::new(140.0, 100.0)), None);
        assert_eq!(share(rect(), Pos2::new(300.0, 450.0)), Vec2::new(0.5, 1.0));
    }
}
