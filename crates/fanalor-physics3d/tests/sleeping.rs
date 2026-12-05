//! Acceptance 4 of stage 149: a body sleeps within 2 s at rest and wakes
//! when hit. And the ways 2D's sleep is woken, in 3D: an island sleeps as
//! one, a written velocity or a moved transform wakes it, a support taken
//! away does, and `can_sleep: false` never sleeps.

mod common;

use common::Scene;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, Transform3D};

/// A floor and a 1 m crate on it.
fn crate_on_floor() -> (Scene, Entity, Entity) {
    let mut scene = Scene::new();
    let floor = scene.floor(20.0);
    let crate_body = scene.body(
        Vec3::new(0.0, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    (scene, floor, crate_body)
}

#[test]
fn acceptance_4_a_body_sleeps_within_two_seconds_at_rest_and_wakes_when_hit() {
    let (mut scene, _, crate_body) = crate_on_floor();

    let mut slept_at = None;
    for step in 0..(2.0 / common::DT) as usize {
        scene.step();
        if scene.physics.is_asleep(crate_body) {
            slept_at = Some(step as f32 * common::DT);
            break;
        }
    }
    let slept_at = slept_at.expect("asleep within 2 s");
    log::info!("asleep after {slept_at} s");
    let resting = scene.transform(crate_body);
    scene.run(1.0);
    assert_eq!(
        scene.transform(crate_body),
        resting,
        "asleep, it does not creep"
    );
    assert!(scene.physics.is_asleep(crate_body));

    // A ball thrown at its side.
    let ball = scene.body(Vec3::new(-3.0, 0.5, 0.0), Collider3D::sphere(0.25), 2.0);
    scene.body_mut(ball).velocity = Vec3::new(8.0, 0.0, 0.0);
    let mut woke = false;
    for _ in 0..60 {
        scene.step();
        woke |= !scene.physics.is_asleep(crate_body);
    }
    assert!(woke, "hit, it woke");
    assert!(
        scene.position(crate_body).x > resting.translation.x + 0.05,
        "and was pushed: x = {}",
        scene.position(crate_body).x
    );
}

#[test]
fn a_stack_sleeps_as_one_island_and_wakes_as_one() {
    let mut scene = Scene::new();
    scene.floor(20.0);
    let boxes: Vec<Entity> = (0..3)
        .map(|level| {
            scene.body(
                Vec3::new(0.0, 0.5 + level as f32, 0.0),
                Collider3D::cuboid(Vec3::splat(0.5)),
                1.0,
            )
        })
        .collect();
    scene.run(2.0);
    assert_eq!(scene.physics.asleep_count(), 3, "the stack fell asleep");

    // A velocity written on the top box wakes the whole stack under it.
    scene.body_mut(boxes[2]).velocity = Vec3::new(0.0, 0.0, 0.5);
    scene.step();
    for &entity in &boxes {
        assert!(
            !scene.physics.is_asleep(entity),
            "{entity:?} woke with its island"
        );
    }
}

#[test]
fn a_moved_transform_wakes_and_a_lost_support_lets_it_fall() {
    let (mut scene, floor, crate_body) = crate_on_floor();
    scene.run(2.0);
    assert!(scene.physics.is_asleep(crate_body));

    // Moved by hand, from outside the step: awake.
    if let Some(transform) = scene.world.get_mut::<Transform3D>(crate_body) {
        transform.translation.x += 1.0;
    }
    scene.step();
    assert!(!scene.physics.is_asleep(crate_body));
    scene.run(2.0);
    assert!(scene.physics.is_asleep(crate_body));

    // The floor taken away: it must fall, not hang asleep.
    scene.world.despawn(floor);
    scene.run(0.5);
    assert!(!scene.physics.is_asleep(crate_body));
    assert!(scene.position(crate_body).y < 0.0, "it fell");
}

#[test]
fn a_body_that_cannot_sleep_never_does_and_sleep_off_clears_it() {
    let (mut scene, _, crate_body) = crate_on_floor();
    scene.body_mut(crate_body).can_sleep = false;
    scene.run(3.0);
    assert!(!scene.physics.is_asleep(crate_body));

    scene.body_mut(crate_body).can_sleep = true;
    scene.run(2.0);
    assert!(scene.physics.is_asleep(crate_body));
    scene.physics.params_mut().sleep.enabled = false;
    scene.step();
    assert_eq!(scene.physics.asleep_count(), 0);
}

#[test]
fn a_part_of_its_compound_resized_or_moved_wakes_it() {
    let (mut scene, _, crate_body) = crate_on_floor();
    let part = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 1.0, 0.0)));
    scene
        .world
        .insert(part, Collider3D::cuboid(Vec3::splat(0.25)));
    fanalor_scene::hierarchy::set_parent(&mut scene.world, part, crate_body)
        .expect("a part under its body");
    scene.run(2.0);
    assert!(scene.physics.is_asleep(crate_body));

    // A bigger part: a new shape, so a new weight and maybe a new balance.
    scene
        .world
        .insert(part, Collider3D::cuboid(Vec3::splat(0.4)));
    scene.step();
    assert!(!scene.physics.is_asleep(crate_body), "resized, it woke");
    scene.run(2.0);
    assert!(scene.physics.is_asleep(crate_body));

    // The part slid out over the edge: the body must tip, not hang.
    if let Some(transform) = scene.world.get_mut::<Transform3D>(part) {
        transform.translation.x = 2.0;
    }
    scene.step();
    assert!(!scene.physics.is_asleep(crate_body), "moved, it woke");
}

#[test]
fn a_creeping_pile_falls_asleep_once_and_stays_asleep() {
    // Two crates stacked on ice, sliding together at 4.7 cm/s: under the
    // tolerance, so they rest while still moving a little each step. The
    // step that puts them to sleep moves each by most of a millimetre; a
    // partner remembered where it was before that step would be "moved"
    // on the next and wake the pile, again and again.
    let mut scene = Scene::new();
    let floor = scene.floor(20.0);
    scene.surface(floor, 0.0, 0.0);
    let below = scene.body(
        Vec3::new(0.0, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    let above = scene.body(
        Vec3::new(0.0, 1.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        1.0,
    );
    scene.run(0.5);
    for crate_body in [below, above] {
        scene.body_mut(crate_body).velocity = Vec3::new(0.047, 0.0, 0.0);
    }

    let mut fell_asleep = 0;
    let mut was_asleep = false;
    for _ in 0..(6.0 / common::DT) as usize {
        scene.step();
        let asleep = scene.physics.is_asleep(below) && scene.physics.is_asleep(above);
        fell_asleep += usize::from(asleep && !was_asleep);
        was_asleep = asleep;
    }

    assert!(was_asleep, "the pile ends asleep");
    assert_eq!(fell_asleep, 1, "it fell asleep once and stayed");
}

#[test]
fn a_surface_changed_under_a_sleeper_is_in_its_next_contacts() {
    // The narrow phase keeps a resting pair's contacts while nothing they
    // were worked out from changed; the surface is one of those things.
    let (mut scene, floor, crate_body) = crate_on_floor();
    scene.run(2.0);
    assert!(scene.physics.is_asleep(crate_body));

    scene.surface(floor, 0.1, 0.0);
    scene.step();

    let friction = (0.1f32 * 0.6).sqrt();
    assert!(!scene.physics.contacts().is_empty());
    for contact in scene.physics.contacts() {
        assert!(
            (contact.friction - friction).abs() < 1e-6,
            "{} friction, {friction} expected",
            contact.friction
        );
    }
}
