//! The picker's queue and flight against a fake GPU: picks asked while
//! one is in flight are drawn later, in order; a lost readback frees the
//! flight and answers nothing; nothing asked is ever dropped unanswered.

use fanalor_ecs::World;
use fanalor_render::glam::{Affine3A, UVec2, Vec2, Vec3};
use fanalor_render::render3d::pick::PICK_SIDE;
use fanalor_render::render3d::{
    IdScene3D, PickLost, PickPixels, PickTexel, PickWindow, View3D, PICK_NONE,
};

use super::{PickGpu, Picker3D, MAX_QUEUED_PICKS};
use crate::app::draw::world3d::editor_view::PickRequest3D;

/// A GPU that draws nothing: it notes each pick and hands back what the
/// test sets.
#[derive(Default)]
struct FakeGpu {
    busy: bool,
    drawn: Vec<(PickWindow, u64)>,
    back: Option<Result<PickPixels, PickLost>>,
}

impl PickGpu for FakeGpu {
    fn busy(&self) -> bool {
        self.busy
    }

    fn pick(&mut self, _: &IdScene3D<'_>, window: PickWindow, tag: u64) -> bool {
        if self.busy {
            return false;
        }
        self.busy = true;
        self.drawn.push((window, tag));
        true
    }

    fn picked(&mut self) -> Option<Result<PickPixels, PickLost>> {
        let back = self.back.take()?;
        self.busy = false;
        Some(back)
    }
}

const SIZE: UVec2 = UVec2::splat(64);

fn view() -> View3D {
    View3D::perspective(Affine3A::IDENTITY, 1.0, 1.0, 0.1, None)
}

fn request(tag: u64, pointer: Vec2) -> PickRequest3D {
    PickRequest3D { pointer, tag }
}

/// What the GPU hands back for the pick drawn round `window`: id 1 under
/// the pointer.
fn hit(window: PickWindow, tag: u64) -> PickPixels {
    let side = PICK_SIDE as usize;
    let mut texels = vec![
        PickTexel {
            id: PICK_NONE,
            depth: 0.0
        };
        side * side
    ];
    texels[side * side / 2] = PickTexel { id: 1, depth: 0.05 };
    PickPixels {
        window,
        tag,
        texels,
    }
}

fn send(picker: &mut Picker3D, gpu: &mut FakeGpu, entities: &[fanalor_ecs::Entity]) {
    picker.send(gpu, SIZE, (&view(), 0.0), (&[], entities), &[]);
}

#[test]
fn a_pick_asked_while_one_is_in_flight_is_drawn_once_it_is_back() {
    let mut world = World::new();
    let a = world.spawn();
    let mut picker = Picker3D::default();
    let mut gpu = FakeGpu {
        busy: true,
        ..FakeGpu::default()
    };
    // A click and a drop in the same frame, while the GPU is busy.
    picker.ask([
        request(1, Vec2::splat(0.5)),
        request(2, Vec2::new(0.25, 0.5)),
    ]);
    send(&mut picker, &mut gpu, &[a]);
    assert!(gpu.drawn.is_empty(), "busy: nothing drawn");
    gpu.busy = false;
    send(&mut picker, &mut gpu, &[a]);
    assert_eq!(gpu.drawn.len(), 1);
    assert_eq!(gpu.drawn[0].1, 1, "the oldest first");
    send(&mut picker, &mut gpu, &[a]);
    assert_eq!(gpu.drawn.len(), 1, "one in flight at a time");
    picker.collect(&mut gpu, &world);
    assert!(picker.take().is_empty(), "not back yet");
    gpu.back = Some(Ok(hit(gpu.drawn[0].0, 1)));
    picker.collect(&mut gpu, &world);
    let answers = picker.take();
    assert_eq!(answers.len(), 1);
    assert_eq!((answers[0].tag, answers[0].entity), (1, Some(a)));
    send(&mut picker, &mut gpu, &[a]);
    assert_eq!(gpu.drawn.len(), 2);
    assert_eq!(gpu.drawn[1].1, 2, "then the one that waited");
    assert_eq!(gpu.drawn[1].0.pixel, UVec2::new(16, 32));
}

#[test]
fn a_lost_readback_frees_the_flight_and_answers_nothing_along_the_ray() {
    let world = World::new();
    let mut picker = Picker3D::default();
    let mut gpu = FakeGpu::default();
    picker.ask([request(7, Vec2::splat(0.5)), request(8, Vec2::splat(0.5))]);
    send(&mut picker, &mut gpu, &[]);
    let (window, tag) = gpu.drawn[0];
    gpu.back = Some(Err(PickLost { window, tag }));
    picker.collect(&mut gpu, &world);
    let answers = picker.take();
    assert_eq!(answers.len(), 1, "answered, not waited for for ever");
    assert_eq!(answers[0].tag, 7);
    assert_eq!(answers[0].entity, None);
    assert_eq!(answers[0].point, None);
    assert!(
        (answers[0].ray_direction - Vec3::NEG_Z).length() < 1.0e-5,
        "the ray through the pointer, for a drop to land along"
    );
    send(&mut picker, &mut gpu, &[]);
    assert_eq!(gpu.drawn.len(), 2, "the next pick is drawn");
    assert_eq!(gpu.drawn[1].1, 8);
}

#[test]
fn a_pick_off_the_view_is_answered_and_the_next_drawn() {
    let world = World::new();
    let mut picker = Picker3D::default();
    let mut gpu = FakeGpu::default();
    picker.ask([
        request(1, Vec2::new(1.5, 0.5)),
        request(2, Vec2::splat(0.5)),
    ]);
    send(&mut picker, &mut gpu, &[]);
    let answers = picker.take();
    assert_eq!(answers.len(), 1);
    assert_eq!((answers[0].tag, answers[0].entity), (1, None));
    assert_eq!(gpu.drawn.len(), 1);
    assert_eq!(gpu.drawn[0].1, 2);
    picker.collect(&mut gpu, &world);
    assert!(picker.take().is_empty());
}

#[test]
fn past_the_queue_s_bound_the_oldest_is_answered_as_nothing() {
    let mut picker = Picker3D::default();
    picker.ask((1..=MAX_QUEUED_PICKS as u64 + 2).map(|tag| request(tag, Vec2::splat(0.5))));
    let answers = picker.take();
    let tags: Vec<u64> = answers.iter().map(|a| a.tag).collect();
    assert_eq!(tags, vec![1, 2], "the two oldest, answered");
    assert!(answers.iter().all(|a| a.entity.is_none()));
    assert_eq!(picker.queued.len(), MAX_QUEUED_PICKS);
    assert_eq!(picker.queued.front().map(|r| r.tag), Some(3));
}
