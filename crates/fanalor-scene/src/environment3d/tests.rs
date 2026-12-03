use super::*;

#[test]
fn a_default_environment_writes_nothing_and_reads_back() {
    let environment = Environment3D::default();
    assert_eq!(ron::to_string(&environment).expect("written"), "()");
    // A stage-137 file: the ambient alone.
    let old: Environment3D = ron::from_str("(ambient: (0.0, 0.0, 0.0))").expect("read");
    assert_eq!(old, Environment3D::with_ambient([0.0; 3]));
    let foggy = Environment3D {
        ambient_energy: 2.0,
        background: Background3D::DAYLIGHT,
        fog: Some(Fog3D {
            sky_tint: 1.0,
            ..Fog3D::default()
        }),
        ..Environment3D::default()
    };
    let text = ron::to_string(&foggy).expect("written");
    assert_eq!(ron::from_str::<Environment3D>(&text).expect("read"), foggy);
    assert_eq!(foggy.ambient_light(), [0.2; 3]);
    assert!(foggy.problem().is_none());
    assert!(foggy.background.sky().is_some());
    assert_eq!(Background3D::Color([1.0; 3]).sky(), None);
    let broken = Environment3D {
        fog: Some(Fog3D {
            density: f32::NAN,
            ..Fog3D::default()
        }),
        ..Environment3D::default()
    };
    assert!(broken.problem().is_some());
    let dark_sky = Environment3D {
        background: Background3D::Color([-1.0, 0.0, 0.0]),
        ..Environment3D::default()
    };
    assert!(dark_sky.problem().is_some());
}
