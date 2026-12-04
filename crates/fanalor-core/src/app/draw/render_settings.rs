//! The project's render settings, `default.render.ron`: read with the
//! first 3D frame, and again when the file changes.

use std::path::Path;

/// The file a project's render settings come from, relative to the asset
/// root:
///
/// ```ron
/// (version: 1, msaa: 4, shadow_resolution: 2048, radiance_size: Some(256),
///  light_units: Physical)
/// ```
///
/// A convention beside `default.input.ron` and `default.layers.ron`, edited
/// in the editor's Project Settings. Missing means the defaults. Read only
/// once a frame draws a 3D camera: a 2D game never opens it.
pub const DEFAULT_RENDER_SETTINGS: &str = "default.render.ron";

/// The format version this build reads. `shadow_resolution` (stage 140),
/// `radiance_size` (stage 141) and `light_units` (stage 142) came with
/// defaults, so a file written
/// before them reads as it did: no new version.
const VERSION: u32 = 1;

/// The shadow map sides a project may ask for: powers of two from 256 to
/// 8192. The device may still cut it to its own limit (2048 is all WebGL2
/// guarantees), said once (`Renderer::shadow_resolution`).
const SHADOW_RESOLUTIONS: std::ops::RangeInclusive<u32> = 256..=8192;

/// The sky cube sides a project may ask for: powers of two from 32 to 2048
/// (Godot's `radiance_size` choices). The device may still cut it to its
/// own limit, said once (`Renderer::radiance_size`).
const RADIANCE_SIZES: std::ops::RangeInclusive<u32> = 32..=2048;

/// What `default.render.ron` sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSettings {
    /// Samples a pixel of a 3D shot: 1 (off) or 4, the default.
    pub msaa: u32,
    /// The side, in texels, of each layer of the shadowed sun's map: 2048,
    /// the default (Unity URP's).
    pub shadow_resolution: u32,
    /// The side, in texels, of the cube a panorama sky is prefiltered into
    /// for its reflections; `None`, the default, is the renderer's — 256
    /// natively, 128 on WebGL2.
    pub radiance_size: Option<u32>,
    /// How 3D lights are shown and typed, and whether a camera's exposure
    /// is read: `Simple`, the default, or `Physical`. Never what a light
    /// stores.
    pub light_units: fanalor_scene::LightUnits,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            msaa: fanalor_render::render3d::Hdr3D::DEFAULT_SAMPLES,
            shadow_resolution: 2048,
            radiance_size: None,
            light_units: fanalor_scene::LightUnits::Simple,
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderFile {
    version: u32,
    #[serde(default = "default_msaa")]
    msaa: u32,
    #[serde(default = "default_shadow_resolution")]
    shadow_resolution: u32,
    #[serde(default)]
    radiance_size: Option<u32>,
    #[serde(default)]
    light_units: fanalor_scene::LightUnits,
}

fn default_msaa() -> u32 {
    RenderSettings::default().msaa
}

fn default_shadow_resolution() -> u32 {
    RenderSettings::default().shadow_resolution
}

/// The settings a render file's `text` holds, or why it holds none: it
/// does not parse, is of another version, asks for an MSAA other than 1
/// or 4, a shadow resolution that is no power of two from 256 to 8192, or
/// a radiance size that is no power of two from 32 to 2048.
/// What Project Settings checks an edit with before saving it.
pub fn parse_render_settings(text: &str) -> Result<RenderSettings, String> {
    let file: RenderFile =
        ron::from_str(text).map_err(|e| format!("not a render settings file: {e}"))?;
    if file.version != VERSION {
        return Err(format!(
            "render settings version {}; this build reads {VERSION}",
            file.version
        ));
    }
    if !matches!(file.msaa, 1 | 4) {
        return Err(format!(
            "msaa {}: 1 (off) or 4 — what every device draws",
            file.msaa
        ));
    }
    let shadows = file.shadow_resolution;
    if !(shadows.is_power_of_two() && SHADOW_RESOLUTIONS.contains(&shadows)) {
        return Err(format!(
            "shadow_resolution {shadows}: a power of two from {} to {}",
            SHADOW_RESOLUTIONS.start(),
            SHADOW_RESOLUTIONS.end()
        ));
    }
    if let Some(size) = file.radiance_size {
        if !(size.is_power_of_two() && RADIANCE_SIZES.contains(&size)) {
            return Err(format!(
                "radiance_size {size}: a power of two from {} to {}",
                RADIANCE_SIZES.start(),
                RADIANCE_SIZES.end()
            ));
        }
    }
    Ok(RenderSettings {
        msaa: file.msaa,
        shadow_resolution: shadows,
        radiance_size: file.radiance_size,
        light_units: file.light_units,
    })
}

