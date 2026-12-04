//! The skies a 3D world draws and lights by: each panorama an environment
//! names, loaded with the first frame that draws or lights by it and made
//! into an environment map — and a gradient that lights, made into one
//! too — made again when its file is reloaded or the project's cube size
//! changes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fanalor_assets::{AssetPath, Panoramas};
use fanalor_render::render3d::{EnvironmentMap3D, Panorama};
use fanalor_render::Renderer;
use fanalor_scene::Background3D;

use super::sky_key::{gradient, gradient_key, SkyKey};

/// How many [`Skies::tick`]s a gradient's map may go undrawn before it is
/// let go: a few frames' worth, so a gradient dragged in the inspector —
/// a new key, and a new map, each frame — frees the cubes it leaves
/// behind, while one drawn by every frame — or by both the texture and
/// the screen pass of one — is kept.
const KEEP_UNUSED_GRADIENT: u64 = 4;

/// The GPU memory panorama maps not drawn this frame may hold, in bytes:
/// past it the least recently drawn is let go. A panorama's map is kept
/// however long it goes undrawn otherwise, so cutting between cameras or
/// scenes on different panoramas does not filter each again. A map drawn
/// this frame is never let go, so one larger than the budget (an 8192 ×
/// 4096 file is some 350 MB) still draws; it is the next one made that
/// lets it go.
const PANORAMA_MAPS_BUDGET: u64 = 256 << 20;

/// How many frames running a map has to be made on before it is said, once:
/// a scene's first frame, or a cut to another sky, makes one on one frame;
/// a gradient that lights animated every frame makes one on every frame.
const MADE_FRAMES_WARNED: u64 = 3;

/// A map, the cube size it was made at and when it was last drawn.
#[derive(Debug)]
struct Made {
    size: u32,
    map: EnvironmentMap3D,
    last_used: u64,
    /// Its GPU memory, for [`PANORAMA_MAPS_BUDGET`].
    bytes: u64,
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
    /// Made with the first frame that draws or lights by a panorama.
    panoramas: Option<Panoramas>,
    maps: HashMap<SkyKey, Made>,
    tick: u64,
    /// The asset root panoramas are read from: the last [`tick`](Self::tick)'s.
    root: PathBuf,
    /// The last tick a map was made on, and how many ticks running had one.
    made_run: (u64, u64),
    /// Whether maps made on [`MADE_FRAMES_WARNED`] frames running were said.
    remade_warned: bool,
}

impl Skies {
    /// Starts a frame whose panoramas are read from `root`: gradient maps
    /// undrawn for [`KEEP_UNUSED_GRADIENT`] frames are let go, and the
    /// store's panoramas unnamed for its frames; a store rooted elsewhere
    /// is dropped with every map.
    pub fn tick(&mut self, root: &Path) {
        self.tick += 1;
        let tick = self.tick;
        self.maps.retain(|key, made| match key {
            SkyKey::Panorama(_) => true,
            SkyKey::Gradient(_) => tick - made.last_used <= KEEP_UNUSED_GRADIENT,
        });
        if self
            .panoramas
            .as_ref()
            .is_some_and(|panoramas| panoramas.root() != root)
        {
            self.panoramas = None;
            self.maps.clear();
        }
        if let Some(panoramas) = self.panoramas.as_mut() {
            panoramas.tick();
        }
        if self.root != root {
            self.root = root.to_path_buf();
        }
    }

    /// What `background` draws as, and the map it needs — a panorama's
    /// when it is drawn (`shows`: the shot draws the environment's
    /// background) or `lights`, a gradient's only when it `lights` — made
    /// now if it is not yet, or is stale: its file reloaded, or the cube
    /// side changed — `asked` by the project, `None` for the renderer's
    /// default. A panorama is loaded the first time it is needed; one
    /// that will not load is said once, by the store, and drawn as the
    /// daylight gradient.
    pub fn resolve(
        &mut self,
        renderer: &mut Renderer,
        background: &Background3D,
        (lights, shows): (bool, bool),
        asked: Option<u32>,
    ) -> Resolved {
        let unmapped = |background: Background3D| Resolved {
            background,
            key: None,
        };
        let (background, key) = match background {
            Background3D::Panorama { .. } if !lights && !shows => {
                return unmapped(background.clone())
            }
            Background3D::Panorama { path } => {
                // A map made is kept past its pixels, which the store lets
                // go of when unnamed: it is not read again for one.
                let key = SkyKey::Panorama(path.clone());
                if self.maps.contains_key(&key) || self.panorama(renderer, path).is_some() {
                    (background.clone(), key)
                } else {
                    let daylight = Background3D::DAYLIGHT;
                    match daylight.sky().map(gradient_key) {
                        Some(key) if lights => (daylight, key),
                        _ => return unmapped(daylight),
                    }
                }
            }
            Background3D::Gradient { .. } if lights => match background.sky() {
                Some(sky) => (background.clone(), gradient_key(sky)),
                None => return unmapped(background.clone()),
            },
            _ => return unmapped(background.clone()),
        };
        let size = renderer.radiance_size(asked);
        self.make(renderer, &key, size);
        Resolved {
            background,
            key: Some(key),
        }
    }

