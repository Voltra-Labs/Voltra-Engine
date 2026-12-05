//! The assets a draw reads looked up first: materials, and the icons rich
//! texts name.

use super::super::App;

impl App {
    /// Points every sprite and tile layer naming a material at it — a
    /// spawned one, a path edited — before a draw reads them.
    /// Loads every 3D mesh's model, surface material and images too.
    pub(in crate::app) fn resolve_materials(&mut self) {
        if let Some(materials) = self.materials.as_mut() {
            fanalor_scene::sprite_material::resolve_world(&mut self.world, materials);
        }
        // Models first: their materials and images are what the surfaces
        // below resolve.
        self.resolve_models();
        if let (Some(materials), Some(textures), Some(renderer)) = (
            self.materials.as_mut(),
            self.textures.as_mut(),
            self.renderer.as_ref(),
        ) {
            self.world3d.resolve_surfaces(
                &self.world,
                materials,
                textures,
                renderer.context().device(),
                renderer.context().queue(),
            );
        }
    }

    /// Loads every model a 3D mesh, surface material or mesh collider names
    /// a part of. Only with a renderer: a model's images need its device,
    /// so a headless server's model mesh colliders wait, said once by the
    /// step (`fanalor-physics3d`'s `ShapeError::NotLoaded`).
    pub(in crate::app) fn resolve_models(&mut self) {
        if let (Some(materials), Some(textures), Some(renderer)) = (
            self.materials.as_mut(),
            self.textures.as_mut(),
            self.renderer.as_ref(),
        ) {
            self.world3d.resolve_models(
                &self.world,
                materials,
                textures,
                renderer.context().device(),
                renderer.context().queue(),
            );
        }
    }

    /// Loads the atlases and textures rich texts' `[icon=…]` tags name —
    /// every frame, as a language switch can bring an icon; a scan for the
    /// tag when nothing changed.
    pub(in crate::app) fn resolve_text_icons(&mut self) {
        if let (Some(renderer), Some(atlases), Some(textures)) = (
            self.renderer.as_ref(),
            self.atlases.as_mut(),
            self.textures.as_mut(),
        ) {
            fanalor_scene::text::icons::resolve_world(
                &mut self.world,
                atlases,
                textures,
                renderer.context().device(),
                renderer.context().queue(),
            );
        }
    }
}
