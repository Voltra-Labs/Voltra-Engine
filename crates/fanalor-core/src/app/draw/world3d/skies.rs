//! The skies a 3D world draws and lights by: each panorama an environment
//! names, loaded with the first frame that names it and made into an
//! environment map — and a gradient that lights, made into one too — made
//! again when its file is reloaded or the project's cube size changes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use fanalor_assets::{AssetPath, Handle, Panoramas};
use fanalor_render::render3d::{EnvironmentMap3D, Lighting3D, Panorama, SkyGradient, SkyLight3D};
use fanalor_render::{wgpu, Renderer};
use fanalor_scene::{Background3D, CameraClear};

/// How many [`Skies::tick`]s a map may go undrawn before it is let go: a
/// few frames' worth, so a sky the frame stops showing frees its cube (a
/// gradient dragged in the inspector makes a new one each frame) while one
/// drawn by every frame — or by both the texture and the screen pass of
/// one — is kept.
const KEEP_UNUSED: u64 = 4;

/// What a map was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum SkyKey {
    /// A panorama file, by its handle.
    Panorama(Handle<Panorama>),
    /// A gradient that lights, by its colours' bits.
    Gradient([u32; 9]),
}

/// A map, and what it was made of: the panorama's revision and the cube
/// size asked for.
#[derive(Debug)]
struct Made {
    revision: u64,
    size: u32,
    map: EnvironmentMap3D,
    last_used: u64,
}

/// The sky a shot draws and lights by, once its panorama is resolved.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Resolved {
    /// What is drawn behind: the environment's background — a panorama
    /// that will not load replaced by [`Background3D::DAYLIGHT`].
    pub background: Background3D,
    /// The map to draw or light by, if one is needed.
    pub key: Option<SkyKey>,
}

/// Every panorama by path and every map made from one.
#[derive(Debug, Default)]
pub(super) struct Skies {
    /// Made with the first frame that names a panorama.
    panoramas: Option<Panoramas>,
    maps: HashMap<SkyKey, Made>,
    tick: u64,
    /// The asset root panoramas are read from: the last [`tick`](Self::tick)'s.
    root: PathBuf,
}

impl Skies {
    /// Starts a frame whose panoramas are read from `root`: maps undrawn
    /// for [`KEEP_UNUSED`] frames are let go; a store rooted elsewhere is
    /// dropped with its maps.
    pub fn tick(&mut self, root: &Path) {
        self.tick += 1;
        let tick = self.tick;
        self.maps
            .retain(|_, made| tick - made.last_used <= KEEP_UNUSED);
        if self
            .panoramas
            .as_ref()
            .is_some_and(|panoramas| panoramas.root() != root)
        {
            self.panoramas = None;
            self.maps.clear();
        }
        if self.root != root {
            self.root = root.to_path_buf();
        }
    }

    /// What `background` draws as, and the map it needs — a panorama's
    /// always, a gradient's only when it `lights` — made now if it is not
    /// yet, or is stale: its file reloaded, or the cube side changed —
    /// `asked` by the project, `None` for the renderer's default. A
    /// panorama is loaded the first time it is named; one that will not
    /// load is said once, by the store, and drawn as the daylight gradient.
    pub fn resolve(
        &mut self,
        renderer: &mut Renderer,
        background: &Background3D,
        lights: bool,
        asked: Option<u32>,
    ) -> Resolved {
        let (background, key) = match background {
            Background3D::Panorama { path } => match self.panorama(renderer, path) {
                Some(handle) => (background.clone(), SkyKey::Panorama(handle)),
                None => {
                    let daylight = Background3D::DAYLIGHT;
                    let key = daylight.sky().map(gradient_key);
                    match key {
                        Some(key) if lights => (daylight, key),
                        _ => {
                            return Resolved {
                                background: daylight,
                                key: None,
                            }
                        }
                    }
                }
            },
            Background3D::Gradient { .. } if lights => match background.sky() {
                Some(sky) => (background.clone(), gradient_key(sky)),
                None => {
                    return Resolved {
                        background: background.clone(),
                        key: None,
                    }
                }
            },
            _ => {
                return Resolved {
                    background: background.clone(),
                    key: None,
                }
            }
        };
        let size = renderer.radiance_size(asked);
        self.make(renderer, key, size);
        Resolved {
            background,
            key: Some(key),
        }
    }

    /// The map made for `key`, if there is one.
    pub fn map(&self, key: SkyKey) -> Option<&EnvironmentMap3D> {
        self.maps.get(&key).map(|made| &made.map)
    }

