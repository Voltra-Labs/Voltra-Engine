//! What the pointer and the keys ask of the 3D view's camera this frame,
//! read once from egui and applied as numbers.
//!
//! Split in two so the scoping is testable without a window: [`NavInput::read`]
//! decides what the frame may use — drags over the view, the wheel while
//! the pointer is over it, the keys only while it is hovered **and** no
//! widget wants the keyboard — and [`ViewportCamera3D::navigate`] applies
//! it. Keys need the second check because egui fills `keys_down` from the
//! raw key events whatever holds focus
//! (docs/decisions/d004-the-editor-owns-the-editor-camera.md):
//! without it, typing "wasd" into the inspector would fly
//! the view.
//!
//! The bindings are Unity's and Unreal's for flying (right mouse held,
//! WASD and Q/E, the wheel the speed, Shift faster) and Godot's and
//! Blender's for the rest (middle mouse orbits, Shift + middle pans, the
//! wheel dollies, Alt + left orbits as in Unity, F frames, the digit keys
//! give the axis views and 5 the projection). egui folds the numpad's
//! digits into the top row's (`Key::Num1` is both), so both rows work —
//! Blender's "emulate numpad", always on.

use fanalor_core::egui::{InputState, Key, PointerButton, Response, Ui};
use fanalor_render::glam::{Vec2, Vec3};

use super::camera::{AxisView, ViewportCamera3D};

/// Points of wheel a notch is: egui's line height, near enough, as the 2D
/// camera counts it.
pub const POINTS_PER_NOTCH: f32 = 50.0;

/// One frame's navigation, already scoped to the view.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NavInput {
    /// Pointer travel to orbit by, points.
    pub orbit: Vec2,
    /// Pointer travel to pan by, points.
    pub pan: Vec2,
    /// Pointer travel to look by while flying, points.
    pub look: Vec2,
    /// Wheel notches, toward the scene positive.
    pub notches: f32,
    /// Whether the right button is held over the view: WASD flies and the
    /// wheel sets the speed.
    pub flying: bool,
    /// Fly axes: x right (D − A), y up (E − Q), z forward (W − S).
    pub fly: Vec3,
    /// Shift: flies faster.
    pub fast: bool,
    /// F: frame the selection.
    pub frame: bool,
    /// A digit key's axis view, Ctrl for the opposite one.
    pub axis_view: Option<AxisView>,
    /// 5: perspective ↔ orthographic.
    pub toggle_projection: bool,
    /// Seconds since the last frame, clamped so a stall cannot teleport.
    pub dt: f32,
}

impl NavInput {
    /// Reads this frame's navigation off `ui` for the view whose image
    /// answered `response`.
    pub fn read(ui: &Ui, response: &Response) -> Self {
        let keys = response.hovered() && !ui.ctx().egui_wants_keyboard_input();
        let drags = Drags {
            middle: response.dragged_by(PointerButton::Middle),
            primary: response.dragged_by(PointerButton::Primary),
            secondary: response.dragged_by(PointerButton::Secondary),
            delta: Vec2::new(response.drag_delta().x, response.drag_delta().y),
            hovered: response.hover_pos().is_some(),
        };
        ui.input(|i| Self::from_input(i, drags, keys))
    }

