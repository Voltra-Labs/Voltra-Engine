//! A pick asked of the 3D view and what it was asked for: the GPU answers
//! a frame or more later ([`UiFrame::take_picked_3d`](fanalor_core::UiFrame::take_picked_3d)),
//! so the editor remembers, under a tag, whether the pick was a click (and
//! with which keys) or a drop (and of what). One at a time: a newer ask
//! replaces an older one, whose answer is then ignored.

use fanalor_assets::AssetPath;
use fanalor_core::{PickRequest3D, Picked3D};
use fanalor_render::glam::Vec2;

use crate::selection::Click;

/// What a pick was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked3D {
    /// A click on the view, with the keys it was made with.
    Click(Click),
    /// An asset dropped from the browser, to land on what is under it.
    Drop(AssetPath),
}

/// The pick waiting for its answer, if any.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Picking3D {
    /// The last tag given; each ask takes the next.
    last: u64,
    /// The tag waited for and what it was asked for.
    pending: Option<(u64, Asked3D)>,
}

impl Picking3D {
    /// Asks for a pick at `pointer` (a share of the view, from its top
    /// left) for `asked`: the request to hand the frame. Replaces what was
    /// waited for.
    pub fn ask(&mut self, pointer: Vec2, asked: Asked3D) -> PickRequest3D {
        self.last = self.last.wrapping_add(1);
        self.pending = Some((self.last, asked));
        PickRequest3D {
            pointer,
            tag: self.last,
        }
    }

    /// What `picked` answers, when it answers the pick waited for; `None`
    /// for the answer to one since replaced or let go of.
    pub fn answer(&mut self, picked: &Picked3D) -> Option<Asked3D> {
        match &self.pending {
            Some((tag, _)) if *tag == picked.tag => self.pending.take().map(|(_, asked)| asked),
            _ => None,
        }
    }

    /// Stops waiting: its answer, when it comes, is ignored.
    pub fn cancel(&mut self) {
        self.pending = None;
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

    #[test]
    fn only_the_latest_ask_is_answered_and_once() {
        let mut picking = Picking3D::default();
        let first = picking.ask(Vec2::new(0.25, 0.5), Asked3D::Click(Click::Replace));
        let second = picking.ask(Vec2::new(0.75, 0.5), Asked3D::Click(Click::Toggle));
        assert_ne!(first.tag, second.tag);
        assert_eq!(second.pointer, Vec2::new(0.75, 0.5));
        assert_eq!(picking.answer(&answer_to(first.tag)), None, "replaced");
        assert!(picking.pending.is_some());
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
}
