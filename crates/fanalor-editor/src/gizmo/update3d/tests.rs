//! The 3D gizmo driven through egui as the view drives it: a press on an
//! arm and a drag grab it, a despawn mid-drag ends it, Escape puts the
//! entity back.

use fanalor_core::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput};
use fanalor_render::glam::Vec3;
use fanalor_scene::{SceneId, Transform3D};

use super::super::handle3d::{HandlePivot, HandleSpace};
use super::super::screen3d::tests::looking;
use super::*;

/// The view the test drags in: the whole 800 × 600 screen.
const VIEW: egui::Rect = egui::Rect {
    min: Pos2::ZERO,
    max: egui::pos2(800.0, 600.0),
};

struct Rig {
    ctx: egui::Context,
    gizmo: Gizmo,
    world: World,
    selection: Selection,
    entity: fanalor_ecs::Entity,
    hints: EulerHints,
}

impl Rig {
    fn new() -> Self {
        let mut world = World::new();
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Transform3D::default());
        let mut selection = Selection::default();
        selection.add(entity);
        Self {
            ctx: egui::Context::default(),
            gizmo: Gizmo::default(),
            world,
            selection,
            entity,
            hints: EulerHints::default(),
        }
    }

    /// One frame with `events`, the move tool's gizmo updated over the
    /// view as the viewport updates it.
    fn frame(&mut self, events: Vec<Event>) -> GizmoOutcome {
        let screen = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        let stance = Stance3D {
            tool: Tool::Translate,
            space: HandleSpace::Global,
            pivot: HandlePivot::Pivot,
        };
        let raw = RawInput {
            events,
            screen_rect: Some(VIEW),
            ..Default::default()
        };
        let mut outcome = GizmoOutcome::default();
        let Self {
            ctx,
            gizmo,
            world,
            selection,
            hints,
            ..
        } = self;
        let _ = ctx.run_ui(raw, |ui| {
            let response = ui.interact(VIEW, egui::Id::new("view"), egui::Sense::click_and_drag());
            outcome = gizmo.update_3d(
                &response,
                world,
                selection,
                &screen,
                stance,
                &Snap::default(),
                hints,
            );
        });
        outcome
    }

    /// The press on the X arm and a drag along it that grabs it.
    fn grab(&mut self) {
        let on_arm = egui::pos2(440.0, 300.0);
        self.frame(vec![Event::PointerMoved(on_arm)]);
        self.frame(vec![button(on_arm, true)]);
        let outcome = self.frame(vec![Event::PointerMoved(egui::pos2(480.0, 300.0))]);
        assert_eq!(outcome.dragging, Some(self.entity), "the arm is grabbed");
        let outcome = self.frame(vec![Event::PointerMoved(egui::pos2(500.0, 300.0))]);
        assert_eq!(outcome.dragging, Some(self.entity));
        assert!(self.x() > 0.1, "moved along X: {}", self.x());
    }

    fn x(&self) -> f32 {
        self.world
            .get::<Transform3D>(self.entity)
            .map_or(f32::NAN, |t| t.translation.x)
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_despawn_mid_drag_ends_the_drag() {
    let mut rig = Rig::new();
    rig.grab();
    rig.world.despawn(rig.entity);
    let outcome = rig.frame(vec![Event::PointerMoved(egui::pos2(520.0, 300.0))]);
    assert!(outcome.consumed);
    assert_eq!(outcome.dragging, None, "nothing held: no claim");
    assert!(rig.gizmo.held3d.is_none(), "the drag is over");
    assert_eq!(rig.gizmo.active_tool(), None);
}

#[test]
fn escape_puts_the_entity_back_and_ends_the_drag() {
    let mut rig = Rig::new();
    rig.grab();
    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let outcome = rig.frame(vec![escape]);
    assert_eq!(outcome.dragging, None, "no claim the frame it is undone");
    assert!(rig.gizmo.held3d.is_none());
    assert_eq!(rig.x(), 0.0, "back where it was");
}

#[test]
fn the_release_frame_s_pointer_is_where_it_lands() {
    let mut rig = Rig::new();
    rig.grab();
    let before = rig.x();
    let outcome = rig.frame(vec![
        Event::PointerMoved(egui::pos2(560.0, 300.0)),
        button(egui::pos2(560.0, 300.0), false),
    ]);
    assert_eq!(outcome.dragging, None);
    assert!(rig.gizmo.held3d.is_none());
    assert!(rig.x() > before, "the flick's last position written");
}