    /// Reads `path` again if it is a panorama the frame has loaded; whether
    /// it is a panorama file at all (whose change nothing else reads). Its
    /// map is made again by the next frame that draws it.
    pub fn reload(&mut self, path: &AssetPath) -> bool {
        if !fanalor_assets::watch::is_panorama(path.as_str()) {
            return false;
        }
        if let Some(panoramas) = self.panoramas.as_mut() {
            panoramas.reload(path);
        }
        true
    }

    /// `path`'s handle, loaded now if this is the first time — `None` if it
    /// will not load.
    fn panorama(&mut self, renderer: &Renderer, path: &AssetPath) -> Option<Handle<Panorama>> {
        let limit = renderer
            .context()
            .device()
            .limits()
            .max_texture_dimension_2d;
        let root = &self.root;
        let panoramas = self
            .panoramas
            .get_or_insert_with(|| Panoramas::new(root.clone(), limit));
        let handle = panoramas.load(path);
        panoramas.get(handle).ok().map(|_| handle)
    }

    /// Makes `key`'s map unless one of `size` and the current revision is
    /// there; marks it drawn this frame.
    fn make(&mut self, renderer: &mut Renderer, key: SkyKey, size: u32) {
        let revision = match key {
            SkyKey::Panorama(handle) => self
                .panoramas
                .as_ref()
                .map_or(0, |panoramas| panoramas.revision(handle)),
            SkyKey::Gradient(_) => 0,
        };
        let tick = self.tick;
        if let Some(made) = self.maps.get_mut(&key) {
            if made.revision == revision && made.size == size {
                made.last_used = tick;
                return;
            }
        }
        let panorama = match key {
            SkyKey::Panorama(handle) => {
                let Some(panorama) = self
                    .panoramas
                    .as_ref()
                    .and_then(|panoramas| panoramas.get(handle).ok())
                else {
                    return;
                };
                panorama.clone()
            }
            SkyKey::Gradient(bits) => Panorama::from_gradient(&gradient(bits), 64, 32),
        };
        let map = renderer.environment_map(panorama, size);
        self.maps.insert(
            key,
            Made {
                revision,
                size,
                map,
                last_used: tick,
            },
        );
    }
}

/// Lights `lighting` from the sky drawn behind, times `energy` — an
/// environment's `ambient: FromSky`: from the map's irradiance (and so its
/// reflections) for a panorama or a gradient; from the colour behind for
/// the camera's clear — the camera's own colour, else the renderer's
/// `background`. A colour background's colour was taken by the gather.
pub(super) fn light_from_sky(
    lighting: &mut Lighting3D,
    (background, map): (&Background3D, Option<&EnvironmentMap3D>),
    energy: f32,
    camera: CameraClear,
    background_color: wgpu::Color,
) {
    match (background, map) {
        (Background3D::Clear, _) => {
            let behind = match camera {
                CameraClear::Color([r, g, b, _]) => [r, g, b],
                CameraClear::Background => {
                    let c = background_color;
                    [c.r, c.g, c.b].map(|c| c as f32)
                }
            };
            lighting.ambient = behind.map(|c| c * energy);
        }
        (_, Some(map)) => {
            lighting.sky_light = Some(SkyLight3D {
                irradiance: *map.irradiance(),
                energy,
            });
        }
        _ => {}
    }
}

/// A gradient's key: its colours' bits, so any change makes another map.
fn gradient_key(sky: SkyGradient) -> SkyKey {
    let mut bits = [0; 9];
    for (i, c) in [sky.top, sky.horizon, sky.bottom]
        .iter()
        .flatten()
        .enumerate()
    {
        bits[i] = c.to_bits();
    }
    SkyKey::Gradient(bits)
}

/// The gradient a key was made from, sanitized as the sky draws it.
fn gradient(bits: [u32; 9]) -> SkyGradient {
    let c = |i: usize| {
        [bits[i], bits[i + 1], bits[i + 2]].map(|b| {
            let c = f32::from_bits(b);
            if c.is_finite() {
                c.max(0.0)
            } else {
                0.0
            }
        })
    };
    SkyGradient {
        top: c(0),
        horizon: c(3),
        bottom: c(6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gradient_s_key_holds_its_colours_and_sanitizes_on_the_way_back() {
        let sky = SkyGradient {
            top: [0.1, 0.2, 0.3],
            horizon: [1.0, 2.0, 3.0],
            bottom: [-1.0, f32::NAN, 0.5],
        };
        let SkyKey::Gradient(bits) = gradient_key(sky) else {
            panic!("a gradient");
        };
        let back = gradient(bits);
        assert_eq!(back.top, sky.top);
        assert_eq!(back.horizon, sky.horizon);
        assert_eq!(back.bottom, [0.0, 0.0, 0.5]);
        let other = SkyGradient {
            top: [0.1, 0.2, 0.31],
            ..sky
        };
        assert_ne!(gradient_key(sky), gradient_key(other));
    }
}
