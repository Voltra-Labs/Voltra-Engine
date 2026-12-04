//! The project's light units as the inspector shows them: read from
//! `default.render.ron` when first asked, and again after Project Settings
//! saves it.

use std::path::Path;

use fanalor_scene::LightUnits;

mod rewrite;

pub(crate) use rewrite::with_light_units;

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
    fanalor_core::read_render_settings(assets).light_units
}