    /// The frame's navigation from egui's `input`, the view's `drags`, and
    /// whether the `keys` are the view's to read.
    pub fn from_input(input: &InputState, drags: Drags, keys: bool) -> Self {
        let modifiers = input.modifiers;
        let mut out = Self {
            dt: input.stable_dt.clamp(0.0, 0.1),
            flying: drags.hovered && input.pointer.button_down(PointerButton::Secondary),
            ..Self::default()
        };
        if drags.middle && modifiers.shift {
            out.pan = drags.delta;
        } else if drags.middle || (drags.primary && modifiers.alt) {
            out.orbit = drags.delta;
        }
        if drags.secondary {
            out.look = drags.delta;
        }
        if drags.hovered {
            out.notches = input.smooth_scroll_delta.y / POINTS_PER_NOTCH;
        }
        if !keys {
            return out;
        }
        let axis = |positive: Key, negative: Key| {
            f32::from(input.key_down(positive)) - f32::from(input.key_down(negative))
        };
        if out.flying {
            out.fly = Vec3::new(
                axis(Key::D, Key::A),
                axis(Key::E, Key::Q),
                axis(Key::W, Key::S),
            );
            out.fast = modifiers.shift;
        } else {
            // Bare keys only, so Ctrl+F, Shift+1 and the like stay free for
            // what else binds them; Ctrl (Cmd) picks the opposite axis view.
            let bare = !(modifiers.alt || modifiers.shift);
            let plain = bare && !(modifiers.ctrl || modifiers.command);
            out.frame = plain && input.key_pressed(Key::F);
            out.toggle_projection = plain && input.key_pressed(Key::Num5);
            for (key, view) in [
                (Key::Num1, AxisView::Front),
                (Key::Num3, AxisView::Right),
                (Key::Num7, AxisView::Top),
            ] {
                if bare && input.key_pressed(key) {
                    out.axis_view = Some(if modifiers.ctrl || modifiers.command {
                        view.opposite()
                    } else {
                        view
                    });
                }
            }
        }
        out
    }
}

/// What the view's image reported about the pointer this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Drags {
    /// Dragged with the middle button.
    pub middle: bool,
    /// Dragged with the left button.
    pub primary: bool,
    /// Dragged with the right button.
    pub secondary: bool,
    /// How far, points.
    pub delta: Vec2,
    /// Whether the pointer is over the view.
    pub hovered: bool,
}