    /// The map made for `key`, if there is one.
    pub fn map(&self, key: &SkyKey) -> Option<&EnvironmentMap3D> {
        self.maps.get(key).map(|made| &made.map)
    }

    /// Reads `path` again if it is a panorama the frame has loaded; whether
    /// it is a panorama file at all (whose change nothing else reads). Its
    /// map is made again by the next frame that draws it — also when the
    /// store had let the panorama go, as its map may outlive it; a read
    /// that fails keeps the map of the pixels kept.
    pub fn reload(&mut self, path: &AssetPath) -> bool {
        if !fanalor_assets::watch::is_panorama(path.as_str()) {
            return false;
        }
        let stale = match self.panoramas.as_mut() {
            Some(panoramas) => panoramas.reload(path) || panoramas.by_path_handle(path).is_none(),
            None => true,
        };
        if stale {
            self.maps.remove(&SkyKey::Panorama(path.clone()));
        }
        true
    }

    /// `path`'s pixels — `None` if it will not load — read now if this is
    /// the first time (or the first since the store let it go); named in
    /// the store this frame.
    fn panorama(&mut self, renderer: &Renderer, path: &AssetPath) -> Option<Arc<Panorama>> {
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
        panoramas.get(handle).ok().map(Arc::clone)
    }

    /// Makes `key`'s map unless one of `size` is there; marks it drawn this
    /// frame. A panorama whose file no longer loads keeps the map it has,
    /// at the size it was made.
    fn make(&mut self, renderer: &mut Renderer, key: &SkyKey, size: u32) {
        let tick = self.tick;
        if let Some(made) = self.maps.get_mut(key) {
            if made.size == size {
                made.last_used = tick;
                return;
            }
        }
        let panorama = match key {
            SkyKey::Panorama(path) => match self.panorama(renderer, path) {
                Some(panorama) => panorama,
                None => {
                    if let Some(made) = self.maps.get_mut(key) {
                        made.last_used = tick;
                    }
                    return;
                }
            },
            SkyKey::Gradient(bits) => Arc::new(Panorama::from_gradient(&gradient(*bits), 64, 32)),
        };
        let map = renderer.environment_map(&panorama, size);
        self.note_made();
        let bytes = map.bytes();
        self.maps.insert(
            key.clone(),
            Made {
                size,
                map,
                last_used: tick,
                bytes,
            },
        );
        self.trim_panoramas();
    }

    /// Counts this frame among those a map was made on; says, once, when
    /// [`MADE_FRAMES_WARNED`] have run.
    fn note_made(&mut self) {
        let (last, run) = self.made_run;
        let run = match self.tick - last {
            0 => run,
            1 => run + 1,
            _ => 1,
        };
        self.made_run = (self.tick, run);
        if run >= MADE_FRAMES_WARNED && !self.remade_warned {
            self.remade_warned = true;
            log::warn!(
                "a sky's environment map was made on {run} frames running: a gradient lit by \
                 ambient FromSky that changes every frame filters its cube every frame; light an \
                 animated sky by an ambient colour instead"
            );
        }
    }

    /// Lets go of the least recently drawn panorama maps not drawn this
    /// frame while they hold more than [`PANORAMA_MAPS_BUDGET`].
    fn trim_panoramas(&mut self) {
        let tick = self.tick;
        let spare = |key: &SkyKey, made: &Made| {
            matches!(key, SkyKey::Panorama(_)) && made.last_used != tick
        };
        loop {
            let held: u64 = self
                .maps
                .iter()
                .filter(|(key, made)| spare(key, made))
                .map(|(_, made)| made.bytes)
                .sum();
            if held <= PANORAMA_MAPS_BUDGET {
                break;
            }
            let oldest = self
                .maps
                .iter()
                .filter(|(key, made)| spare(key, made))
                .min_by_key(|(_, made)| made.last_used)
                .map(|(key, _)| key.clone());
            let Some(oldest) = oldest else {
                break;
            };
            self.maps.remove(&oldest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_made_on_frames_running_are_said_once() {
        let mut skies = Skies::default();
        let made_on = |skies: &mut Skies, tick: u64| {
            skies.tick = tick;
            skies.note_made();
        };
        made_on(&mut skies, 1);
        made_on(&mut skies, 2);
        made_on(&mut skies, 2);
        assert_eq!(skies.made_run, (2, 2), "two maps one frame count once");
        made_on(&mut skies, 4);
        assert_eq!(skies.made_run, (4, 1), "a frame without restarts the run");
        assert!(!skies.remade_warned);
        made_on(&mut skies, 5);
        made_on(&mut skies, 6);
        assert!(skies.remade_warned, "three frames running");
        made_on(&mut skies, 7);
        assert_eq!(skies.made_run, (7, 4));
    }
}
