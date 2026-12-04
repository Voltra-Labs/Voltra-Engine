//! The box drawn over the 3D view to select what it takes in: the 2D
//! view's marquee in 3D. A left drag that starts on the picture (not with
//! Alt, which orbits) draws a box on screen; on release it takes in every
//! 3D entity whose world box lies wholly inside the box's sub-frustum —
//! the part of the view's frustum the box covers — or, with no mesh,
//! whose origin does. The 2D rule, Figma's rather than Unity's "touches":
//! a box across a level must not take the ground every time. Furthest
//! first, so the nearest is the primary; Shift or Ctrl at the release adds.
//!
//! On the CPU, not through the ID pass: a box takes in what is inside it
//! whether or not something in front hides it, as in 2D.

use fanalor_core::egui::{Color32, Modifiers, PointerButton, Pos2, Rect, Response, Stroke, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, Vec2, Vec3, Vec4};
use fanalor_render::render3d::{Frustum, View3D};
use fanalor_scene::{hierarchy, MeshInstance3D, SceneId, Transform3D};

use super::bounds::{local_box, MeshBounds};

/// The box's blue-white, as the 2D marquee's.
const COLOR: Color32 = Color32::from_rgba_premultiplied(140, 186, 230, 230);

/// The fill inside the box: faint, so what it covers stays visible.
const FILL: Color32 = Color32::from_rgba_premultiplied(30, 40, 50, 40);

/// A box being drawn, from where its drag started; points, egui's frame.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Marquee3D {
    from: Option<Pos2>,
    to: Pos2,
}

/// A box let go of: what it took in, the primary last, and whether to add
/// it to the selection rather than replace it.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken3D {
    /// What it took in, furthest first.
    pub entities: Vec<Entity>,
    /// Shift or Ctrl was held at the release.
    pub extend: bool,
}

impl Marquee3D {
    /// Starts a box on a left drag over `scene` without Alt, follows it,
    /// and on the release answers what it took in of `world` through
    /// `view` (the view's camera at its aspect), each mesh's box read
    /// through `bounds`.
    pub fn update(
        &mut self,
        scene: &Response,
        world: &World,
        view: &View3D,
        bounds: MeshBounds<'_>,
    ) -> Option<Taken3D> {
        let modifiers = scene.ctx.input(|i| i.modifiers);
        if self.from.is_none() {
            if modifiers.alt || !scene.drag_started_by(PointerButton::Primary) {
                return None;
            }
            let pressed = scene
                .ctx
                .input(|i| i.pointer.press_origin())
                .or(scene.interact_pointer_pos())?;
            self.from = Some(pressed);
            self.to = pressed;
        }
        if let Some(pointer) = scene.interact_pointer_pos().or(scene.hover_pos()) {
            self.to = pointer;
        }
        if scene.is_pointer_button_down_on() {
            return None;
        }
        let from = self.from.take()?;
        Some(Taken3D {
            entities: within(
                world,
                (view, scene.rect),
                Rect::from_two_pos(from, self.to),
                bounds,
            ),
            extend: extend(modifiers),
        })
    }

    /// Lets go of the box without taking anything.
    pub fn cancel(&mut self) {
        self.from = None;
    }

    /// The box being drawn, if any, over `rect`.
    pub fn draw(&self, ui: &Ui, rect: Rect) {
        let Some(from) = self.from else {
            return;
        };
        let painter = ui.painter_at(rect);
        let area = Rect::from_two_pos(from, self.to);
        painter.rect_filled(area, 0.0, FILL);
        painter.rect_stroke(
            area,
            0.0,
            Stroke::new(1.0, COLOR),
            fanalor_core::egui::StrokeKind::Inside,
        );
    }
}

/// Whether the keys held add to the selection.
fn extend(modifiers: Modifiers) -> bool {
    modifiers.shift || modifiers.command
}