/// The settings under the asset root `root`: the defaults when there is no
/// file, and when it will not read or parse — with the reason logged. What
/// the engine draws by, and what the editor and the MCP tools read a
/// project's light units from.
pub fn read_render_settings(root: &Path) -> RenderSettings {
    let path = root.join(DEFAULT_RENDER_SETTINGS);
    if !fanalor_assets::fs::exists(&path) {
        return RenderSettings::default();
    }
    let parsed = fanalor_assets::fs::read_to_string(&path)
        .map_err(|e| format!("could not read it: {e}"))
        .and_then(|text| parse_render_settings(&text));
    match parsed {
        Ok(settings) => {
            log::info!("render settings from {DEFAULT_RENDER_SETTINGS}: {settings:?}");
            settings
        }
        Err(e) => {
            log::warn!("{}: {e}; the defaults stand", path.display());
            RenderSettings::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_sets_msaa_and_a_missing_field_or_file_is_the_default() {
        assert_eq!(
            parse_render_settings("(version: 1, msaa: 1)"),
            Ok(RenderSettings {
                msaa: 1,
                ..RenderSettings::default()
            })
        );
        assert_eq!(
            parse_render_settings("(version: 1, shadow_resolution: 1024)"),
            Ok(RenderSettings {
                shadow_resolution: 1024,
                ..RenderSettings::default()
            })
        );
        assert_eq!(
            parse_render_settings("(version: 1, radiance_size: Some(64))"),
            Ok(RenderSettings {
                radiance_size: Some(64),
                ..RenderSettings::default()
            })
        );
        assert_eq!(
            parse_render_settings("(version: 1, light_units: Physical)"),
            Ok(RenderSettings {
                light_units: fanalor_scene::LightUnits::Physical,
                ..RenderSettings::default()
            })
        );
        assert_eq!(
            parse_render_settings("(version: 1)"),
            Ok(RenderSettings::default())
        );
        assert_eq!(RenderSettings::default().msaa, 4);
        let root = fanalor_testkit::scratch_root();
        assert_eq!(read_render_settings(&root), RenderSettings::default());
        std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1, msaa: 1)")
            .expect("writes");
        assert_eq!(read_render_settings(&root).msaa, 1);
    }

    #[test]
    fn a_broken_file_is_refused_with_why() {
        for (text, why) in [
            ("(version: 2, msaa: 4)", "version"),
            ("(version: 1, msaa: 8)", "msaa 8"),
            ("(version: 1, msaa: 0)", "msaa 0"),
            ("(version: 1, mssa: 4)", "not a render settings file"),
            (
                "(version: 1, shadow_resolution: 1000)",
                "shadow_resolution 1000",
            ),
            (
                "(version: 1, shadow_resolution: 128)",
                "shadow_resolution 128",
            ),
            (
                "(version: 1, shadow_resolution: 16384)",
                "shadow_resolution 16384",
            ),
            (
                "(version: 1, radiance_size: Some(100))",
                "radiance_size 100",
            ),
            ("(version: 1, radiance_size: Some(16))", "radiance_size 16"),
            (
                "(version: 1, light_units: Lux)",
                "not a render settings file",
            ),
            (
                "(version: 1, radiance_size: Some(4096))",
                "radiance_size 4096",
            ),
        ] {
            let e = parse_render_settings(text).expect_err(text);
            assert!(e.contains(why), "{text}: {e}");
        }
        let root = fanalor_testkit::scratch_root();
        std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1, msaa: 3)")
            .expect("writes");
        assert_eq!(read_render_settings(&root), RenderSettings::default());
    }

    #[test]
    fn the_shipped_file_reads() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let text =
            std::fs::read_to_string(path.join(DEFAULT_RENDER_SETTINGS)).expect("it is shipped");
        assert_eq!(parse_render_settings(&text), Ok(RenderSettings::default()));
    }
}