impl ViewportCamera3D {
    /// Applies one frame of `input` to a view `size` points large; `frame`
    /// is what F frames (a sphere's centre and radius), if anything. Says
    /// what changed in the log for the gestures a user would want to hear
    /// back from.
    pub fn navigate(&mut self, input: &NavInput, size: Vec2, frame: Option<(Vec3, f32)>) {
        self.orbit(input.orbit);
        self.pan(input.pan, size.y);
        self.look(input.look);
        if input.notches != 0.0 {
            if input.flying {
                self.change_fly_speed(input.notches);
            } else {
                self.dolly(input.notches);
            }
        }
        self.fly(input.fly, input.dt, input.fast);
        if input.frame {
            let (center, radius) = frame.unwrap_or(super::bounds::NOTHING_TO_FRAME);
            self.frame(center, radius, size.x / size.y.max(1.0));
        }
        if let Some(view) = input.axis_view {
            self.set_axis_view(view);
            log::info!("3D view: {}", view.label());
        }
        if input.toggle_projection {
            self.orthographic = !self.orthographic;
            log::info!(
                "3D view: {}",
                if self.orthographic {
                    "orthographic"
                } else {
                    "perspective"
                }
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_core::egui;

    use super::*;

    fn key(key: Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Where the test's view sits on its 800 × 600 screen, below a text
    /// field.
    const VIEW: egui::Rect = egui::Rect {
        min: egui::pos2(100.0, 100.0),
        max: egui::pos2(700.0, 500.0),
    };

    /// Runs two frames with the pointer at `pointer` and the right button
    /// held — WASD's chord — the second's raw input also holding `events`,
    /// a text field focused when `typing`, and reads the navigation through
    /// [`NavInput::read`] off the view's own response, as the viewport
    /// does. Also answers whether egui itself reported W down.
    fn frame(
        events: Vec<egui::Event>,
        typing: bool,
        pointer: egui::Pos2,
        modifiers: egui::Modifiers,
    ) -> (NavInput, bool) {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut seen = (NavInput::default(), false);
        let mut held = vec![
            egui::Event::PointerMoved(pointer),
            egui::Event::PointerButton {
                pos: pointer,
                button: PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        held.extend(events);
        for events in [vec![egui::Event::PointerMoved(pointer)], held] {
            let raw = egui::RawInput {
                events,
                modifiers,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            };
            let _ = ctx.run_ui(raw, |ui| {
                let field = ui.text_edit_singleline(&mut text);
                if typing {
                    field.request_focus();
                }
                let view = ui.interact(
                    VIEW,
                    egui::Id::new("test view"),
                    egui::Sense::click_and_drag(),
                );
                seen = (NavInput::read(ui, &view), ui.input(|i| i.key_down(Key::W)));
            });
        }
        seen
    }

    #[test]
    fn keys_are_the_view_s_only_while_hovered_and_nothing_is_typed_into() {
        let over = VIEW.center();
        let (typing, w_down) = frame(vec![key(Key::W, true)], true, over, egui::Modifiers::NONE);
        assert!(w_down, "egui reports W down whatever has focus");
        assert!(typing.flying, "the right button is held over the view");
        assert_eq!(typing.fly, Vec3::ZERO);
        let mut camera = ViewportCamera3D::default();
        let before = camera;
        camera.navigate(
            &NavInput { dt: 0.1, ..typing },
            Vec2::new(800.0, 600.0),
            None,
        );
        assert_eq!(camera.eye(), before.eye(), "0 m flown");

        let (free, _) = frame(vec![key(Key::W, true)], false, over, egui::Modifiers::NONE);
        assert_eq!(free.fly, Vec3::Z, "W flies when nothing is typed into");

        let (elsewhere, w_down) = frame(
            vec![key(Key::W, true), key(Key::F, true)],
            false,
            egui::pos2(780.0, 580.0),
            egui::Modifiers::NONE,
        );
        assert!(w_down);
        assert!(
            !elsewhere.flying,
            "the right button is held, not over the view"
        );
        assert_eq!(elsewhere.fly, Vec3::ZERO);
        assert!(!elsewhere.frame, "F is the view's only while it is hovered");
    }

    #[test]
    fn f_and_the_digits_are_bare_keys_ctrl_turning_the_view_round() {
        let over = VIEW.center();
        let with = |k: Key, modifiers: egui::Modifiers| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        // Released first, so the digits are read with the view not flying.
        let release = egui::Event::PointerButton {
            pos: over,
            button: PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        };
        let read = |modifiers: egui::Modifiers, k: Key| {
            frame(
                vec![release.clone(), with(k, modifiers)],
                false,
                over,
                modifiers,
            )
            .0
        };
        assert!(read(egui::Modifiers::NONE, Key::F).frame);
        assert!(
            !read(egui::Modifiers::CTRL, Key::F).frame,
            "Ctrl+F is not F"
        );
        assert!(!read(egui::Modifiers::SHIFT, Key::F).frame);
        assert_eq!(
            read(egui::Modifiers::NONE, Key::Num7).axis_view,
            Some(AxisView::Top)
        );
        assert_eq!(
            read(egui::Modifiers::CTRL, Key::Num7).axis_view,
            Some(AxisView::Bottom)
        );
        assert_eq!(read(egui::Modifiers::ALT, Key::Num7).axis_view, None);
        assert!(!read(egui::Modifiers::SHIFT, Key::Num5).toggle_projection);
    }

    #[test]
    fn the_wheel_dollies_and_while_flying_sets_the_speed() {
        let mut camera = ViewportCamera3D::default();
        let size = Vec2::new(800.0, 600.0);
        let (distance, speed) = (camera.distance(), camera.fly_speed());
        camera.navigate(
            &NavInput {
                notches: 1.0,
                ..NavInput::default()
            },
            size,
            None,
        );
        assert!(camera.distance() < distance);
        assert_eq!(camera.fly_speed(), speed);
        camera.navigate(
            &NavInput {
                notches: 1.0,
                flying: true,
                ..NavInput::default()
            },
            size,
            None,
        );
        assert!(camera.fly_speed() > speed);
    }

    #[test]
    fn f_frames_what_it_is_given_and_the_digits_turn_the_view() {
        let mut camera = ViewportCamera3D::default();
        let size = Vec2::new(800.0, 600.0);
        camera.navigate(
            &NavInput {
                frame: true,
                axis_view: Some(AxisView::Top),
                toggle_projection: true,
                ..NavInput::default()
            },
            size,
            Some((Vec3::new(1.0, 2.0, 3.0), 2.0)),
        );
        assert_eq!(camera.pivot(), Vec3::new(1.0, 2.0, 3.0));
        assert!(camera.forward().y < -0.999_99);
        assert!(camera.orthographic);
    }
}
