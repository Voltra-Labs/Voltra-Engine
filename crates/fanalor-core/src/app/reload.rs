//! Hot reload: the files the watcher saw change, applied between the clock
//! and the render.

use super::App;

impl App {
    /// Applies whatever the watcher saw since the last frame.
    ///
    /// Between the clock and the render, so a texture that changed this frame
    /// is on screen this frame rather than next. Costs one non-blocking
    /// `try_recv` when nothing changed, which is almost every frame.
    pub(super) fn reload_changed_assets(&mut self) {
        let _reload = fanalor_profile::scope("asset reload");
        let Some(watcher) = self.watcher.as_mut() else {
            return;
        };
        // A model's buffers may have any name: the watcher is told each
        // one the models named, so its extension filter passes it on.
        let named = self.world3d.take_model_dependencies();
        if !named.is_empty() {
            watcher.also_watch(named);
        }
        let changed = watcher.drain();
        if changed.is_empty() {
            return;
        }
        self.reload_assets(changed);
    }

    /// Reloads each of `changed` in whichever store holds it, as a change
    /// the watcher saw: what [`Headless::reload`](crate::Headless::reload)
    /// drives without a watcher.
    pub(super) fn reload_assets(&mut self, changed: Vec<fanalor_assets::AssetPath>) {
        // Sounds first, and on their own: a clip needs no device, so a run
        // whose renderer is not up yet still hears the edit.
        let mut images = Vec::with_capacity(changed.len());
        for path in changed {
            // A sound reaches its own clip and every clip a settings file
            // makes of it.
            let reloaded = match self.clips.as_mut() {
                Some(clips) => clips.reload(&path),
                None => Vec::new(),
            };
            if !reloaded.is_empty() {
                for clip in reloaded {
                    self.scene_audio.restart(&self.world, clip, &mut self.audio);
                }
                continue;
            }
            // A clip is read by its players next frame, a machine by its
            // animators.
            if self.reload_animation_clip(&path) || self.reload_state_machine(&path) {
                continue;
            }
            // A thumbnail drawn from it — a model or a buffer one read —
            // is drawn again, whether or not a scene holds the model.
            self.world3d.model_previews.file_changed(&path);
            // A prefab's instances take the edit, but for what they override.
            // A model is a prefab and its parts too: its meshes, materials
            // and images are swapped in below as well.
            let model = fanalor_assets::watch::is_model(path.as_str());
            if self.reload_prefab(&path) && !model {
                continue;
            }
            // A material, or a shader one names: compiled again next draw.
            if self
                .materials
                .as_mut()
                .is_some_and(|materials| materials.reload(&path))
            {
                continue;
            }
            // Strings land in their texts next frame.
            if self.locale.reload(&path) {
                continue;
            }
            // Nor do the bindings.
            if self.reload_input_map(&path) {
                continue;
            }
            if self.reload_sorting_layers(&path) {
                continue;
            }
            if self.reload_bus_layout(&path) {
                continue;
            }
            // Read again by the next 3D frame; a 2D game never read it.
            let root = self
                .asset_root
                .clone()
                .unwrap_or_else(fanalor_assets::default_root);
            if self.world3d.reload_settings(&path, &root) {
                continue;
            }
            // A sky's panorama: its light is made again by the next frame.
            if self.world3d.reload_panorama(&path) {
                continue;
            }
            // A face needs no device either: its atlas starts over and is
            // re-rasterized and uploaded by the next draw.
            if self.fonts.as_mut().is_some_and(|fonts| fonts.reload(&path)) {
                continue;
            }
            images.push(path);
        }

        let (Some(textures), Some(atlases), Some(renderer)) = (
            self.textures.as_mut(),
            self.atlases.as_mut(),
            self.renderer.as_ref(),
        ) else {
            return;
        };

        let device = renderer.context().device();
        for path in images {
            // Traced outlines go stale with their pixels, whichever store
            // answers below; they are traced again when next asked for.
            if let Some(silhouettes) = self.silhouettes.as_mut() {
                silhouettes.reload(&path);
            }
            // A re-cut sheet changes no pixels, and a repainted one changes no
            // slicing, so whichever store owns the path answers and the other
            // ignores it.
            if atlases.reload(&path) {
                continue;
            }
            // A model, or a buffer one reads: its parts swap in under
            // their handles.
            if let Some(materials) = self.materials.as_mut() {
                if let Some(images) = self.world3d.reload_model(
                    &path,
                    materials,
                    textures,
                    device,
                    renderer.context().queue(),
                ) {
                    // Each embedded image's view was swapped like a
                    // texture's: a thumbnail of it must follow.
                    if let Some(egui) = self.egui.as_mut() {
                        for handle in images {
                            self.thumbnails.refresh(egui, device, textures, handle);
                        }
                    }
                    continue;
                }
            }
            if !textures.reload(device, renderer.context().queue(), &path) {
                continue;
            }
            // The handle survived the swap; the view behind it did not. A
            // thumbnail still pointing at the old view draws a texture that has
            // been destroyed, which is a validation error rather than a stale
            // picture.
            let (Some(egui), Some(handle)) = (self.egui.as_mut(), textures.by_path_handle(&path))
            else {
                continue;
            };
            self.thumbnails.refresh(egui, device, textures, handle);
        }
    }
}
