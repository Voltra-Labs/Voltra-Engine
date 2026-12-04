//! The project's light units as the inspector shows them: read from
//! `default.render.ron` when first asked, and again after Project Settings
//! saves it.

use std::path::Path;

use fanalor_scene::LightUnits;

use crate::project_settings::{self, SettingsFile};

/// The light units the inspector labels and converts by.
#[derive(Debug, Default)]
pub(crate) struct ProjectLightUnits {
    known: Option<LightUnits>,
}

impl ProjectLightUnits {
    /// The units under `assets`: read once, the default when the file is
    /// missing or does not read (the engine logs why when it reads it).
    pub(crate) fn get(&mut self, assets: &Path) -> LightUnits {
        *self.known.get_or_insert_with(|| read(assets))
    }

    /// Takes `units` as known: what the switch just saved.
    pub(crate) fn set(&mut self, units: LightUnits) {
        self.known = Some(units);
    }

    /// Reads the file again the next time it is asked: it was saved.
    pub(crate) fn forget(&mut self) {
        self.known = None;
    }
}

fn read(assets: &Path) -> LightUnits {
    project_settings::read(SettingsFile::Render, assets)
        .ok()
        .filter(|text| !text.trim().is_empty())
        .and_then(|text| fanalor_core::parse_render_settings(&text).ok())
        .map_or(LightUnits::Simple, |settings| settings.light_units)
}

/// `text`, a render settings file, with its `light_units` set to `units`:
/// the word replaced where it is written, else added before the closing
/// parenthesis — the rest of the file, comments included, as it was. An
/// empty file becomes `(version: 1, light_units: …)`.
pub(crate) fn with_light_units(text: &str, units: LightUnits) -> String {
    let word = format!("{units:?}");
    if text.trim().is_empty() {
        return format!("(version: 1, light_units: {word})\n");
    }
    if let Some(at) = text.find("light_units") {
        let rest = &text[at + "light_units".len()..];
        let colon = rest.find(':').map_or(0, |c| c + 1);
        let value = &rest[colon..];
        let start = value.len() - value.trim_start().len();
        let end = value[start..]
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .map_or(value.len(), |e| start + e);
        let from = at + "light_units".len() + colon + start;
        let to = at + "light_units".len() + colon + end;
        return format!("{}{word}{}", &text[..from], &text[to..]);
    }
    match text.rfind(')') {
        Some(close) => {
            let body = text[..close].trim_end();
            let comma = if body.ends_with(',') || body.ends_with('(') {
                ""
            } else {
                ","
            };
            format!("{body}{comma} light_units: {word}{}", &text[body.len()..])
        }
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_rewrites_only_the_word() {
        let units = |text: &str| {
            fanalor_core::parse_render_settings(text)
                .expect("reads")
                .light_units
        };
        for text in [
            "",
            "(version: 1)",
            "(version: 1, msaa: 4,)",
            "// the project's\n(\n    version: 1,\n    msaa: 1,\n)\n",
            "(version: 1, light_units: Simple, msaa: 1)",
        ] {
            let physical = with_light_units(text, LightUnits::Physical);
            assert_eq!(units(&physical), LightUnits::Physical, "{physical}");
            let simple = with_light_units(&physical, LightUnits::Simple);
            assert_eq!(units(&simple), LightUnits::Simple, "{simple}");
        }
        let kept = with_light_units("// mine\n(version: 1, msaa: 1)\n", LightUnits::Physical);
        assert_eq!(
            kept,
            "// mine\n(version: 1, msaa: 1, light_units: Physical)\n"
        );
        assert_eq!(
            with_light_units("(version: 1, light_units: Physical)", LightUnits::Simple),
            "(version: 1, light_units: Simple)"
        );
    }
}
