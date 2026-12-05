//! The exposure's numbers: K, metering, the walk and its guards.

use super::*;

#[test]
fn k_is_what_ev100_15_maps_to_one() {
    assert!((PHOTOMETRIC_K - 39_321.6).abs() < 1e-2);
    // Filament: exposure = 1 / (1.2 · 2^ev100); at 15, K · exposure = 1.
    assert!((PHOTOMETRIC_K / (1.2 * 15f32.exp2()) - 1.0).abs() < 1e-6);
    assert_eq!(Exposure3D::scale(15.0), 1.0);
    assert_eq!(Exposure3D::scale(16.0), 0.5);
    assert_eq!(Exposure3D::scale(f32::NAN), 1.0);
    assert!((EV100_OF_LOG_ENERGY - (PHOTOMETRIC_K * 100.0 / 12.5).log2()).abs() < 1e-5);
}

#[test]
fn a_sunlit_grey_card_meters_near_sunny_16() {
    // 100 000 lux on an 18 % grey Lambert card: 0.18 · E / π nits,
    // 5 730 nits, EV100 log2(5730 · 8) ≈ 15.48.
    let energy = 100_000.0 / PHOTOMETRIC_K;
    let stored = 0.18 * energy / std::f32::consts::PI;
    let ev = Exposure3D::metered_ev100(stored.log2());
    assert!((ev - 15.484).abs() < 0.01, "{ev}");
}

#[test]
fn adaptation_walks_at_its_speed_and_stops_at_the_target() {
    let auto = AutoSettings::of(&Exposure3D::AUTO).expect("automatic");
    // Dark to bright, 6 EV up at 3 EV/s: two seconds of 60 frames.
    let mut ev = 8.0;
    for _ in 0..60 {
        ev = auto.adapt(ev, 14.0, 1.0 / 60.0);
    }
    assert!((ev - 11.0).abs() < 1e-3, "half way after a second: {ev}");
    for _ in 0..60 {
        ev = auto.adapt(ev, 14.0, 1.0 / 60.0);
    }
    assert!((ev - 14.0).abs() < 1e-3, "{ev}");
    // Held on a steady frame.
    for _ in 0..600 {
        ev = auto.adapt(ev, 14.0, 1.0 / 60.0);
    }
    assert_eq!(ev, 14.0);
    // Falling is slower: 1 EV/s.
    ev = auto.adapt(ev, 4.0, 0.5);
    assert!((ev - 13.5).abs() < 1e-6);
}

#[test]
fn nan_cannot_poison_the_adaptation() {
    let auto = AutoSettings::of(&Exposure3D::AUTO).expect("automatic");
    assert_eq!(auto.adapt(12.0, f32::NAN, 0.1), 12.0);
    assert_eq!(auto.adapt(f32::NAN, 9.0, 0.1), 9.0);
    assert_eq!(auto.adapt(f32::NAN, f32::NAN, 0.1), 15.0);
    assert_eq!(auto.adapt(12.0, 13.0, f32::NAN), 12.0);
    assert!(auto.target(f32::NAN).is_nan());
    assert_eq!(auto.target(100.0), 18.0, "clamped to the range");
    let wild = AutoSettings::of(&Exposure3D::Auto {
        min_ev100: 10.0,
        max_ev100: 4.0,
        compensation: f32::INFINITY,
        speed_up: -1.0,
        speed_down: f32::NAN,
    })
    .expect("automatic");
    assert_eq!((wild.min_ev100, wild.max_ev100), (10.0, 10.0));
    assert_eq!(
        (wild.compensation, wild.speed_up, wild.speed_down),
        (0.0, 0.0, 1.0)
    );
}

#[test]
fn problems_are_named_and_the_default_is_simple() {
    assert!(Exposure3D::default().is_default());
    assert_eq!(Exposure3D::default(), Exposure3D::Manual { ev100: 15.0 });
    assert!(Exposure3D::AUTO.problem().is_none());
    assert!(Exposure3D::Manual { ev100: f32::NAN }.problem().is_some());
    let upside_down = Exposure3D::Auto {
        min_ev100: 9.0,
        max_ev100: 3.0,
        compensation: 0.0,
        speed_up: 1.0,
        speed_down: 1.0,
    };
    assert!(upside_down.problem().is_some());
    assert!(AutoSettings::of(&Exposure3D::SIMPLE).is_none());
}

#[test]
fn an_exposure_is_held_within_its_range_and_says_so() {
    assert_eq!(
        Exposure3D::scale(1e9),
        Exposure3D::scale(Exposure3D::MAX_EV100)
    );
    assert_eq!(Exposure3D::scale(-1e9), 35f32.exp2());
    assert!(Exposure3D::scale(-1e9).is_finite() && Exposure3D::scale(1e9) > 0.0);
    assert!(Exposure3D::Manual { ev100: 99.0 }.problem().is_some());
    assert!(Exposure3D::Manual { ev100: 40.0 }.problem().is_none());
    let wide = Exposure3D::Auto {
        min_ev100: -100.0,
        max_ev100: 100.0,
        compensation: 0.0,
        speed_up: 1.0,
        speed_down: 1.0,
    };
    assert!(wide.problem().is_some());
    let held = AutoSettings::of(&wide).expect("automatic");
    assert_eq!((held.min_ev100, held.max_ev100), (-20.0, 40.0));
}

#[test]
fn a_partial_auto_reads_its_defaults() {
    let read: Exposure3D = ron::from_str("Auto(max_ev100: 12.0)").expect("reads");
    assert_eq!(
        read,
        Exposure3D::Auto {
            min_ev100: -2.0,
            max_ev100: 12.0,
            compensation: 0.0,
            speed_up: 3.0,
            speed_down: 1.0,
        }
    );
    assert_eq!(
        ron::from_str::<Exposure3D>("Auto()").expect("reads"),
        Exposure3D::AUTO
    );
}

#[test]
fn what_is_darker_than_the_darkest_scene_is_only_dark() {
    let auto = AutoSettings::of(&Exposure3D::AUTO).expect("automatic");
    // A part at the dark log would alone aim exactly at the minimum.
    assert!((auto.target(auto.dark_log()) - auto.min_ev100).abs() < 1e-5);
    // Compensation moves it with the target.
    let brighter = AutoSettings {
        compensation: 1.0,
        ..auto
    };
    assert!((brighter.dark_log() - auto.dark_log() - 1.0).abs() < 1e-6);
}
