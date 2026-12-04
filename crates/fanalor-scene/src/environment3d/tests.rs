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
    assert_eq!(foggy.ambient_light(), Some([0.2; 3]));
    assert_eq!(foggy.sky_ambient(), None);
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

#[test]
fn a_panorama_lighting_from_the_sky_reads_back_and_an_older_file_is_a_colour() {
    let text = r#"(ambient: FromSky, ambient_energy: 0.5, background: Panorama(path:Path("skies/sky3d.hdr")))"#;
    let sky: Environment3D = ron::from_str(text).expect("read");
    assert_eq!(sky.ambient, Ambient3D::FromSky);
    assert_eq!(
        sky.background,
        Background3D::Panorama {
            path: fanalor_assets::AssetPath::new("skies/sky3d.hdr").expect("valid"),
        }
    );
    // Lit by the sky at half: the frame's to make; no uniform colour.
    assert_eq!(sky.ambient_light(), None);
    assert_eq!(sky.sky_ambient(), Some(0.5));
    assert_eq!(sky.background.sky(), None);
    assert!(sky.problem().is_none());
    let written = ron::to_string(&sky).expect("written");
    assert_eq!(
        written,
        r#"(ambient:FromSky,ambient_energy:0.5,background:Panorama(path:Path("skies/sky3d.hdr")))"#
    );
    assert_eq!(ron::from_str::<Environment3D>(&written).expect("read"), sky);
    // A colour background lights with its colour, times the energy.
    let coloured = Environment3D {
        background: Background3D::Color([0.2, 0.4, 0.8]),
        ..sky.clone()
    };
    assert_eq!(coloured.ambient_light(), Some([0.1, 0.2, 0.4]));
    assert_eq!(coloured.sky_ambient(), None);
    // A colour is written as the bare tuple a stage-139 file has.
    let tinted = Environment3D::with_ambient([0.25, 0.5, 1.0]);
    assert_eq!(
        ron::to_string(&tinted).expect("written"),
        "(ambient:(0.25,0.5,1.0))"
    );
    let broken = Environment3D {
        ambient_energy: f32::NAN,
        ..sky
    };
    assert!(
        broken.problem().is_some(),
        "a sky's energy that is no number"
    );
    assert!(ron::from_str::<Environment3D>("(ambient: FromCloud)").is_err());
}

#[test]
fn a_bad_ambient_says_what_it_expected() {
    for bad in [
        "(ambient: FromCloud)",
        "(ambient: (0.1, 0.2))",
        "(ambient: \"sky\")",
    ] {
        let e = ron::from_str::<Environment3D>(bad).expect_err(bad);
        assert!(
            e.to_string().contains("expected (r, g, b) or FromSky"),
            "{bad}: {e}"
        );
    }
}
