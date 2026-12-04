//! The picks asked of the 3D view and what each was asked for: the GPU
//! answers a frame or more later ([`UiFrame::take_picked_3d`](fanalor_core::UiFrame::take_picked_3d)),
//! so the editor remembers, under each tag, whether the pick was a click
//! (and with which keys) or a drop (and of what). A newer click replaces
//! an older one still waiting — only the last click counts — but never a
//! drop: every drop waited for lands.

use fanalor_core::{PickRequest3D, Picked3D};
use fanalor_render::glam::Vec2;

use super::drop::Dropped3D;
use crate::selection::Click;

/// What a pick was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked3D {
    /// A click on the view, with the keys it was made with.
    Click(Click),
    /// An asset dropped from the browser, to land on what is under it.
    Drop(Dropped3D),
}

/// The picks waiting for their answers.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Picking3D {
    /// The last tag given; each ask takes the next.
    last: u64,
    /// The tags waited for and what each was asked for, oldest first.
    pending: Vec<(u64, Asked3D)>,
}

impl Picking3D {
    /// Asks for a pick at `pointer` (a share of the view, from its top
    /// left) for `asked`: the request to hand the frame. A click stops
    /// waiting for an older click; drops are all waited for.
    pub fn ask(&mut self, pointer: Vec2, asked: Asked3D) -> PickRequest3D {
        self.last = self.last.wrapping_add(1);
        if matches!(asked, Asked3D::Click(_)) {
            self.pending
                .retain(|(_, waiting)| !matches!(waiting, Asked3D::Click(_)));
        }
        self.pending.push((self.last, asked));
        PickRequest3D {
            pointer,
            tag: self.last,
        }
    }

    /// What `picked` answers, when it answers a pick waited for, which is
    /// then no longer waited for; `None` for the answer to a click since
    /// replaced, or to anything let go of.
    pub fn answer(&mut self, picked: &Picked3D) -> Option<Asked3D> {
        let at = self
            .pending
            .iter()
            .position(|(tag, _)| *tag == picked.tag)?;
        Some(self.pending.remove(at).1)
    }

    /// Stops waiting: their answers, when they come, are ignored. A drop
    /// let go of this way is said: the world it would land in is gone.
    pub fn cancel(&mut self) {
        for (_, asked) in self.pending.drain(..) {
            if let Asked3D::Drop(dropped) = asked {
                log::info!(
                    "{} was not dropped: the scene changed before the 3D view answered where",
                    dropped.path().as_str()
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;

    use super::*;

    fn answer_to(tag: u64) -> Picked3D {
        Picked3D {
            tag,
            entity: None,
            point: None,
            ray_origin: Vec3::ZERO,
            ray_direction: Vec3::NEG_Z,
        }
    }

    fn prefab() -> Dropped3D {
        Dropped3D::Prefab(fanalor_assets::AssetPath::new("prefabs/crate.ron").expect("a path"))
    }

    #[test]
    fn only_the_latest_click_is_answered_and_once() {
        let mut picking = Picking3D::default();
        let first = picking.ask(Vec2::new(0.25, 0.5), Asked3D::Click(Click::Replace));
        let second = picking.ask(Vec2::new(0.75, 0.5), Asked3D::Click(Click::Toggle));
        assert_ne!(first.tag, second.tag);
        assert_eq!(second.pointer, Vec2::new(0.75, 0.5));
        assert_eq!(picking.answer(&answer_to(first.tag)), None, "replaced");
        assert!(!picking.pending.is_empty());
        assert_eq!(
            picking.answer(&answer_to(second.tag)),
            Some(Asked3D::Click(Click::Toggle))
        );
        assert_eq!(
            picking.answer(&answer_to(second.tag)),
            None,
            "answered once"
        );
        let third = picking.ask(Vec2::ZERO, Asked3D::Click(Click::Extend));
        picking.cancel();
        assert_eq!(picking.answer(&answer_to(third.tag)), None, "let go of");
    }

    #[test]
    fn a_click_never_replaces_a_drop_waited_for() {
        let mut picking = Picking3D::default();
        let drop = picking.ask(Vec2::splat(0.5), Asked3D::Drop(prefab()));
        let click = picking.ask(Vec2::splat(0.25), Asked3D::Click(Click::Replace));
        let second_drop = picking.ask(Vec2::splat(0.75), Asked3D::Drop(prefab()));
        let later_click = picking.ask(Vec2::splat(0.1), Asked3D::Click(Click::Extend));
        // Answered in any order, each drop still lands.
        assert_eq!(
            picking.answer(&answer_to(second_drop.tag)),
            Some(Asked3D::Drop(prefab()))
        );
        assert_eq!(picking.answer(&answer_to(click.tag)), None, "a newer click");
        assert_eq!(
            picking.answer(&answer_to(drop.tag)),
            Some(Asked3D::Drop(prefab()))
        );
        assert_eq!(
            picking.answer(&answer_to(later_click.tag)),
            Some(Asked3D::Click(Click::Extend))
        );
        assert!(picking.pending.is_empty());
    }
}
