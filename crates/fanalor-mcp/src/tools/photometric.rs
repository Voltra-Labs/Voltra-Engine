//! A scene's lights in the project's physical units, for a tool's answer:
//! what the inspector shows beside the stored `energy`.

use std::path::Path;

use fanalor_scene::{
    Ambient3D, DirectionalLight3D, Environment3D, LightUnits, Photometric, PointLight3D,
    SpotLight3D,
};

/// The project's light units under `assets`: its `default.render.ron`'s,
/// simple when there is none or it does not read.
pub fn light_units(assets: &Path) -> LightUnits {
    std::fs::read_to_string(assets.join(fanalor_core::DEFAULT_RENDER_SETTINGS))
        .ok()
        .and_then(|text| fanalor_core::parse_render_settings(&text).ok())
        .map_or(LightUnits::Simple, |settings| settings.light_units)
}

/// The component `name` holding `raw` in physical units — `"100000 lx"`
/// for a sun, `"800 lm (63.662 cd)"` for a point light, `"0.000 nt"` for
/// an environment's colour ambient — or `None` for a component with no
/// light, or one that does not read.
pub fn describe(name: &str, raw: &ron::value::RawValue) -> Option<String> {
    let flux = |lumens: Photometric, energy: f32| {
        format!(
            "{} ({})",
            lumens.describe(energy),
            Photometric::Candela.describe(energy)
        )
    };
    match name {
        DirectionalLight3D::NAME => raw
            .into_rust::<DirectionalLight3D>()
            .ok()
            .map(|light| Photometric::Lux.describe(light.energy)),
        PointLight3D::NAME => raw
            .into_rust::<PointLight3D>()
            .ok()
            .map(|light| flux(Photometric::PointLumens, light.energy)),
        SpotLight3D::NAME => raw
            .into_rust::<SpotLight3D>()
            .ok()
            .map(|light| flux(Photometric::SpotLumens, light.energy)),
        Environment3D::NAME => raw
            .into_rust::<Environment3D>()
            .ok()
            .filter(|environment| environment.ambient != Ambient3D::FromSky)
            .map(|environment| Photometric::Nits.describe(environment.ambient_energy)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(text: &str) -> Box<ron::value::RawValue> {
        ron::value::RawValue::from_boxed_ron(text.into()).expect("ron")
    }

    #[test]
    fn lights_are_described_in_their_units() {
        assert_eq!(
            describe(DirectionalLight3D::NAME, &raw("(energy: 2.5431316)")).as_deref(),
            Some("100000 lx")
        );
        let bulb = describe(PointLight3D::NAME, &raw("(energy: 0.0016189733)")).expect("a light");
        assert!(bulb.starts_with("800 lm (63.66"), "{bulb}");
        assert_eq!(
            describe(Environment3D::NAME, &raw("(ambient: FromSky)")),
            None,
            "the sky's light is its file's"
        );
        assert_eq!(describe("Name", &raw("(\"x\")")), None);
    }
}
