use super::*;
use fanalor_ecs::World;

fn point(id: u32, at: Vec3) -> ContactPoint3D {
    ContactPoint3D {
        point: at,
        id: [0, 0, 1, id],
        ..Default::default()
    }
}

fn held(normal: f32, at: Vec3) -> CachedImpulse {
    CachedImpulse {
        normal,
        tangent: Vec3::X,
        point: at,
    }
}

#[test]
fn a_point_is_read_only_after_its_step_is_committed_and_then_forgotten() {
    let mut world = World::new();
    let (a, b) = (world.spawn(), world.spawn());
    let impulse = held(3.0, Vec3::ZERO);
    let mut cache = ImpulseCache::default();

    cache.record((a, b, [0, 0, 1, 2]), impulse);
    assert_eq!(
        cache.warm_start((a, b), &[point(2, Vec3::ONE)])[0],
        CachedImpulse::default()
    );
    cache.commit();
    assert_eq!(cache.warm_start((a, b), &[point(2, Vec3::ONE)])[0], impulse);
    assert_eq!(
        cache.warm_start((a, b), &[point(3, Vec3::ONE)])[0],
        CachedImpulse::default(),
        "a new feature far from the old point starts cold"
    );
    assert_eq!(
        cache.warm_start((a, b), &[point(3, Vec3::new(0.0, 0.01, 0.0))])[0],
        impulse,
        "a new feature where the old point was takes its impulse"
    );
    cache.commit();
    assert!(cache.is_empty());
}

#[test]
fn a_resting_pair_is_kept_warm_and_the_rest_forgotten() {
    let mut world = World::new();
    let (a, b, c) = (world.spawn(), world.spawn(), world.spawn());
    let mut cache = ImpulseCache::default();
    cache.record((a, b, [0, 0, 1, 1]), held(5.0, Vec3::ZERO));
    cache.record((b, c, [0, 0, 1, 1]), held(7.0, Vec3::ZERO));
    cache.commit();

    // A step that solved neither pair: (a, b) is asleep, (b, c) apart.
    cache.keep(|pair| pair == (a, b));
    cache.commit();

    assert_eq!(
        cache.warm_start((a, b), &[point(1, Vec3::ZERO)])[0].normal,
        5.0
    );
    assert_eq!(
        cache.warm_start((b, c), &[point(1, Vec3::ZERO)])[0].normal,
        0.0
    );
    assert_eq!(cache.len(), 1);
}

#[test]
fn an_old_point_is_given_to_one_new_point_at_most() {
    let mut world = World::new();
    let (a, b) = (world.spawn(), world.spawn());
    let mut cache = ImpulseCache::default();
    cache.record((a, b, [0, 0, 1, 1]), held(5.0, Vec3::ZERO));
    cache.record((a, b, [0, 0, 1, 2]), held(7.0, Vec3::new(1.0, 0.0, 0.0)));
    cache.commit();

    // Two new ids both near the first old point: the nearer takes it,
    // the other starts cold.
    let near = [
        point(8, Vec3::new(0.005, 0.0, 0.0)),
        point(9, Vec3::new(0.001, 0.0, 0.0)),
    ];
    let warm = cache.warm_start((a, b), &near);
    assert_eq!((warm[0].normal, warm[1].normal), (0.0, 5.0));

    // A point keeping its id keeps its impulse, even when a new id
    // nearer that place is in the same contact.
    let kept = [point(10, Vec3::ZERO), point(1, Vec3::new(0.01, 0.0, 0.0))];
    let warm = cache.warm_start((a, b), &kept);
    assert_eq!((warm[0].normal, warm[1].normal), (0.0, 5.0));
}