/// The part of `view_projection`'s frustum inside the screen box from
/// `ndc_min` to `ndc_max` (normalised device coordinates): its frustum
/// cropped, x and y scaled so the box fills clip space. `None` for a box
/// with no area.
pub fn sub_frustum(view_projection: Mat4, ndc_min: Vec2, ndc_max: Vec2) -> Option<Frustum> {
    let (min, max) = (ndc_min.min(ndc_max), ndc_min.max(ndc_max));
    let size = max - min;
    if !(size.x > 1.0e-6 && size.y > 1.0e-6 && size.is_finite()) {
        return None;
    }
    let scale = Vec2::splat(2.0) / size;
    let centre = (min + max) * 0.5;
    let crop = Mat4::from_cols(
        Vec4::new(scale.x, 0.0, 0.0, 0.0),
        Vec4::new(0.0, scale.y, 0.0, 0.0),
        Vec4::Z,
        Vec4::new(-scale.x * centre.x, -scale.y * centre.y, 0.0, 1.0),
    );
    Some(Frustum::from_view_projection(crop * view_projection))
}

/// The 3D entities of `world` the screen box `area` takes in, seen through
/// `view` drawn into `rect`: those whose mesh's box (read through
/// `bounds`) — its eight corners, placed in the world — lies wholly inside
/// the box's sub-frustum, or with no mesh whose origin does; furthest
/// first.
pub fn within(
    world: &World,
    (view, rect): (&View3D, Rect),
    area: Rect,
    bounds: MeshBounds<'_>,
) -> Vec<Entity> {
    let ndc = |p: Pos2| {
        Vec2::new(
            2.0 * (p.x - rect.left()) / rect.width().max(1.0) - 1.0,
            1.0 - 2.0 * (p.y - rect.top()) / rect.height().max(1.0),
        )
    };
    let Some(frustum) = sub_frustum(view.view_projection(), ndc(area.min), ndc(area.max)) else {
        return Vec::new();
    };
    let mut taken: Vec<(f32, Entity)> = Vec::new();
    for (entity, _) in world.query::<Transform3D>() {
        if world.get::<SceneId>(entity).is_none() {
            continue;
        }
        let matrix = hierarchy::world_matrix_3d(world, entity);
        let local = local_box(world.get::<MeshInstance3D>(entity), bounds);
        let corners = (0..8).map(|i| {
            let pick = |bit: usize, axis: usize| {
                if i & bit == 0 {
                    local.min[axis]
                } else {
                    local.max[axis]
                }
            };
            matrix.transform_point3(Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
        });
        let mut inside = true;
        for corner in corners {
            if !(corner.is_finite() && frustum.contains(corner)) {
                inside = false;
                break;
            }
        }
        if inside {
            taken.push((view.depth(Vec3::from(matrix.translation)), entity));
        }
    }
    taken.sort_by(|a, b| b.0.total_cmp(&a.0));
    taken.into_iter().map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use fanalor_assets::BuiltinMesh;
    use fanalor_core::egui;
    use fanalor_render::glam::Affine3A;

    use super::super::bounds::no_bounds;
    use super::*;

    /// From 10 m back on +Z, looking at the origin, 90° high, square.
    fn view() -> View3D {
        let eye = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
        View3D::perspective(eye, std::f32::consts::FRAC_PI_2, 1.0, 0.1, None)
    }

    fn rect() -> Rect {
        Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0))
    }

    fn spawn(world: &mut World, at: Vec3, mesh: Option<BuiltinMesh>) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Transform3D::from_translation(at));
        if let Some(mesh) = mesh {
            world.insert(e, MeshInstance3D::new(mesh));
        }
        e
    }

    #[test]
    fn the_sub_frustum_holds_what_projects_inside_the_box_only() {
        let vp = view().view_projection();
        let frustum =
            sub_frustum(vp, Vec2::new(-0.5, -0.5), Vec2::new(0.0, 0.5)).expect("a box with area");
        let project = |p: Vec3| {
            let clip = vp * p.extend(1.0);
            clip.truncate().truncate() / clip.w
        };
        for (point, inside) in [
            (Vec3::new(-2.0, 0.0, 0.0), true),
            (Vec3::new(-2.0, 0.0, -30.0), true),
            (Vec3::new(1.0, 0.0, 0.0), false),
            (Vec3::new(-2.0, 6.0, 0.0), false),
            (Vec3::new(-2.0, 0.0, 20.0), false),
        ] {
            let ndc = project(point);
            let projects_inside =
                point.z < 10.0 && (-0.5..=0.0).contains(&ndc.x) && (-0.5..=0.5).contains(&ndc.y);
            assert_eq!(projects_inside, inside, "{point} at {ndc}");
            assert_eq!(frustum.contains(point), inside, "{point}");
        }
        // Within 1e-4 of the box's edge in NDC, both ways.
        let edge = |x: f32| {
            let p = Vec3::new(x * 10.0, 0.0, 0.0);
            frustum.contains(p)
        };
        assert!(edge(-0.5 + 1.0e-4) && !edge(-0.5 - 1.0e-4));
        assert!(sub_frustum(vp, Vec2::ZERO, Vec2::new(0.0, 1.0)).is_none());
    }

    #[test]
    fn a_box_takes_in_what_lies_wholly_inside_furthest_first() {
        let mut world = World::new();
        // Each 1 m cube at 10 m from the eye covers 1/10 of the half
        // width: 20 points about its centre.
        let left = spawn(
            &mut world,
            Vec3::new(-4.0, 0.0, 0.0),
            Some(BuiltinMesh::Cube),
        );
        let far_left = spawn(
            &mut world,
            Vec3::new(-4.0, 0.0, -10.0),
            Some(BuiltinMesh::Cube),
        );
        let across = spawn(
            &mut world,
            Vec3::new(0.0, 0.0, 0.0),
            Some(BuiltinMesh::Cube),
        );
        let point = spawn(&mut world, Vec3::new(-3.0, 1.0, 0.0), None);
        let unsaved = world.spawn();
        world.insert(
            unsaved,
            Transform3D::from_translation(Vec3::new(-4.0, 0.0, 0.0)),
        );
        // Columns 0–200 (x ≤ 0 in NDC), rows 150–250 (y within ±0.25):
        // the cube at the origin is cut through, so left out.
        let area = Rect::from_min_max(Pos2::new(0.0, 150.0), Pos2::new(200.0, 250.0));
        let taken = within(&world, (&view(), rect()), area, &no_bounds);
        assert_eq!(taken, vec![far_left, left, point]);
        assert!(
            !taken.contains(&across),
            "a box through a mesh does not take it"
        );
        // A box with no area takes nothing.
        let line = Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(10.0, 300.0));
        assert!(within(&world, (&view(), rect()), line, &no_bounds).is_empty());
    }

    #[test]
    fn an_orthographic_box_takes_in_by_screen_place_whatever_the_depth() {
        let mut world = World::new();
        // 10 m above and below the centre, square: 20 points a metre.
        let eye = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
        let view = View3D::orthographic(eye, 10.0, 1.0, 0.1, 100.0);
        let cube = Some(BuiltinMesh::Cube);
        let near = spawn(&mut world, Vec3::new(-4.0, 0.0, 0.0), cube);
        // At the box's left edge 40 m out: inside, as it would not be in
        // perspective, where depth shrinks it toward the centre.
        let edge = spawn(&mut world, Vec3::new(-9.4, 0.0, -30.0), cube);
        let far = spawn(&mut world, Vec3::new(-4.0, 0.0, -50.0), cube);
        let point = spawn(&mut world, Vec3::new(-3.0, 1.0, -20.0), None);
        // Past the far plane (105.5 m): not wholly inside.
        let beyond = spawn(&mut world, Vec3::new(-4.0, 0.0, -95.0), cube);
        let across = spawn(&mut world, Vec3::ZERO, cube);
        // Columns 0–200 (x from −10 to 0), rows 150–250 (y within ±2.5).
        let area = Rect::from_min_max(Pos2::new(0.0, 150.0), Pos2::new(200.0, 250.0));
        let taken = within(&world, (&view, rect()), area, &no_bounds);
        assert_eq!(taken, vec![far, edge, point, near], "furthest first");
        assert!(!taken.contains(&beyond) && !taken.contains(&across));
    }
}
